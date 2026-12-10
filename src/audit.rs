//! rupm audit：用 OSV.dev 的漏洞資料庫檢查專案的依賴。
//! - Cargo.lock（crates.io）、package-lock.json（npm）、requirements.txt 裡固定版本的（PyPI）
//! - rupm.lock：conan 的 reference（ConanCenter），以及 Lean / C/C++ / 應用的 git commit（OSV 用 commit 對照受影響的版本範圍）
use crate::lock::Lock;
use crate::read;
use serde_json::{Value, json};

fn osv_api() -> String {
    std::env::var("RUPM_OSV_API").unwrap_or_else(|_| "https://api.osv.dev".into()).trim_end_matches('/').to_string()
}

/// 一個要查的依賴
#[derive(Debug, Clone, PartialEq)]
pub struct Dep {
    /// 顯示用：crates.io:serde@1.0.0、git:fmt@abc123
    pub label: String,
    pub query: Value,
}

pub fn cargo_lock_deps(text: &str) -> Vec<Dep> {
    let Ok(v) = text.parse::<toml::Table>() else { return vec![] };
    v.get("package")
        .and_then(|p| p.as_array())
        .map(|a| {
            a.iter()
                .filter(|p| p.get("source").and_then(|s| s.as_str()).is_some_and(|s| s.starts_with("registry+")))
                .filter_map(|p| {
                    let (n, ver) = (p.get("name")?.as_str()?, p.get("version")?.as_str()?);
                    Some(Dep { label: format!("crates.io:{n}@{ver}"), query: json!({"package": {"name": n, "ecosystem": "crates.io"}, "version": ver}) })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn package_lock_deps(text: &str) -> Vec<Dep> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return vec![] };
    let mut out: Vec<Dep> = vec![];
    if let Some(pkgs) = v["packages"].as_object() {
        for (path, p) in pkgs {
            let Some(name) = path.rsplit_once("node_modules/").map(|(_, n)| n) else { continue };
            let Some(ver) = p["version"].as_str() else { continue };
            if p["link"] == Value::Bool(true) {
                continue;
            }
            let label = format!("npm:{name}@{ver}");
            if !out.iter().any(|d| d.label == label) {
                out.push(Dep { label, query: json!({"package": {"name": name, "ecosystem": "npm"}, "version": ver}) });
            }
        }
    }
    out
}

pub fn requirements_deps(text: &str) -> Vec<Dep> {
    text.lines()
        .filter_map(|l| {
            let l = l.split('#').next()?.trim();
            let (n, v) = l.split_once("==")?;
            let n = n.split('[').next()?.trim();
            let v = v.split(';').next()?.trim();
            (!n.is_empty() && !v.is_empty()).then(|| Dep { label: format!("PyPI:{n}@{v}"), query: json!({"package": {"name": n, "ecosystem": "PyPI"}, "version": v}) })
        })
        .collect()
}

pub fn rupm_lock_deps(lock: &Lock) -> Vec<Dep> {
    lock.packages
        .iter()
        .filter_map(|p| {
            if let Some(r) = &p.reference {
                let (n, v) = r.split_once('/')?;
                let v = v.split('@').next()?;
                return Some(Dep { label: format!("ConanCenter:{n}@{v}"), query: json!({"package": {"name": n, "ecosystem": "ConanCenter"}, "version": v}) });
            }
            let c = p.commit.as_ref()?;
            Some(Dep { label: format!("{}:{}@{}", p.eco, p.name, &c[..12.min(c.len())]), query: json!({"commit": c}) })
        })
        .collect()
}

/// 目前目錄所有能查的依賴，以及它們來自哪些檔案
pub fn collect() -> Result<(Vec<Dep>, Vec<&'static str>), String> {
    let mut deps = vec![];
    let mut files = vec![];
    let mut take = |file: &'static str, f: &dyn Fn(&str) -> Vec<Dep>| {
        if let Some(t) = read(file) {
            files.push(file);
            deps.extend(f(&t));
        }
    };
    take("Cargo.lock", &cargo_lock_deps);
    take("package-lock.json", &package_lock_deps);
    take("requirements.txt", &requirements_deps);
    if let Some(l) = Lock::load()? {
        files.push("rupm.lock");
        deps.extend(rupm_lock_deps(&l));
    }
    Ok((deps, files))
}

pub fn audit() -> Result<(), String> {
    let (deps, files) = collect()?;
    if files.is_empty() {
        return Err("目前目錄沒有可以檢查的檔案（Cargo.lock、package-lock.json、requirements.txt、rupm.lock）".into());
    }
    println!("檢查 {} 個依賴（{}）…", deps.len(), files.join("、"));
    let mut found: Vec<(String, Vec<String>)> = vec![];
    for chunk in deps.chunks(500) {
        let body = json!({ "queries": chunk.iter().map(|d| d.query.clone()).collect::<Vec<_>>() });
        let (status, v) = crate::net::post_json(&format!("{}/v1/querybatch", osv_api()), &body, 30)?;
        if status != 200 {
            return Err(format!("OSV 回應 {status}"));
        }
        for (d, r) in chunk.iter().zip(v["results"].as_array().cloned().unwrap_or_default()) {
            let ids: Vec<String> = r["vulns"].as_array().map(|a| a.iter().filter_map(|x| x["id"].as_str().map(String::from)).collect()).unwrap_or_default();
            if !ids.is_empty() {
                found.push((d.label.clone(), ids));
            }
        }
    }
    if found.is_empty() {
        println!("沒有已知的漏洞（資料來源：OSV.dev）");
        return Ok(());
    }
    let total: usize = found.iter().map(|(_, v)| v.len()).sum();
    let mut details = 0;
    for (label, ids) in &found {
        println!("\n\x1b[1m{label}\x1b[0m");
        for id in ids {
            // 前 30 個漏洞讀摘要與修正版本
            let info = if details < 30 {
                details += 1;
                crate::net::get_json(&format!("{}/v1/vulns/{id}", osv_api())).ok().flatten()
            } else {
                None
            };
            let summary = info.as_ref().and_then(|i| i["summary"].as_str().map(String::from)).unwrap_or_default();
            let fixed: Vec<String> = info
                .as_ref()
                .and_then(|i| i["affected"].as_array().cloned())
                .unwrap_or_default()
                .iter()
                .flat_map(|a| a["ranges"].as_array().cloned().unwrap_or_default())
                .flat_map(|r| r["events"].as_array().cloned().unwrap_or_default())
                .filter_map(|e| e["fixed"].as_str().map(String::from))
                .filter(|f| f.len() < 40)
                .collect();
            let fixed = if fixed.is_empty() { String::new() } else { format!("（修正於 {}）", fixed.join("、")) };
            println!("  {id}  {summary}{fixed}\n    https://osv.dev/vulnerability/{id}");
        }
    }
    Err(format!("{} 個依賴有 {total} 個已知漏洞", found.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_lockfiles() {
        let c = "version = 4\n[[package]]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"time\"\nversion = \"0.1.43\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
        assert_eq!(cargo_lock_deps(c).iter().map(|d| d.label.as_str()).collect::<Vec<_>>(), ["crates.io:time@0.1.43"]);
        let n = r#"{"lockfileVersion":3,"packages":{"":{"name":"demo"},"node_modules/lodash":{"version":"4.17.20"},"node_modules/a/node_modules/lodash":{"version":"4.17.20"},"node_modules/@x/y":{"version":"1.0.0"}}}"#;
        assert_eq!(package_lock_deps(n).iter().map(|d| d.label.as_str()).collect::<Vec<_>>(), ["npm:@x/y@1.0.0", "npm:lodash@4.17.20"]);
        let r = "requests==2.19.0  # old\nflask>=2\nuvicorn[standard]==0.30.0 ; python_version > '3.8'\n";
        assert_eq!(requirements_deps(r).iter().map(|d| d.label.as_str()).collect::<Vec<_>>(), ["PyPI:requests@2.19.0", "PyPI:uvicorn@0.30.0"]);
    }
}
