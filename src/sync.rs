//! rupm.toml 與 rupm sync：一份檔案宣告各語言的依賴，一個指令裝好。
//!
//! ```toml
//! [lean]
//! batteries = "*"                                  # 最新的穩定版
//! [cpp]
//! fmt = "^11"                                      # 版本範圍：^、~、>=、<、=、1.x、*
//! cjson = { github = "DaveGamble/cJSON", version = "^1.7" }   # 直接用 GitHub 上的 repo（C/C++ 用 CMake FetchContent）
//! [npm]
//! hono = "^4"
//! [app]
//! friendbook = { source = "github:ccc-claude-opus/rucloud/apps/friendbook" }
//! ```
//!
//! rupm sync：有 rupm.lock 就先照 lock 補齊（版本跟 lock 一樣），再把 rupm.toml 裡還沒裝的裝上（寫進各語言的 manifest 與 rupm.lock）。
//! rupm.toml 裡拿掉的依賴不會自動移除，只會列出來（用 rupm remove 移除）。
use crate::lock::Lock;
use crate::manifest::*;
use crate::{Spec, app, langs, read};

pub const FILE: &str = "rupm.toml";

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub eco: String,
    pub name: String,
    /// None：最新的穩定版
    pub version: Option<String>,
    /// owner/repo：不查 rupm 索引，直接用 GitHub 上的 repo
    pub github: Option<String>,
    /// 應用的來源：github:owner/repo/子資料夾 或網址
    pub source: Option<String>,
}

pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let t: toml::Table = text.parse().map_err(|e| format!("{FILE} 格式錯誤：{e}"))?;
    let mut out = vec![];
    for (eco, deps) in &t {
        if eco == "scripts" {
            continue; // rupm run 的指令，不是依賴
        }
        let eco = crate::check_eco(eco).map_err(|e| format!("{FILE}：{e}"))?;
        let deps = deps.as_table().ok_or_else(|| format!("{FILE}：[{eco}] 要是一個 table"))?;
        for (name, v) in deps {
            let (version, github, source) = match v {
                toml::Value::String(s) => (Some(s.clone()), None, None),
                toml::Value::Table(t) => {
                    let get = |k: &str| t.get(k).and_then(|v| v.as_str()).map(String::from);
                    for k in t.keys() {
                        // 1.x 相容：較新的 rupm 可能加了欄位，舊版只警告、不中斷
                        if !["version", "github", "source"].contains(&k.as_str()) {
                            esay!("警告：{FILE} 的 [{eco}] {name} 有這版 rupm 不認得的欄位 {k}，略過（可用 version、github、source；或更新 rupm）");
                        }
                    }
                    (get("version"), get("github"), get("source"))
                }
                _ => return Err(format!("{FILE}：[{eco}] {name} 要寫成版本字串或 {{ version = …, github = … }}")),
            };
            let version = version.filter(|v| !matches!(v.as_str(), "" | "*" | "latest"));
            out.push(Entry { eco: eco.clone(), name: name.clone(), version, github, source });
        }
    }
    Ok(out)
}

/// 正規化：名稱的第一段（去掉版本、scope 等），小寫
fn norm(s: &str) -> String {
    let s = s.trim();
    let end = s.find(|c: char| c.is_whitespace() || "@=<>~^[(（:".contains(c)).unwrap_or(s.len());
    let s = &s[..end];
    // conan 的 name/version；owner/repo 取 repo
    let s = if s.matches('/').count() == 1 && s.split('/').nth(1).is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit())) { s.split('/').next().unwrap_or(s) } else { s.rsplit('/').next().unwrap_or(s) };
    s.to_lowercase().replace('_', "-")
}

/// 這個依賴是不是已經在專案裡
fn installed(e: &Entry, lock: Option<&Lock>) -> bool {
    let want = norm(e.github.as_deref().unwrap_or(&e.name));
    let want2 = norm(&e.name);
    let has = |list: Vec<String>| list.iter().any(|x| norm(x) == want || norm(x) == want2);
    let from = |f: &str, l: fn(&str) -> Vec<String>| read(f).map(|t| l(&t)).unwrap_or_default();
    match e.eco.as_str() {
        "lean" => has(from("lakefile.toml", lakefile_toml_list)) || has(from("lakefile.lean", lakefile_lean_list)),
        "cpp" => has(from("conanfile.txt", conanfile_list)) || has(from(DEPS_CMAKE, deps_cmake_list)),
        "rust" => has(from("Cargo.toml", cargo_list)),
        "npm" => has(from("package.json", package_json_list)),
        "pip" => has(from("requirements.txt", requirements_list)),
        "app" => lock.is_some_and(|l| l.packages.iter().any(|p| p.eco == "app" && (norm(&p.name) == want2 || norm(&p.name) == want))),
        eco => langs::get(eco).is_some_and(|l| has(langs::list(l))) || lock.is_some_and(|l| l.packages.iter().any(|p| p.eco == eco && norm(&p.name) == want2)),
    }
}

/// rupm.toml 的一項 → 安裝用的寫法
pub fn spec_of(e: &Entry) -> Result<Spec, String> {
    if let Some(src) = &e.source {
        let s = app::parse_source(src.strip_prefix("app:").unwrap_or(src)).ok_or_else(|| format!("{FILE}：[{}] {} 的 source 看不懂：{src}", e.eco, e.name))?;
        return Ok(Spec { eco: e.eco.clone(), name: e.name.clone(), github: None, app: Some(s), version: e.version.clone() });
    }
    if let Some(full) = &e.github {
        let full = full.trim_start_matches("https://github.com/").trim_end_matches(".git").to_string();
        return Ok(Spec { eco: e.eco.clone(), name: full.clone(), github: Some(full), app: None, version: e.version.clone() });
    }
    Ok(Spec { eco: e.eco.clone(), name: e.name.clone(), github: None, app: None, version: e.version.clone() })
}

pub fn sync(opts: &app::AppOpts) -> Result<(), String> {
    let text = read(FILE).ok_or_else(|| format!("目前目錄沒有 {FILE}（用 rupm new 的範本建立，或自己寫一份：見 rupm --help）"))?;
    let entries = parse(&text)?;
    if Lock::load()?.is_some() {
        say!("照 rupm.lock 補齊…");
        crate::project::restore(opts)?;
    }
    let lock = Lock::load()?;
    let mut added = 0;
    for e in &entries {
        if installed(e, lock.as_ref()) {
            continue;
        }
        say!("\x1b[1m安裝 {}:{}{}\x1b[0m", e.eco, e.name, e.version.as_deref().map(|v| format!(" {v}")).unwrap_or_default());
        crate::cmd_install(&spec_of(e)?, opts)?;
        added += 1;
    }
    // rupm.lock 有、rupm.toml 沒有的
    if let Some(l) = Lock::load()? {
        let extra: Vec<String> = l
            .packages
            .iter()
            .filter(|p| !entries.iter().any(|e| e.eco == p.eco && (norm(&e.name) == norm(&p.name) || e.github.as_deref().is_some_and(|g| norm(g) == norm(&p.name)))))
            .map(|p| format!("{}:{}", p.eco, p.name))
            .collect();
        if !extra.is_empty() {
            say!("rupm.lock 裡有、{FILE} 沒有的依賴（要移除請用 rupm remove）：{}", extra.join("、"));
        }
    }
    say!("{FILE} 有 {} 個依賴：新裝 {added} 個，其餘已經裝好", entries.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rupm_toml() {
        let t = "[lean]\nbatteries = \"*\"\n[c]\nfmt = \"^11\"\ncjson = { github = \"DaveGamble/cJSON\", version = \"^1.7\" }\n[app]\nfb = { source = \"github:o/r/apps/fb\" }\n";
        let e = parse(t).unwrap();
        assert_eq!(e.len(), 4);
        assert_eq!(e[0], Entry { eco: "lean".into(), name: "batteries".into(), version: None, github: None, source: None });
        assert_eq!((e[1].eco.as_str(), e[1].version.as_deref()), ("cpp", Some("^11")));
        assert_eq!(e[2].github.as_deref(), Some("DaveGamble/cJSON"));
        let s = spec_of(&e[3]).unwrap();
        assert_eq!(s.app.unwrap().path, "apps/fb");
        assert!(parse("[cobol]\nx = \"1\"\n").is_err());
        // 不認得的欄位只警告（1.x 相容），版本當成沒寫
        assert_eq!(parse("[npm]\nx = { ver = \"1\" }\n").unwrap()[0].version, None);
        assert_eq!(norm("cjson/1.7.19"), "cjson");
        assert_eq!(norm("DaveGamble/cJSON"), "cjson");
        assert_eq!(norm("serde_json = \"1\""), "serde-json");
    }
}
