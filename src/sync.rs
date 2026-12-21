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
//! [docker]
//! db = { source = "github:owner/repo/compose/db" }   # compose 專案：下載到 ./db 並 up -d
//! ```
//!
//! rupm sync：有 rupm.lock 就先照 lock 補齊（版本跟 lock 一樣），再把 rupm.toml 裡還沒裝的裝上（寫進各語言的 manifest 與 rupm.lock）。
//! rupm.toml 裡拿掉的依賴不會自動移除，只會列出來（用 rupm remove 移除）。
use crate::lock::Lock;
use crate::manifest::*;
use crate::{Spec, app, langs, read};

pub const FILE: &str = "rupm.toml";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Entry {
    pub eco: String,
    pub name: String,
    /// None：最新的穩定版
    pub version: Option<String>,
    /// owner/repo：不查 rupm 索引，直接用 GitHub 上的 repo
    pub github: Option<String>,
    /// 應用的來源：github:owner/repo/子資料夾 或網址
    pub source: Option<String>,
    /// [docker] 單一 image：cache = { image = "redis@7", ports = ["6379:6379"] }
    pub image: Option<String>,
    pub ports: Vec<String>,
    pub volumes: Vec<String>,
    pub envs: Vec<String>,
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
            let (version, github, source, image, ports, volumes, envs) = match v {
                toml::Value::String(s) => (Some(s.clone()), None, None, None, vec![], vec![], vec![]),
                toml::Value::Table(t) => {
                    let get = |k: &str| t.get(k).and_then(|v| v.as_str()).map(String::from);
                    let arr = |k: &str| -> Vec<String> {
                        t.get(k)
                            .and_then(|v| v.as_array())
                            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                            .unwrap_or_default()
                    };
                    for k in t.keys() {
                        // 1.x 相容：較新的 rupm 可能加了欄位，舊版只警告、不中斷
                        if !["version", "github", "source", "image", "ports", "volumes", "envs"].contains(&k.as_str()) {
                            esay!("警告：{FILE} 的 [{eco}] {name} 有這版 rupm 不認得的欄位 {k}，略過（可用 version、github、source、image、ports、volumes、envs；或更新 rupm）");
                        }
                    }
                    (get("version"), get("github"), get("source"), get("image"), arr("ports"), arr("volumes"), arr("envs"))
                }
                _ => return Err(format!("{FILE}：[{eco}] {name} 要寫成版本字串或 {{ version = …, github = … }}")),
            };
            let version = version.filter(|v| !matches!(v.as_str(), "" | "*" | "latest"));
            out.push(Entry { eco: eco.clone(), name: name.clone(), version, github, source, image, ports, volumes, envs });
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
        "app" | "docker" => lock.is_some_and(|l| l.packages.iter().any(|p| p.eco == e.eco && (norm(&p.name) == want2 || norm(&p.name) == want))),
        eco => langs::get(eco).is_some_and(|l| has(langs::list(l))) || lock.is_some_and(|l| l.packages.iter().any(|p| p.eco == eco && norm(&p.name) == want2)),
    }
}

/// rupm.toml 的一項 → 安裝用的寫法
pub fn spec_of(e: &Entry) -> Result<Spec, String> {
    if let Some(img) = &e.image {
        // redis@7 → name image:redis、version 7（cmd_install 的 docker image 分支）
        let (name, tag) = match img.rsplit_once('@') {
            Some((n, t)) if !n.is_empty() && !t.contains('/') => (n.to_string(), Some(t.to_string())),
            _ => (img.clone(), e.version.clone()),
        };
        return Ok(Spec { eco: e.eco.clone(), name: format!("image:{name}"), github: None, app: None, version: tag });
    }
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

/// rupm.toml 的一項是不是 rupm.lock 的這一項
fn same(e: &Entry, p: &crate::lock::Locked) -> bool {
    p.eco == e.eco && (norm(&e.name) == norm(&p.name) || e.github.as_deref().is_some_and(|g| norm(g) == norm(&p.name)))
}

fn in_lock(e: &Entry, l: &Lock) -> bool {
    l.packages.iter().any(|p| same(e, p))
}

/// rupm sync --frozen（給 CI）：只照 rupm.lock 裝，不解析新版本、不改 rupm.lock；
/// rupm.toml 有、lock 沒有（npm、Rust、pip 是 manifest 沒有）的依賴，或裝好的跟 lock 不一致，就失敗
fn frozen(entries: &[Entry], opts: &app::AppOpts) -> Result<(), String> {
    let lock = Lock::load()?.ok_or("--frozen 需要 rupm.lock（先在本機 rupm sync，再把 rupm.lock commit 進去）")?;
    let missing: Vec<String> = entries
        .iter()
        .filter(|e| !in_lock(e, &lock) && !(matches!(e.eco.as_str(), "rust" | "npm" | "pip") && installed(e, None)))
        .map(|e| format!("{}:{}", e.eco, e.name))
        .collect();
    if !missing.is_empty() {
        return Err(format!("--frozen：{FILE} 的這些依賴不在 rupm.lock 裡：{}（先在本機 rupm sync，再 commit rupm.lock）", missing.join("、")));
    }
    let before = read(crate::lock::LOCK_FILE);
    let drift = crate::project::restore_n(opts)?;
    if read(crate::lock::LOCK_FILE) != before {
        return Err("--frozen：rupm.lock 被改了（lock 跟專案不一致；先在本機 rupm sync，再 commit rupm.lock）".into());
    }
    if drift > 0 {
        return Err(format!("--frozen：{drift} 個依賴跟 rupm.lock 不一致（見上面的「注意」）"));
    }
    say!("--frozen：{FILE} 的 {} 個依賴都照 rupm.lock 裝好", entries.len());
    Ok(())
}

pub fn sync(opts: &app::AppOpts, frozen_mode: bool) -> Result<(), String> {
    let text = read(FILE).ok_or_else(|| format!("目前目錄沒有 {FILE}（用 rupm init 從現有的專案產生，或用 rupm new 的範本建立）"))?;
    let entries = parse(&text)?;
    if frozen_mode {
        return frozen(&entries, opts);
    }
    if Lock::load()?.is_some() {
        say!("照 rupm.lock 補齊…");
        crate::project::restore(opts)?;
    }
    let lock = Lock::load()?;
    let mut added = 0;
    let mut failed: Vec<String> = vec![];
    for e in &entries {
        if installed(e, lock.as_ref()) {
            continue;
        }
        say!("\x1b[1m安裝 {}:{}{}\x1b[0m", e.eco, e.name, e.version.as_deref().map(|v| format!(" {v}")).unwrap_or_default());
        // [docker] 的名稱就是資料夾與 compose project name（覆蓋索引/來源的名稱）
        let mut o = opts.clone();
        if e.eco == "docker" {
            o.app = Some(e.name.clone());
            o.ports = e.ports.clone();
            o.volumes = e.volumes.clone();
            o.envs = e.envs.clone();
        }
        match spec_of(e).and_then(|spec| crate::cmd_install(&spec, &o)) {
            Ok(()) => added += 1,
            Err(err) => {
                esay!("{}:{} 安裝失敗：{err}", e.eco, e.name);
                failed.push(format!("{}:{}", e.eco, e.name));
            }
        }
    }
    // rupm.lock 有、rupm.toml 沒有的
    if let Some(mut l) = Lock::load()? {
        // [docker] 段還在、但項目被刪掉：停掉容器（資料保留）並從 lock 移除
        let has_docker_section = text.lines().any(|line| line.trim() == "[docker]");
        let removed_docker: Vec<String> = if has_docker_section {
            l.packages
                .iter()
                .filter(|p| p.eco == "docker" && !entries.iter().any(|e| same(e, p)))
                .map(|p| p.name.clone())
                .collect()
        } else {
            vec![]
        };
        for name in &removed_docker {
            say!("{FILE} 的 [docker] 已移除 {name}：停掉容器（資料夾與 volume 保留）");
            let _ = crate::docker::lifecycle("down", Some(name), &[]);
            l.remove("docker", name);
        }
        if !removed_docker.is_empty() {
            l.save()?;
        }
        let extra: Vec<String> = l
            .packages
            .iter()
            .filter(|p| !entries.iter().any(|e| same(e, p)))
            .map(|p| format!("{}:{}", p.eco, p.name))
            .collect();
        if !extra.is_empty() {
            say!("rupm.lock 裡有、{FILE} 沒有的依賴（要移除請用 rupm remove）：{}", extra.join("、"));
        }
    }
    // manifest 裡有、rupm.toml 沒有的（從 toml 移除項目後殘留）
    for (eco, file, list) in [("rust", "Cargo.toml", cargo_list as fn(&str) -> Vec<String>), ("npm", "package.json", package_json_list), ("pip", "requirements.txt", requirements_list)] {
        if entries.iter().any(|e| e.eco == eco)
            && let Some(t) = read(file)
        {
            let extra: Vec<String> = list(&t).into_iter().filter(|d| {
                let name = d.split(['@', '=', '<', '>', ' ', '[']).next().unwrap_or(d);
                !entries.iter().any(|e| e.eco == eco && norm(&e.name) == norm(name))
            }).collect();
            if !extra.is_empty() {
                say!("注意：{file} 裡有、{FILE} 沒有的依賴（要移除請用 rupm remove）：{}", extra.join("、"));
            }
        }
    }
    say!("{FILE} 有 {} 個依賴：新裝 {added} 個，其餘已經裝好", entries.len());
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("{} 個安裝失敗：{}（其餘已完成，修好後再跑 rupm sync）", failed.len(), failed.join("、")))
    }
}

// ---------------------------------------------------------------- rupm init

/// 版本字串看起來像版本（v1.2、1.2.3、^1、>=2…）才寫進 rupm.toml，分支名稱之類的當成「最新」
fn versionish(v: &str) -> Option<String> {
    let v = v.trim();
    let t = v.trim_start_matches(['^', '~', '=', '>', '<', ' ', 'v']);
    (t.starts_with(|c: char| c.is_ascii_digit()) && !v.is_empty()).then(|| v.to_string())
}

fn github_of(git: &str) -> Option<String> {
    let r = git.strip_prefix("https://github.com/").or_else(|| git.strip_prefix("git@github.com:"))?;
    Some(r.trim_end_matches(".git").trim_end_matches('/').to_string())
}

/// 從目前資料夾裡各語言的 manifest（還有 rupm.lock）找出依賴
pub fn discover() -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    let mut push = |eco: &str, name: &str, version: Option<String>, github: Option<String>| {
        if !name.is_empty() && !out.iter().any(|e| e.eco == eco && norm(&e.name) == norm(name)) {
            out.push(Entry { eco: eco.into(), name: name.into(), version, github, source: None, image: None, ports: vec![], volumes: vec![], envs: vec![] });
        }
    };
    for (f, toml) in [("lakefile.toml", true), ("lakefile.lean", false)] {
        if let Some(t) = read(f) {
            for r in lakefile_requires(&t, toml) {
                let gh = r.git.as_deref().and_then(github_of).filter(|_| r.sub_dir.is_none());
                push("lean", &r.name, r.rev.as_deref().and_then(versionish), gh);
            }
        }
    }
    if let Some(t) = read("conanfile.txt") {
        for r in conanfile_list(&t) {
            let (n, v) = r.split_once('/').unwrap_or((&r, ""));
            push("cpp", n, versionish(v.split('@').next().unwrap_or("")), None);
        }
    }
    if let Some(t) = read(DEPS_CMAKE) {
        for n in deps_cmake_list(&t) {
            push("cpp", n.split_whitespace().next().unwrap_or(&n), None, None);
        }
    }
    if let Some(t) = read("Cargo.toml").and_then(|t| t.parse::<toml::Table>().ok()) {
        for sec in ["dependencies", "dev-dependencies", "build-dependencies"] {
            for (n, v) in t.get(sec).and_then(|d| d.as_table()).into_iter().flatten() {
                let (ver, path) = match v {
                    toml::Value::String(s) => (Some(s.clone()), false),
                    toml::Value::Table(d) => (d.get("version").and_then(|x| x.as_str()).map(String::from), d.contains_key("path")),
                    _ => (None, false),
                };
                if !path {
                    push("rust", n, ver, None);
                }
            }
        }
    }
    if let Some(t) = read("package.json") {
        for d in package_json_list(&t) {
            let (n, v) = d.rsplit_once('@').filter(|(n, _)| !n.is_empty()).unwrap_or((&d, ""));
            push("npm", n, (!v.starts_with("file:") && !v.is_empty() && v != "*").then(|| v.to_string()), None);
        }
    }
    if let Some(t) = read("requirements.txt") {
        for r in requirements_list(&t) {
            let r = r.split(['#', ';']).next().unwrap_or("").trim();
            let end = r.find(|c: char| "=<>~![ ".contains(c)).unwrap_or(r.len());
            let v = r[end..].trim();
            push("pip", &r[..end], (!v.is_empty()).then(|| v.to_string()), None);
        }
    }
    for l in langs::all() {
        for n in langs::list(l) {
            push(&l.id, &n, None, None);
        }
    }
    if let Ok(Some(lock)) = Lock::load() {
        for p in &lock.packages {
            let gh = (p.source == "github").then(|| p.git.as_deref().and_then(github_of)).flatten();
            // app / docker 從 lock 還原來源（github:owner/repo/子資料夾），init 後 sync 能重裝
            let source = if matches!(p.eco.as_str(), "app" | "docker") {
                p.git.as_deref().and_then(github_of).map(|r| match &p.subdir {
                    Some(s) if !s.is_empty() => format!("github:{r}/{s}"),
                    _ => format!("github:{r}"),
                })
            } else {
                None
            };
            if !out.iter().any(|e| e.eco == p.eco && norm(&e.name) == norm(&p.name)) {
                // docker 單一 image：還原 image/ports/volumes/envs，init 後 sync 能重裝
                let image = (p.eco == "docker" && p.source == "image").then(|| p.reference.clone()).flatten();
                out.push(Entry {
                    eco: p.eco.clone(),
                    name: p.name.clone(),
                    version: p.rev.as_deref().and_then(versionish),
                    github: gh,
                    source,
                    image,
                    ports: p.ports.clone().unwrap_or_default(),
                    volumes: p.volumes.clone().unwrap_or_default(),
                    envs: p.envs.clone().unwrap_or_default(),
                });
            }
        }
    }
    out
}

fn toml_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn toml_key(s: &str) -> String {
    if s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { s.to_string() } else { toml_str(s) }
}

/// rupm.toml 的內容
pub fn render(entries: &[Entry]) -> String {
    let mut s = String::from("# rupm.toml：這個專案各語言的依賴（rupm sync 一次裝好；格式見 https://github.com/ccc-claude-opus/rupm/blob/main/doc/rupm-toml.md）\n");
    if entries.is_empty() {
        s.push_str("# 例：\n# [lean]\n# batteries = \"*\"\n# [npm]\n# hono = \"^4\"\n");
    }
    let mut ecos: Vec<&str> = vec![];
    for e in entries {
        if !ecos.contains(&e.eco.as_str()) {
            ecos.push(&e.eco);
        }
    }
    for eco in ecos {
        s.push_str(&format!("\n[{eco}]\n"));
        for e in entries.iter().filter(|e| e.eco == eco) {
            let v = toml_str(e.version.as_deref().unwrap_or("*"));
            if let Some(img) = &e.image {
                let arr = |v: &[String]| v.iter().map(|x| toml_str(x)).collect::<Vec<_>>().join(", ");
                let mut parts = vec![format!("image = {}", toml_str(img))];
                if !e.ports.is_empty() {
                    parts.push(format!("ports = [{}]", arr(&e.ports)));
                }
                if !e.volumes.is_empty() {
                    parts.push(format!("volumes = [{}]", arr(&e.volumes)));
                }
                if !e.envs.is_empty() {
                    parts.push(format!("envs = [{}]", arr(&e.envs)));
                }
                s.push_str(&format!("{} = {{ {} }}\n", toml_key(&e.name), parts.join(", ")));
                continue;
            }
            match (&e.source, &e.github) {
                (Some(src), _) => s.push_str(&format!("{} = {{ source = {} }}\n", toml_key(&e.name), toml_str(src))),
                (None, Some(g)) => s.push_str(&format!("{} = {{ github = {}, version = {v} }}\n", toml_key(&e.name), toml_str(g))),
                (None, None) => s.push_str(&format!("{} = {v}\n", toml_key(&e.name))),
            }
        }
    }
    s
}

/// rupm init：在目前資料夾產生 rupm.toml（從現有的 manifest 與 rupm.lock 找依賴）
pub fn init(force: bool) -> Result<(), String> {
    if std::path::Path::new(FILE).exists() && !force {
        return Err(format!("{FILE} 已經存在（要重新產生請加 --force）"));
    }
    let entries = discover();
    let text = render(&entries);
    parse(&text).map_err(|e| format!("產生的 {FILE} 有問題（請回報）：{e}"))?;
    std::fs::write(FILE, &text).map_err(|e| format!("寫入 {FILE} 失敗：{e}"))?;
    if entries.is_empty() {
        say!("已建立 {FILE}（沒有找到依賴，裡面是範例）");
    } else {
        let mut by: Vec<(String, usize)> = vec![];
        for e in &entries {
            match by.iter_mut().find(|(k, _)| *k == e.eco) {
                Some((_, n)) => *n += 1,
                None => by.push((e.eco.clone(), 1)),
            }
        }
        let summary: Vec<String> = by.iter().map(|(k, n)| format!("{k} {n}")).collect();
        say!("已建立 {FILE}：{} 個依賴（{}）\n  rupm sync    # 把 rupm.toml 有、還沒寫進 rupm.lock 的裝好", entries.len(), summary.join("、"));
    }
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
        assert_eq!(e[0], Entry { eco: "lean".into(), name: "batteries".into(), version: None, github: None, source: None, ..Default::default() });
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

    #[test]
    fn render_roundtrip() {
        assert_eq!(versionish("v4.37.0").as_deref(), Some("v4.37.0"));
        assert_eq!(versionish("main"), None);
        assert_eq!(versionish("^1.7").as_deref(), Some("^1.7"));
        assert_eq!(github_of("https://github.com/leanprover-community/batteries.git").as_deref(), Some("leanprover-community/batteries"));
        let e = vec![
            Entry { eco: "lean".into(), name: "batteries".into(), version: Some("v4.37.0".into()), github: None, source: None, ..Default::default() },
            Entry { eco: "npm".into(), name: "@scope/x".into(), version: Some("^1".into()), github: None, source: None, ..Default::default() },
            Entry { eco: "lean".into(), name: "foo".into(), version: None, github: Some("o/foo".into()), source: None, ..Default::default() },
        ];
        let t = render(&e);
        assert!(t.contains("\"@scope/x\" = \"^1\"") && t.contains("foo = { github = \"o/foo\", version = \"*\" }"), "{t}");
        let back = parse(&t).unwrap();
        assert_eq!(back.len(), 3);
        assert_eq!(back.iter().find(|x| x.name == "foo").unwrap().github.as_deref(), Some("o/foo"));
        assert!(parse(&render(&[])).unwrap().is_empty());
    }

    #[test]
    fn docker_entries() {
        let t = "[docker]\ndb = { source = \"github:o/r/compose/db\" }\ncache = { image = \"redis@7\", ports = [\"6379:6379\"], volumes = [\"cachedata:/data\"], envs = [\"TZ=Asia/Taipei\"] }\n";
        let e = parse(t).unwrap();
        assert_eq!(e.len(), 2);
        let s = spec_of(&e[0]).unwrap();
        assert_eq!(s.eco, "docker");
        assert_eq!(s.app.unwrap().path, "compose/db");
        // render 後 parse 回來，source 不遺失（rupm init 用）
        let back = parse(&render(&e)).unwrap();
        assert_eq!(back.iter().find(|x| x.name == "db").unwrap().source.as_deref(), Some("github:o/r/compose/db"));
        // image 寫法：spec 是 image:redis@7，render 後不遺失
        let cache = e.iter().find(|x| x.name == "cache").unwrap();
        let s = spec_of(cache).unwrap();
        assert_eq!(s.name, "image:redis");
        assert_eq!(s.version.as_deref(), Some("7"));
        let back_cache = back.iter().find(|x| x.name == "cache").unwrap();
        assert_eq!(back_cache.image.as_deref(), Some("redis@7"));
        assert_eq!(back_cache.ports, vec!["6379:6379"]);
        assert_eq!(back_cache.volumes, vec!["cachedata:/data"]);
        assert_eq!(back_cache.envs, vec!["TZ=Asia/Taipei"]);
    }
}
