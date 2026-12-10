//! 專案層級的指令：安裝 Lean / C/C++ 依賴並寫進 rupm.lock、照 lock 還原（rupm install 不帶參數）、
//! outdated、update、tree、doctor。
use crate::git::{self, Resolved};
use crate::lock::{self, Lock, Locked};
use crate::manifest::*;
use crate::{read, tool, write};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

// ---------------------------------------------------------------- 版本解析

/// 查 git 位址的版本。strict（使用者自己指定版本）時找不到就是錯誤；否則只提醒、沿用原本的設定。
pub fn resolve(url: &str, want: Option<&str>, prefer_tag: bool, strict: bool) -> Result<Option<Resolved>, String> {
    match git::ls_remote(url) {
        Ok(r) => match r.resolve(want, prefer_tag) {
            Some(x) => Ok(Some(x)),
            None if strict => Err(format!("{url} 沒有版本 {}（可用 tag：{}）", want.unwrap_or(""), recent_tags(&r))),
            None => {
                eprintln!("注意：{url} 找不到 {}，沿用索引的設定", want.unwrap_or("預設分支"));
                Ok(None)
            }
        },
        Err(e) if strict => Err(e),
        Err(e) => {
            eprintln!("注意：無法查詢版本（{e}）；沿用索引的設定，rupm.lock 不記錄 commit");
            Ok(None)
        }
    }
}

fn recent_tags(r: &git::Remote) -> String {
    let mut tags: Vec<_> = r.tags.iter().filter_map(|(t, _)| git::version_key(t).map(|k| (k, t.clone()))).collect();
    tags.sort();
    let v: Vec<String> = tags.into_iter().rev().take(5).map(|(_, t)| t).collect();
    if v.is_empty() { "沒有".into() } else { v.join("、") }
}

fn short(sha: &str) -> &str {
    &sha[..12.min(sha.len())]
}

/// lake-manifest.json 裡某個套件實際用的 commit
pub fn lake_manifest_rev(name: &str) -> Option<String> {
    let m: Value = serde_json::from_str(&read("lake-manifest.json")?).ok()?;
    m["packages"].as_array()?.iter().find(|p| p["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))?["rev"].as_str().map(String::from)
}

// ---------------------------------------------------------------- 寫進 manifest

fn lakefile() -> Option<(&'static str, String)> {
    read("lakefile.toml").map(|t| ("lakefile.toml", t)).or_else(|| read("lakefile.lean").map(|t| ("lakefile.lean", t)))
}

/// 把 Lean 依賴寫進 lakefile；replace 時先拿掉舊的（升級版本）。回傳 false 表示本來就有、沒改
fn apply_lean(dep: &LeanDep, replace: bool) -> Result<bool, String> {
    let (file, mut t) = lakefile().ok_or("目前目錄沒有 lakefile.toml 或 lakefile.lean（先 lake new / lake init 建立 Lean 專案）")?;
    let toml = file == "lakefile.toml";
    if replace {
        let removed = if toml { lakefile_toml_remove(&t, dep.name()) } else { lakefile_lean_remove(&t, dep.name()) };
        if let Some(r) = removed {
            t = r;
        }
    }
    let new = if toml { lakefile_toml_add(&t, dep) } else { lakefile_lean_add(&t, dep) };
    match new {
        None => Ok(false),
        Some(t) => {
            write(file, &t)?;
            Ok(true)
        }
    }
}

fn apply_cmake(name: &str, git: &str, tag: &str, label: &str, subdir: &str, replace: bool) -> Result<bool, String> {
    let mut t = read(DEPS_CMAKE).unwrap_or_default();
    if replace {
        if let Some(r) = deps_cmake_remove(&t, name) {
            t = r;
        }
    }
    let Some(t) = deps_cmake_add(&t, name, git, tag, label, subdir) else { return Ok(false) };
    write(DEPS_CMAKE, &t)?;
    if let Some(c) = read("CMakeLists.txt") {
        if let Some(c) = cmakelists_include(&c) {
            write("CMakeLists.txt", &c)?;
            println!("已在 CMakeLists.txt 加上 include(cmake/rupm-deps.cmake)");
        }
    } else {
        println!("在 CMakeLists.txt 的 project(...) 後面加上 include(cmake/rupm-deps.cmake)");
    }
    Ok(true)
}

fn apply_conan(reference: &str, replace: bool) -> Result<bool, String> {
    let mut t = read("conanfile.txt").unwrap_or_else(|| CONANFILE_NEW.to_string());
    let name = reference.split('/').next().unwrap_or(reference);
    if replace {
        if let Some(r) = conanfile_remove(&t, name) {
            t = r;
        }
    }
    let Some(t) = conanfile_add(&t, reference) else { return Ok(false) };
    write("conanfile.txt", &t)?;
    Ok(true)
}

// ---------------------------------------------------------------- install

/// 安裝 Lean 套件：解析版本（預設最新的穩定 tag）、寫進 lakefile、記到 rupm.lock
pub fn install_lean(p: &Value, sync: bool, want: Option<&str>) -> Result<(), String> {
    let i = &p["install"];
    let name = i["lake"].as_str().or(p["name"].as_str()).ok_or("索引資料缺少套件名稱")?.to_string();
    let git_url = i["git"].as_str().map(String::from);
    let mut rec = Locked { eco: "lean".into(), name: name.clone(), git: git_url.clone(), ..Default::default() };
    // 指定了版本的 Reservoir 套件改用 git 依賴（Reservoir 的版本由 lake 決定）
    let dep = match (i["scope"].as_str(), want) {
        (Some(scope), None) => {
            rec.source = "reservoir".into();
            rec.scope = Some(scope.to_string());
            LeanDep::Scope { name: name.clone(), scope: scope.to_string() }
        }
        _ => {
            let git_url = git_url.ok_or("索引資料缺少 git 位址")?;
            let index_rev = i["rev"].as_str().unwrap_or("main");
            let r = resolve(&git_url, Some(want.unwrap_or(index_rev)), want.is_none(), want.is_some())?;
            let rev = r.as_ref().map(|r| r.label.clone()).unwrap_or_else(|| index_rev.to_string());
            rec.source = "git".into();
            rec.rev = Some(rev.clone());
            rec.commit = r.map(|r| r.commit);
            rec.subdir = i["subDir"].as_str().filter(|s| !s.is_empty()).map(String::from);
            LeanDep::Git { name: name.clone(), git: git_url, rev, sub_dir: rec.subdir.clone() }
        }
    };
    let file = lakefile().map(|(f, _)| f).unwrap_or("lakefile");
    let at = rec.rev.as_ref().map(|r| format!(" @ {r}")).unwrap_or_default();
    if apply_lean(&dep, false)? {
        println!("已加到 {file}：{name}{at}");
    } else {
        println!("{file} 已經有 {name}");
        if Lock::load()?.is_some_and(|l| l.get("lean", &name).is_some()) {
            return Ok(());
        }
    }
    if sync {
        tool("lake", &["update", &name])?;
        if let Some(c) = lake_manifest_rev(&name) {
            rec.commit = Some(c);
        }
    }
    lock::record(rec)?;
    Ok(())
}

/// 安裝 C/C++ 套件：ConanCenter 有的寫進 conanfile.txt；否則 CMake FetchContent，GIT_TAG 固定成 commit
pub fn install_cpp(p: &Value, sync: bool, want: Option<&str>) -> Result<(), String> {
    let i = &p["install"];
    let name = p["name"].as_str().unwrap_or("").to_string();
    if let Some(index_ref) = i["conan"].as_str() {
        let reference = match want {
            Some(v) => format!("{}/{v}", index_ref.split('/').next().unwrap_or(&name)),
            None => index_ref.to_string(),
        };
        if Path::new("conanfile.py").exists() && !Path::new("conanfile.txt").exists() {
            println!("這個專案用 conanfile.py，請在 requirements() 裡加上：\n    self.requires(\"{reference}\")");
            return Ok(());
        }
        if apply_conan(&reference, false)? {
            println!("已加到 conanfile.txt：{reference}");
        } else {
            println!("conanfile.txt 已經有 {name}");
        }
        lock::record(Locked { eco: "cpp".into(), name: name.clone(), source: "conan".into(), reference: Some(reference), ..Default::default() })?;
        if Path::new("CMakeLists.txt").exists() {
            println!("在 CMakeLists.txt 用 find_package({name}) 與 target_link_libraries 連結（名稱見 conan 的輸出）");
        }
        return if sync { tool("conan", &["install", ".", "--build=missing"]) } else { Ok(()) };
    }
    let git_url = i["git"].as_str().ok_or("索引資料缺少 git 位址")?;
    let index_tag = i["tag"].as_str().unwrap_or("main");
    let subdir = i["subdir"].as_str().unwrap_or("");
    let r = resolve(git_url, Some(want.unwrap_or(index_tag)), want.is_none(), want.is_some())?;
    let (tag, label) = match &r {
        Some(r) => (r.commit.clone(), r.label.clone()),
        None => (index_tag.to_string(), index_tag.to_string()),
    };
    if apply_cmake(&name, git_url, &tag, &label, subdir, false)? {
        println!("已加到 {DEPS_CMAKE}：{name}（{git_url} @ {label}{}）", r.as_ref().map(|r| format!("，{}", short(&r.commit))).unwrap_or_default());
    } else {
        println!("{DEPS_CMAKE} 已經有 {name}");
        if Lock::load()?.is_some_and(|l| l.get("cpp", &name).is_some()) {
            return Ok(());
        }
    }
    if i["cmake"] == Value::Bool(false) {
        println!("注意：{name} 沒有 CMakeLists.txt，FetchContent 只會下載原始碼（變數 {}_SOURCE_DIR）", cmake_id(&name));
    }
    lock::record(Locked {
        eco: "cpp".into(),
        name,
        source: "git".into(),
        git: Some(git_url.to_string()),
        rev: Some(label),
        commit: r.map(|r| r.commit),
        subdir: Some(subdir.to_string()).filter(|s| !s.is_empty()),
        ..Default::default()
    })
}

// ---------------------------------------------------------------- 還原

fn lean_dep_of(p: &Locked) -> Result<LeanDep, String> {
    Ok(match p.source.as_str() {
        "reservoir" => LeanDep::Scope { name: p.name.clone(), scope: p.scope.clone().ok_or_else(|| format!("rupm.lock 的 lean:{} 缺少 scope", p.name))? },
        _ => LeanDep::Git {
            name: p.name.clone(),
            git: p.git.clone().ok_or_else(|| format!("rupm.lock 的 lean:{} 缺少 git", p.name))?,
            rev: p.rev.clone().or(p.commit.clone()).unwrap_or_else(|| "main".into()),
            sub_dir: p.subdir.clone(),
        },
    })
}

/// 依 rupm.lock 安裝：manifest 缺的補上、版本不一致的提醒、應用沒下載的照 commit 下載
pub fn restore(opts: &crate::app::AppOpts) -> Result<(), String> {
    let lock = Lock::load()?.ok_or("目前目錄沒有 rupm.lock；要安裝套件請寫 rupm install <套件>")?;
    if lock.packages.is_empty() {
        println!("rupm.lock 沒有任何套件");
        return Ok(());
    }
    let (mut added, mut drift) = (0, 0);
    let mut conan = false;
    for p in &lock.packages {
        let id = format!("{}:{}", p.eco, p.name);
        match (p.eco.as_str(), p.source.as_str()) {
            ("lean", _) => {
                let dep = lean_dep_of(p)?;
                if apply_lean(&dep, false)? {
                    println!("已加到 lakefile：{id}");
                    added += 1;
                } else if let (Some(want), Some((f, t))) = (&p.rev, lakefile()) {
                    let have = if f == "lakefile.toml" { lakefile_toml_rev(&t, &p.name) } else { lakefile_lean_rev(&t, &p.name) };
                    if have.as_deref().is_some_and(|h| h != want) {
                        println!("注意：{f} 的 {id} 是 {}，rupm.lock 是 {want}（要照 lock：rupm remove {id} && rupm install）", have.unwrap_or_default());
                        drift += 1;
                    }
                }
                if let (Some(c), Some(m)) = (&p.commit, lake_manifest_rev(&p.name)) {
                    if *c != m {
                        println!("注意：lake-manifest.json 的 {id} 是 {}，rupm.lock 是 {}（lake update {} 後再 rupm install {id} 更新 lock）", short(&m), short(c), p.name);
                        drift += 1;
                    }
                }
            }
            ("cpp", "conan") => {
                let r = p.reference.clone().ok_or_else(|| format!("rupm.lock 的 {id} 缺少 reference"))?;
                conan = true;
                if apply_conan(&r, false)? {
                    println!("已加到 conanfile.txt：{r}");
                    added += 1;
                } else if let Some(have) = read("conanfile.txt").and_then(|t| conanfile_ref(&t, &p.name)) {
                    if have != r {
                        println!("注意：conanfile.txt 是 {have}，rupm.lock 是 {r}");
                        drift += 1;
                    }
                }
            }
            ("cpp", _) => {
                let git = p.git.clone().ok_or_else(|| format!("rupm.lock 的 {id} 缺少 git"))?;
                let tag = p.commit.clone().or(p.rev.clone()).unwrap_or_else(|| "main".into());
                let label = p.rev.clone().unwrap_or_default();
                if apply_cmake(&p.name, &git, &tag, &label, p.subdir.as_deref().unwrap_or(""), false)? {
                    println!("已加到 {DEPS_CMAKE}：{id} @ {label}");
                    added += 1;
                } else if let Some(have) = read(DEPS_CMAKE).and_then(|t| deps_cmake_tag(&t, &p.name)) {
                    if have != tag {
                        println!("注意：{DEPS_CMAKE} 的 {id} 是 {have}，rupm.lock 是 {tag}");
                        drift += 1;
                    }
                }
            }
            ("app", _) => {
                let dir = p.dir.clone().unwrap_or_else(|| p.name.clone());
                if Path::new(&dir).exists() {
                    continue;
                }
                let rec = serde_json::json!({"name": p.name, "install": {"git": p.git, "branch": p.rev, "path": p.subdir.clone().unwrap_or_default(), "app": p.app}});
                let o = crate::app::AppOpts { to: Some(dir), app: p.app.clone(), sync: opts.sync, ..crate::app::AppOpts::default() };
                crate::app::install(&rec, &o, None, p.commit.as_deref())?;
                added += 1;
            }
            _ => println!("略過不認得的項目 {id}（來源 {}）", p.source),
        }
    }
    println!("rupm.lock 有 {} 個套件：補上 {added} 個{}", lock.packages.len(), if drift > 0 { format!("，{drift} 個跟 lock 不一致") } else { "，其餘都跟 lock 一致".into() });
    if opts.sync && conan && added > 0 {
        tool("conan", &["install", ".", "--build=missing"])?;
    }
    Ok(())
}

// ---------------------------------------------------------------- outdated / update

/// 一個依賴可以升級到的版本
pub struct Newer {
    pub pkg: Locked,
    pub current: String,
    pub latest: String,
    /// git：新的 commit；conan：新的 reference
    pub target: Option<Resolved>,
    pub reference: Option<String>,
}

fn latest_conan(name: &str) -> Option<String> {
    let p = crate::net::get_json(&format!("{}/api/pkg/cpp/{name}", crate::net::registry())).ok()??;
    p["install"]["conan"].as_str().map(String::from)
}

/// 找出有新版的依賴（names 不是空的就只看這些）
pub fn find_outdated(lock: &Lock, names: &[String]) -> Vec<Newer> {
    let mut out = vec![];
    for p in &lock.packages {
        if !names.is_empty() && !names.iter().any(|n| n.eq_ignore_ascii_case(&p.name) || n.eq_ignore_ascii_case(&format!("{}:{}", p.eco, p.name))) {
            continue;
        }
        if p.source == "conan" {
            let cur = p.reference.clone().unwrap_or_default();
            if let Some(l) = latest_conan(&p.name).filter(|l| *l != cur) {
                out.push(Newer { pkg: p.clone(), current: cur, latest: l.clone(), target: None, reference: Some(l) });
            }
            continue;
        }
        if p.source == "reservoir" {
            continue; // 版本由 lake 決定：lake update
        }
        let Some(url) = &p.git else { continue };
        let remote = match git::ls_remote(url) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{}:{}：{e}", p.eco, p.name);
                continue;
            }
        };
        let rev = p.rev.clone().unwrap_or_default();
        // 釘在 tag 上：看有沒有更新的穩定 tag；跟著分支：看分支有沒有新的 commit
        let target = if git::version_key(&rev).is_some() && remote.tags.iter().any(|(t, _)| *t == rev) {
            remote.resolve(None, true).filter(|r| git::version_key(&r.label) > git::version_key(&rev))
        } else {
            remote.resolve(Some(&rev), false).filter(|r| Some(&r.commit) != p.commit.as_ref())
        };
        if let Some(t) = target {
            let current = match &p.commit {
                Some(c) if t.label == rev => format!("{rev} ({})", short(c)),
                _ => rev.clone(),
            };
            let latest = if t.label == rev { format!("{} ({})", t.label, short(&t.commit)) } else { t.label.clone() };
            out.push(Newer { pkg: p.clone(), current, latest, target: Some(t), reference: None });
        }
    }
    out
}

pub fn outdated() -> Result<(), String> {
    let lock = Lock::load()?.ok_or("目前目錄沒有 rupm.lock（用 rupm install <套件> 安裝後才會有）")?;
    let list = find_outdated(&lock, &[]);
    if list.is_empty() {
        println!("rupm.lock 的 {} 個套件都是最新的", lock.packages.len());
    } else {
        let w = list.iter().map(|n| n.pkg.eco.len() + n.pkg.name.len() + 1).max().unwrap_or(0);
        let wc = list.iter().map(|n| n.current.chars().count()).max().unwrap_or(0);
        for n in &list {
            println!("{:<w$}  {:<wc$}  →  {}", format!("{}:{}", n.pkg.eco, n.pkg.name), n.current, n.latest);
        }
        println!("\n升級：rupm update（全部）或 rupm update <套件>");
    }
    if lock.packages.iter().any(|p| p.source == "reservoir") {
        println!("Reservoir 的 Lean 套件由 lake 決定版本：lake update");
    }
    Ok(())
}

pub fn update(names: &[String], sync: bool) -> Result<(), String> {
    let mut lock = Lock::load()?.ok_or("目前目錄沒有 rupm.lock（用 rupm install <套件> 安裝後才會有）")?;
    for n in names {
        if !lock.packages.iter().any(|p| n.eq_ignore_ascii_case(&p.name) || n.eq_ignore_ascii_case(&format!("{}:{}", p.eco, p.name))) {
            return Err(format!("rupm.lock 裡沒有 {n}"));
        }
    }
    let list = find_outdated(&lock, names);
    if list.is_empty() {
        println!("沒有要升級的套件");
        return Ok(());
    }
    let mut lean_updated = vec![];
    for n in list {
        let mut p = n.pkg.clone();
        let id = format!("{}:{}", p.eco, p.name);
        match (p.eco.as_str(), &n.target, &n.reference) {
            (_, _, Some(r)) => {
                apply_conan(r, true)?;
                p.reference = Some(r.clone());
            }
            ("lean", Some(t), _) => {
                p.rev = Some(t.label.clone());
                p.commit = Some(t.commit.clone());
                apply_lean(&lean_dep_of(&p)?, true)?;
                lean_updated.push(p.name.clone());
            }
            ("cpp", Some(t), _) => {
                apply_cmake(&p.name, p.git.as_deref().unwrap_or(""), &t.commit, &t.label, p.subdir.as_deref().unwrap_or(""), true)?;
                p.rev = Some(t.label.clone());
                p.commit = Some(t.commit.clone());
            }
            ("app", Some(_), _) => {
                println!("{id}：有新版 {}（應用的升級會在 rupm upgrade 支援；目前請刪掉資料夾後 rupm install {id}）", n.latest);
                continue;
            }
            _ => continue,
        }
        println!("已升級 {id}：{} → {}", n.current, n.latest);
        lock.upsert(p);
    }
    lock.save()?;
    if sync {
        for name in lean_updated {
            tool("lake", &["update", &name])?;
        }
        if lock.packages.iter().any(|p| p.source == "conan") && Path::new("conanfile.txt").exists() {
            tool("conan", &["install", ".", "--build=missing"])?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- tree

pub fn tree() -> Result<(), String> {
    let lock = Lock::load()?;
    let mut any = false;
    if let Some(l) = &lock {
        for eco in ["lean", "cpp", "app"] {
            let ps: Vec<&Locked> = l.packages.iter().filter(|p| p.eco == eco).collect();
            if ps.is_empty() {
                continue;
            }
            any = true;
            println!("\x1b[1m{eco}\x1b[0m（rupm.lock）");
            for p in ps {
                let ver = p.reference.clone().or(p.rev.clone()).unwrap_or_else(|| p.source.clone());
                let c = p.commit.as_deref().map(|c| format!(" {}", short(c))).unwrap_or_default();
                let src = p.git.clone().or(p.scope.as_ref().map(|s| format!("Reservoir {s}"))).unwrap_or_else(|| "ConanCenter".into());
                println!("├── {} {ver}{c}  \x1b[2m{src}{}\x1b[0m", p.name, p.subdir.as_ref().map(|s| format!(" /{s}")).unwrap_or_default());
            }
        }
    }
    // lake 的間接依賴
    if let Some(m) = read("lake-manifest.json").and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        let pkgs = m["packages"].as_array().cloned().unwrap_or_default();
        let inherited: Vec<&Value> = pkgs.iter().filter(|p| p["inherited"] == Value::Bool(true)).collect();
        if !inherited.is_empty() {
            any = true;
            println!("\x1b[1mlean 間接依賴\x1b[0m（lake-manifest.json）");
            for p in inherited {
                println!("│   ├── {} {}", p["name"].as_str().unwrap_or("?"), short(p["rev"].as_str().unwrap_or("")));
            }
        }
    }
    for (file, cmd) in [("Cargo.toml", "cargo tree"), ("package.json", "npm ls"), ("requirements.txt", "pip list")] {
        if Path::new(file).exists() {
            any = true;
            println!("{file}：用 {cmd} 看完整的依賴樹");
        }
    }
    if !any {
        println!("目前目錄沒有 rupm.lock，也沒有認得的 manifest");
    }
    Ok(())
}

// ---------------------------------------------------------------- doctor

const TOOLS: [(&str, &[&str], &str, &str); 11] = [
    ("git", &["--version"], "all", "https://git-scm.com/downloads"),
    ("elan", &["--version"], "lean", "curl https://elan.lean-lang.org/elan-init.sh -sSf | sh"),
    ("lake", &["--version"], "lean", "裝好 elan 就有（elan default stable）"),
    ("cmake", &["--version"], "cpp", "https://cmake.org/download/（macOS：brew install cmake）"),
    ("conan", &["--version"], "cpp", "pip install conan"),
    ("cargo", &["--version"], "rust", "https://rustup.rs"),
    ("node", &["--version"], "npm", "https://nodejs.org"),
    ("npm", &["--version"], "npm", "跟 node 一起安裝"),
    ("python3", &["--version"], "pip", "https://www.python.org/downloads/"),
    ("rucloud", &["--version"], "app", "cargo install rucloud"),
    ("npx", &["--version"], "app", "跟 node 一起安裝（部署到 Cloudflare 用 npx wrangler）"),
];

pub fn version_of(prog: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(prog).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    Some(text.lines().next().unwrap_or("").trim().to_string())
}

pub fn doctor() -> Result<(), String> {
    let used: Vec<&str> = crate::detect_ecos(Path::new("."));
    let has_app = Lock::load().ok().flatten().is_some_and(|l| l.packages.iter().any(|p| p.eco == "app"));
    println!("rupm {}；註冊網站 {}", env!("CARGO_PKG_VERSION"), crate::net::registry());
    match crate::net::get_json(&format!("{}/api/ecosystems", crate::net::registry())) {
        Ok(_) => println!("  ✓ 連得到註冊網站"),
        Err(e) => println!("  ✗ 連不到註冊網站：{e}"),
    }
    if !used.is_empty() {
        println!("目前的專案：{}", used.join("、"));
    }
    let mut missing_needed = 0;
    for (prog, args, eco, hint) in TOOLS {
        let needed = eco == "all" || used.contains(&eco) || (eco == "app" && has_app);
        match version_of(prog, args) {
            Some(v) => println!("  ✓ {prog:<8} {v}"),
            None if needed => {
                missing_needed += 1;
                println!("  ✗ {prog:<8} 找不到（這個專案需要）→ {hint}");
            }
            None => println!("  · {prog:<8} 沒有安裝（{eco} 用）→ {hint}"),
        }
    }
    if Path::new("rupm.lock").exists() {
        match Lock::load() {
            Ok(Some(l)) => println!("  ✓ rupm.lock：{} 個套件", l.packages.len()),
            Ok(None) => {}
            Err(e) => println!("  ✗ {e}"),
        }
    }
    if missing_needed > 0 { Err(format!("缺少 {missing_needed} 個這個專案需要的工具")) } else { Ok(()) }
}
