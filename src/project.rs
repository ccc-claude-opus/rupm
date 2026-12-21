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
                esay!("注意：{url} 找不到 {}，沿用索引的設定", want.unwrap_or("預設分支"));
                Ok(None)
            }
        },
        Err(e) if strict => Err(e),
        Err(e) => {
            esay!("注意：無法查詢版本（{e}）；沿用索引的設定，rupm.lock 不記錄 commit");
            Ok(None)
        }
    }
}

pub(crate) fn recent_tags(r: &git::Remote) -> String {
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
            say!("已在 CMakeLists.txt 加上 include(cmake/rupm-deps.cmake)");
        }
    } else {
        say!("在 CMakeLists.txt 的 project(...) 後面加上 include(cmake/rupm-deps.cmake)");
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

/// Lean 套件要用的版本：有 lean-toolchain 時挑相容的；want 是使用者指定的版本（不檢查相容、只提醒）
fn lean_version(url: &str, want: Option<&str>, index_rev: Option<&str>, subdir: Option<&str>) -> Result<Option<Resolved>, String> {
    let Some(project) = crate::lean::effective_toolchain() else {
        return match index_rev {
            Some(rev) => resolve(url, Some(want.unwrap_or(rev)), want.is_none(), want.is_some()),
            None => match want {
                Some(w) => resolve(url, Some(w), false, true),
                None => Ok(None),
            },
        };
    };
    let pt = crate::lean::tc_short(&project).to_string();
    if let Some(w) = want {
        let r = resolve(url, Some(w), false, true)?.expect("strict");
        if let Some(tc) = crate::lean::toolchain_at(url, &r.commit, subdir) {
            if crate::lean::tc_cmp(&tc, &project) != Some(std::cmp::Ordering::Equal) {
                esay!("注意：{w} 用的是 {}，你的專案是 {pt}；可能編不過", crate::lean::tc_short(&tc));
            }
        }
        return Ok(Some(r));
    }
    let remote = match git::ls_remote(url) {
        Ok(r) => r,
        Err(e) => {
            esay!("注意：無法查詢版本（{e}）；沿用索引的設定");
            return Ok(None);
        }
    };
    use crate::lean::Pick;
    match crate::lean::pick(url, &remote, subdir, &project) {
        Pick::Exact(c) => {
            say!("跟專案的 {pt} 相容的最新版：{}", c.version.label);
            Ok(Some(c.version))
        }
        Pick::Older(c) => {
            esay!(
                "注意：沒有用 {pt} 的版本；改用 {}（{}，比專案舊，多半能用但不保證）",
                c.version.label,
                c.toolchain.as_deref().map(crate::lean::tc_short).unwrap_or("?")
            );
            Ok(Some(c.version))
        }
        Pick::None { newest } => {
            let hint = match newest {
                Some(c) => match c.toolchain {
                    Some(tc) => format!(
                        "最新版 {} 用的是 {}。可以把專案的 lean-toolchain 改成 {tc} 再裝，或指定版本：rupm install lean:<名稱>@{}",
                        c.version.label,
                        crate::lean::tc_short(&tc),
                        c.version.label
                    ),
                    None => format!("讀不到它的 lean-toolchain；可以指定版本：rupm install lean:<名稱>@{}", c.version.label),
                },
                None => "它沒有任何版本".into(),
            };
            Err(format!("{url} 沒有跟你的專案（{pt}）相容的版本。{hint}"))
        }
    }
}

/// 安裝 Lean 套件：解析版本（有 lean-toolchain 時挑相容的，否則最新的穩定 tag）、寫進 lakefile、記到 rupm.lock
pub fn install_lean(p: &Value, sync: bool, want: Option<&str>) -> Result<(), String> {
    let i = &p["install"];
    let name = i["lake"].as_str().or(p["name"].as_str()).ok_or("索引資料缺少套件名稱")?.to_string();
    let git_url = i["git"].as_str().map(String::from);
    let subdir = i["subDir"].as_str().filter(|s| !s.is_empty()).map(String::from);
    let mut rec = Locked { eco: "lean".into(), name: name.clone(), git: git_url.clone(), subdir: subdir.clone(), ..Default::default() };
    let dep = match i["scope"].as_str() {
        Some(scope) => {
            // Reservoir 套件：有 toolchain 或指定版本時加上 rev（tag），否則由 lake 決定
            let r = match &git_url {
                Some(u) => lean_version(u, want, None, subdir.as_deref()).map_err(|e| e.replace("<名稱>", &name))?,
                None if want.is_some() => return Err("索引資料缺少 git 位址，無法指定版本".into()),
                None => None,
            };
            rec.source = "reservoir".into();
            rec.scope = Some(scope.to_string());
            rec.rev = r.as_ref().map(|r| r.label.clone());
            rec.commit = r.map(|r| r.commit);
            LeanDep::Scope { name: name.clone(), scope: scope.to_string(), rev: rec.rev.clone() }
        }
        None => {
            let git_url = git_url.ok_or("索引資料缺少 git 位址")?;
            let index_rev = i["rev"].as_str().unwrap_or("main");
            let r = lean_version(&git_url, want, Some(index_rev), subdir.as_deref()).map_err(|e| e.replace("<名稱>", &name))?;
            let rev = r.as_ref().map(|r| r.label.clone()).unwrap_or_else(|| index_rev.to_string());
            rec.source = "git".into();
            rec.rev = Some(rev.clone());
            rec.commit = r.map(|r| r.commit);
            LeanDep::Git { name: name.clone(), git: git_url, rev, sub_dir: subdir.clone() }
        }
    };
    if let (Some(u), Some(c)) = (&rec.git, &rec.commit) {
        crate::lean::warn_shared(u, c, subdir.as_deref());
    }
    let file = lakefile().map(|(f, _)| f).unwrap_or("lakefile");
    let at = rec.rev.as_ref().map(|r| format!(" @ {r}")).unwrap_or_default();
    if apply_lean(&dep, false)? {
        say!("已加到 {file}：{name}{at}");
    } else {
        say!("{file} 已經有 {name}");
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
            // 版本範圍：conan 的寫法是 name/[^1.7]、name/[>=1.2 <2]
            Some(v) if crate::git::is_req(v) => format!("{}/[{v}]", index_ref.split('/').next().unwrap_or(&name)),
            Some(v) => format!("{}/{v}", index_ref.split('/').next().unwrap_or(&name)),
            None => index_ref.to_string(),
        };
        if Path::new("conanfile.py").exists() && !Path::new("conanfile.txt").exists() {
            say!("這個專案用 conanfile.py，請在 requirements() 裡加上：\n    self.requires(\"{reference}\")");
            return Ok(());
        }
        if sync && version_of("conan", &["--version"]).is_none() {
            return Err("找不到 conan，請先安裝（pip install conan，或 rupm setup cpp）；只寫設定不安裝：加 --no-sync".into());
        }
        if apply_conan(&reference, false)? {
            say!("已加到 conanfile.txt：{reference}");
        } else {
            say!("conanfile.txt 已經有 {name}");
        }
        lock::record(Locked { eco: "cpp".into(), name: name.clone(), source: "conan".into(), reference: Some(reference), ..Default::default() })?;
        if Path::new("CMakeLists.txt").exists() {
            say!("在 CMakeLists.txt 用 find_package({name}) 與 target_link_libraries 連結（名稱見 conan 的輸出）");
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
        say!("已加到 {DEPS_CMAKE}：{name}（{git_url} @ {label}{}）", r.as_ref().map(|r| format!("，{}", short(&r.commit))).unwrap_or_default());
    } else {
        say!("{DEPS_CMAKE} 已經有 {name}");
        if Lock::load()?.is_some_and(|l| l.get("cpp", &name).is_some()) {
            return Ok(());
        }
    }
    if i["cmake"] == Value::Bool(false) {
        say!("注意：{name} 沒有 CMakeLists.txt，FetchContent 只會下載原始碼（變數 {}_SOURCE_DIR）", cmake_id(&name));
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
        "reservoir" => LeanDep::Scope { name: p.name.clone(), scope: p.scope.clone().ok_or_else(|| format!("rupm.lock 的 lean:{} 缺少 scope", p.name))?, rev: p.rev.clone() },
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
    restore_n(opts).map(|_| ())
}

/// 照 rupm.lock 補齊；回傳跟 lock 不一致的個數
pub fn restore_n(opts: &crate::app::AppOpts) -> Result<usize, String> {
    let lock = Lock::load()?.ok_or("目前目錄沒有 rupm.lock；要安裝套件請寫 rupm install <套件>")?;
    if lock.packages.is_empty() {
        say!("rupm.lock 沒有任何套件");
        return Ok(0);
    }
    let (mut added, mut drift) = (0, 0);
    let mut conan = false;
    for p in &lock.packages {
        let id = format!("{}:{}", p.eco, p.name);
        match (p.eco.as_str(), p.source.as_str()) {
            ("lean", _) if p.bins.is_some() => {
                if crate::leanbin::restore(p, opts.sync)? {
                    added += 1;
                }
            }
            ("lean", _) => {
                let dep = lean_dep_of(p)?;
                if apply_lean(&dep, false)? {
                    say!("已加到 lakefile：{id}");
                    added += 1;
                } else if let (Some(want), Some((f, t))) = (&p.rev, lakefile()) {
                    let have = if f == "lakefile.toml" { lakefile_toml_rev(&t, &p.name) } else { lakefile_lean_rev(&t, &p.name) };
                    if have.as_deref().is_some_and(|h| h != want) {
                        say!("注意：{f} 的 {id} 是 {}，rupm.lock 是 {want}（要照 lock：rupm remove {id} && rupm install）", have.unwrap_or_default());
                        drift += 1;
                    }
                }
                if let (Some(c), Some(m)) = (&p.commit, lake_manifest_rev(&p.name)) {
                    if *c != m {
                        say!("注意：lake-manifest.json 的 {id} 是 {}，rupm.lock 是 {}（lake update {} 後再 rupm install {id} 更新 lock）", short(&m), short(c), p.name);
                        drift += 1;
                    }
                }
            }
            ("cpp", "conan") => {
                let r = p.reference.clone().ok_or_else(|| format!("rupm.lock 的 {id} 缺少 reference"))?;
                conan = true;
                if apply_conan(&r, false)? {
                    say!("已加到 conanfile.txt：{r}");
                    added += 1;
                } else if let Some(have) = read("conanfile.txt").and_then(|t| conanfile_ref(&t, &p.name)) {
                    if have != r {
                        say!("注意：conanfile.txt 是 {have}，rupm.lock 是 {r}");
                        drift += 1;
                    }
                }
            }
            ("cpp", _) => {
                let git = p.git.clone().ok_or_else(|| format!("rupm.lock 的 {id} 缺少 git"))?;
                let tag = p.commit.clone().or(p.rev.clone()).unwrap_or_else(|| "main".into());
                let label = p.rev.clone().unwrap_or_default();
                if apply_cmake(&p.name, &git, &tag, &label, p.subdir.as_deref().unwrap_or(""), false)? {
                    say!("已加到 {DEPS_CMAKE}：{id} @ {label}");
                    added += 1;
                } else if let Some(have) = read(DEPS_CMAKE).and_then(|t| deps_cmake_tag(&t, &p.name)) {
                    if have != tag {
                        say!("注意：{DEPS_CMAKE} 的 {id} 是 {have}，rupm.lock 是 {tag}");
                        drift += 1;
                    }
                }
            }
            ("rust" | "npm" | "pip", "github") => {
                // 子資料夾套件（cargo / npm 的 git 依賴不支援子資料夾）：
                // 快取不見了就重新取得，Cargo.toml / package.json 的本機路徑指向這裡
                let git = p.git.clone().ok_or_else(|| format!("rupm.lock 的 {id} 缺少 git"))?;
                let commit = p.commit.clone().or(p.rev.clone()).ok_or_else(|| format!("rupm.lock 的 {id} 缺少 commit"))?;
                let sub = p.subdir.clone().unwrap_or_default();
                let dir = p.dir.clone().ok_or_else(|| format!("rupm.lock 的 {id} 缺少 dir"))?;
                if !Path::new(&dir).is_dir() {
                    crate::app::fetch_dir(&git, &commit, &sub, Path::new(&dir))?;
                    say!("已重新取得 {id}（{git} @ {}）", short(&commit));
                    added += 1;
                }
            }
            ("hf" | "dataset", _) => {
                if crate::hf::restore(p, opts.sync)? {
                    added += 1;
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
            ("docker", "image") => {
                // 單一 image：pull 回來（--no-sync 不啟動）
                let reference = p.reference.clone().unwrap_or_default();
                let o = crate::app::AppOpts { app: Some(p.name.clone()), sync: opts.sync, ports: p.ports.clone().unwrap_or_default(), volumes: p.volumes.clone().unwrap_or_default(), envs: p.envs.clone().unwrap_or_default(), ..crate::app::AppOpts::default() };
                crate::docker::install_image(&reference, None, &o)?;
                added += 1;
            }
            ("docker", _) => {
                let dir = p.dir.clone().unwrap_or_else(|| p.name.clone());
                if Path::new(&dir).exists() {
                    continue;
                }
                let rec = serde_json::json!({"name": p.name, "install": {"git": p.git, "branch": p.rev, "path": p.subdir.clone().unwrap_or_default()}});
                let o = crate::app::AppOpts { to: Some(dir), sync: opts.sync, ..crate::app::AppOpts::default() };
                crate::docker::install(&rec, &o, None, p.commit.as_deref())?;
                added += 1;
            }
            (eco, _) if crate::langs::get(eco).is_some() => {
                let l = crate::langs::get(eco).unwrap();
                let repo = p.git.as_deref().and_then(|g| g.strip_prefix("https://github.com/")).unwrap_or("").trim_end_matches(".git");
                let pkg = serde_json::json!({"name": p.name, "repo": repo, "install": {"git": p.git, "subdir": p.subdir}});
                let (rev, commit) = (p.rev.clone().unwrap_or_default(), p.commit.clone().unwrap_or_default());
                if crate::langs::list(l).iter().any(|d| d == p.name.rsplit('/').next().unwrap_or(&p.name)) {
                    continue;
                }
                crate::langs::install(l, &p.name, Some(&pkg), None, opts.sync, Some((&rev, &commit)), false)?;
                added += 1;
            }
            _ => say!("略過不認得的項目 {id}（來源 {}）", p.source),
        }
    }
    say!("rupm.lock 有 {} 個套件：補上 {added} 個{}", lock.packages.len(), if drift > 0 { format!("，{drift} 個跟 lock 不一致") } else { "，其餘都跟 lock 一致".into() });
    if opts.sync && conan && added > 0 {
        tool("conan", &["install", ".", "--build=missing"])?;
    }
    Ok(drift)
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
        if p.bins.is_some() {
            continue; // --bin 裝的執行檔，不是專案依賴
        }
        if p.eco == "hf" || p.eco == "dataset" {
            let cur = p.commit.as_deref().unwrap_or("").chars().take(12).collect::<String>();
            if let Some(t) = crate::hf::newer(p) {
                out.push(Newer { pkg: p.clone(), current: cur, latest: format!("{}（{}）", t.label, &t.commit[..12.min(t.commit.len())]), target: Some(t), reference: None });
            }
            continue;
        }
        if p.source == "conan" {
            let cur = p.reference.clone().unwrap_or_default();
            if let Some(l) = latest_conan(&p.name).filter(|l| *l != cur) {
                out.push(Newer { pkg: p.clone(), current: cur, latest: l.clone(), target: None, reference: Some(l) });
            }
            continue;
        }
        if p.source == "reservoir" && p.rev.is_none() {
            continue; // 版本由 lake 決定：lake update
        }
        if crate::langs::get(&p.eco).is_some_and(|l| l.install.versions.as_deref() == Some("veryl-pub")) {
            continue; // Veryl 的版本範圍由 veryl update 處理
        }
        let Some(url) = &p.git else { continue };
        let remote = match git::ls_remote(url) {
            Ok(r) => r,
            Err(e) => {
                esay!("{}:{}：{e}", p.eco, p.name);
                continue;
            }
        };
        let rev = p.rev.clone().unwrap_or_default();
        let pinned = git::version_key(&rev).is_some() && remote.tags.iter().any(|(t, _)| *t == rev);
        // Lean 專案有 lean-toolchain：只建議相容的版本
        if p.eco == "lean" && pinned {
            if let Some(project) = crate::lean::effective_toolchain() {
                use crate::lean::Pick;
                let best = match crate::lean::pick(url, &remote, p.subdir.as_deref(), &project) {
                    Pick::Exact(c) | Pick::Older(c) => Some(c),
                    Pick::None { .. } => None,
                };
                let newer = best.filter(|c| git::version_key(&c.version.label) > git::version_key(&rev));
                let latest = remote.resolve(None, true).filter(|r| git::version_key(&r.label) > git::version_key(&rev));
                match newer {
                    Some(c) => out.push(Newer { pkg: p.clone(), current: rev.clone(), latest: c.version.label.clone(), target: Some(c.version), reference: None }),
                    None => {
                        if let Some(l) = latest {
                            let tc = crate::lean::toolchain_at(url, &l.commit, p.subdir.as_deref()).map(|t| crate::lean::tc_short(&t).to_string()).unwrap_or_else(|| "?".into());
                            say!("{}:{}：最新版 {} 用 {tc}，跟專案的 {} 不相容（換 toolchain 後再 rupm update）", p.eco, p.name, l.label, crate::lean::tc_short(&project));
                        }
                    }
                }
                continue;
            }
        }
        // 釘在 tag 上：看有沒有更新的穩定 tag；跟著分支：看分支有沒有新的 commit
        let target = if pinned {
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

/// 沒有 rupm.lock 時，讀 Cargo.toml / package.json / requirements.txt 比對官方 registry 最新版
fn outdated_manifests() -> Result<bool, String> {
    let mut checked = 0;
    let mut rows: Vec<String> = vec![];
    let ver_key = |v: &str| v.trim_start_matches(['^', '~', '=', '>', '<', ' ', 'v']).split(['-', '+']).next().unwrap_or("").split('.').map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    if let Some(text) = read("Cargo.toml") {
        for name in cargo_list(&text) {
            let cur = text.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim().trim_matches('"') == name).then(|| v.trim().trim_matches(['"', '{', '}', ' ']).trim_start_matches("version").trim_start_matches(['=', ' ', '"']).trim_end_matches('"').to_string())
            }).unwrap_or_default();
            if let Ok(Some(d)) = crate::net::get_json(&format!("https://crates.io/api/v1/crates/{}", crate::net::enc(&name))) {
                checked += 1;
                let latest = d["crate"]["max_stable_version"].as_str().unwrap_or("");
                if !latest.is_empty() && ver_key(latest) > ver_key(&cur) {
                    rows.push(format!("rust:{name}  {cur}  →  {latest}"));
                }
            }
        }
    }
    if let Some(text) = read("package.json") {
        for dep in package_json_list(&text) {
            let (name, cur) = dep.rsplit_once('@').unwrap_or((&dep, ""));
            if let Ok(Some(d)) = crate::net::get_json(&format!("https://registry.npmjs.org/{}/latest", crate::net::enc(name))) {
                checked += 1;
                let latest = d["version"].as_str().unwrap_or("");
                if !latest.is_empty() && ver_key(latest) > ver_key(cur) {
                    rows.push(format!("npm:{name}  {cur}  →  {latest}"));
                }
            }
        }
    }
    if let Some(text) = read("requirements.txt") {
        for line in requirements_list(&text) {
            let name: String = line.chars().take_while(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).collect();
            let cur = line.split("==").nth(1).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            if let Ok(Some(d)) = crate::net::get_json(&format!("https://pypi.org/pypi/{}/json", crate::net::enc(&name))) {
                checked += 1;
                let latest = d["info"]["version"].as_str().unwrap_or("");
                if !latest.is_empty() && (cur.is_empty() || ver_key(latest) > ver_key(cur)) {
                    rows.push(format!("pip:{name}  {}  →  {latest}", if cur.is_empty() { "(未釘版)" } else { cur }));
                }
            }
        }
    }
    if checked == 0 {
        return Ok(false);
    }
    if rows.is_empty() {
        say!("manifest 的 {checked} 個依賴都是最新的");
    } else {
        for r in &rows {
            say!("{r}");
        }
        say!("\n升級：rupm install <語言:套件>@<新版>，或各工具的 update 指令");
    }
    Ok(true)
}

pub fn outdated() -> Result<(), String> {
    let Some(lock) = Lock::load()? else {
        if outdated_manifests()? {
            return Ok(());
        }
        return Err("目前目錄沒有 rupm.lock，也沒有 Cargo.toml / package.json / requirements.txt 可檢查".into());
    };
    let list = find_outdated(&lock, &[]);
    if list.is_empty() {
        say!("rupm.lock 的 {} 個套件都是最新的", lock.packages.len());
    } else {
        let w = list.iter().map(|n| n.pkg.eco.len() + n.pkg.name.len() + 1).max().unwrap_or(0);
        let wc = list.iter().map(|n| n.current.chars().count()).max().unwrap_or(0);
        for n in &list {
            say!("{:<w$}  {:<wc$}  →  {}", format!("{}:{}", n.pkg.eco, n.pkg.name), n.current, n.latest);
        }
        say!("\n升級：rupm update（全部）或 rupm update <套件>");
    }
    if lock.packages.iter().any(|p| p.source == "reservoir") {
        say!("Reservoir 的 Lean 套件由 lake 決定版本：lake update");
    }
    Ok(())
}

pub fn update(names: &[String], opts: &crate::app::AppOpts) -> Result<(), String> {
    let sync = opts.sync;
    let mut lock = Lock::load()?.ok_or("目前目錄沒有 rupm.lock（用 rupm install <套件> 安裝後才會有）")?;
    for n in names {
        if !lock.packages.iter().any(|p| n.eq_ignore_ascii_case(&p.name) || n.eq_ignore_ascii_case(&format!("{}:{}", p.eco, p.name))) {
            return Err(format!("rupm.lock 裡沒有 {n}"));
        }
    }
    // docker image 沒有 git 版本可比：指定名稱（或全部更新）就 pull 新版重建
    let images: Vec<_> = lock
        .packages
        .iter()
        .filter(|p| p.eco == "docker" && p.source == "image")
        .filter(|p| names.is_empty() || names.iter().any(|n| n.eq_ignore_ascii_case(&p.name) || n.eq_ignore_ascii_case(&format!("docker:{}", p.name))))
        .cloned()
        .collect();
    for p in &images {
        crate::docker::upgrade_image(p, opts)?;
    }
    let list = find_outdated(&lock, names);
    if list.is_empty() && !images.is_empty() {
        return Ok(());
    }
    if list.is_empty() {
        say!("沒有要升級的套件");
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
            ("hf" | "dataset", Some(t), _) => {
                crate::hf::upgrade(&mut p, &t.commit, sync)?;
            }
            ("docker", Some(t), _) => {
                crate::docker::upgrade(&p, &t.commit, opts)?;
                p.rev = Some(t.label.clone());
                p.commit = Some(t.commit.clone());
            }
            ("app", Some(t), _) => {
                crate::app::upgrade(&p, &t.commit, opts)?;
                p.rev = Some(t.label.clone());
                p.commit = Some(t.commit.clone());
            }
            (eco, Some(t), _) if crate::langs::get(eco).is_some() => {
                let l = crate::langs::get(eco).unwrap();
                let repo = p.git.as_deref().and_then(|g| g.strip_prefix("https://github.com/")).unwrap_or("").trim_end_matches(".git").to_string();
                let pkg = serde_json::json!({"name": p.name, "repo": repo, "install": {"git": p.git, "subdir": p.subdir}});
                crate::langs::install(l, &p.name, Some(&pkg), None, sync, Some((&t.label, &t.commit)), true)?;
                p.rev = Some(t.label.clone());
                p.commit = Some(t.commit.clone());
            }
            _ => continue,
        }
        say!("已升級 {id}：{} → {}", n.current, n.latest);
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
        for eco in ["lean", "cpp", "app", "docker"] {
            let ps: Vec<&Locked> = l.packages.iter().filter(|p| p.eco == eco && p.bins.is_none()).collect();
            if ps.is_empty() {
                continue;
            }
            any = true;
            say!("\x1b[1m{eco}\x1b[0m（rupm.lock）");
            for p in ps {
                let ver = p.reference.clone().or(p.rev.clone()).unwrap_or_else(|| p.source.clone());
                let c = p.commit.as_deref().map(|c| format!(" {}", short(c))).unwrap_or_default();
                let src = p.git.clone().or(p.scope.as_ref().map(|s| format!("Reservoir {s}"))).unwrap_or_else(|| "ConanCenter".into());
                say!("├── {} {ver}{c}  \x1b[2m{src}{}\x1b[0m", p.name, p.subdir.as_ref().map(|s| format!(" /{s}")).unwrap_or_default());
            }
        }
        // --bin 裝的執行檔（機器上的，不是專案依賴）
        let bins: Vec<&Locked> = l.packages.iter().filter(|p| p.bins.is_some()).collect();
        if !bins.is_empty() {
            any = true;
            say!("\x1b[1mlean（執行檔）\x1b[0m（rupm.lock；rupm list 看細節）");
            for p in bins {
                let c = p.commit.as_deref().map(|c| format!(" {}", short(c))).unwrap_or_default();
                let exes = p.bins.clone().unwrap_or_default().join("、");
                say!("├── {} {}{c}  \x1b[2m{}：{exes}\x1b[0m", p.name, p.rev.clone().unwrap_or_default(), p.dir.as_deref().unwrap_or("?"));
            }
        }
    }
    // lake 的間接依賴
    if let Some(m) = read("lake-manifest.json").and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        let pkgs = m["packages"].as_array().cloned().unwrap_or_default();
        let inherited: Vec<&Value> = pkgs.iter().filter(|p| p["inherited"] == Value::Bool(true)).collect();
        if !inherited.is_empty() {
            any = true;
            say!("\x1b[1mlean 間接依賴\x1b[0m（lake-manifest.json）");
            for p in inherited {
                say!("│   ├── {} {}", p["name"].as_str().unwrap_or("?"), short(p["rev"].as_str().unwrap_or("")));
            }
        }
    }
    for (file, cmd) in [("Cargo.toml", "cargo tree"), ("package.json", "npm ls"), ("requirements.txt", "pip list")] {
        if Path::new(file).exists() {
            any = true;
            say!("{file}：用 {cmd} 看完整的依賴樹");
        }
    }
    if !any {
        say!("目前目錄沒有 rupm.lock，也沒有認得的 manifest");
    }
    Ok(())
}

// ---------------------------------------------------------------- doctor

const TOOLS: [(&str, &[&str], &str, &str); 12] = [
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
    ("docker", &["compose", "version"], "docker", "安裝 Docker Desktop 或 podman"),
    ("npx", &["--version"], "app", "跟 node 一起安裝（部署到 Cloudflare 用 npx wrangler）"),
];

pub fn version_of(prog: &str, args: &[&str]) -> Option<String> {
    // PATH 之外也找常見安裝位置（setup 裝的 elan/cargo 不一定在 PATH）
    let home = std::env::var("HOME").unwrap_or_default();
    let cands = [prog.to_string(), format!("{home}/.elan/bin/{prog}"), format!("{home}/.cargo/bin/{prog}"), format!("{home}/.local/bin/{prog}")];
    let out = cands.iter().find_map(|c| Command::new(c).args(args).output().ok().filter(|o| o.status.success()))?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    Some(text.lines().next().unwrap_or("").trim().to_string())
}

pub fn doctor() -> Result<(), String> {
    let used: Vec<&str> = crate::detect_ecos(Path::new("."));
    let has_app = Lock::load().ok().flatten().is_some_and(|l| l.packages.iter().any(|p| p.eco == "app"));
    let mut problems = 0;
    say!("rupm {}；註冊網站 {}", env!("CARGO_PKG_VERSION"), crate::net::registry());
    match crate::net::get_json(&format!("{}/api/ecosystems", crate::net::registry())) {
        Ok(_) => say!("  ✓ 連得到註冊網站"),
        Err(e) => {
            problems += 1;
            say!("  ✗ 連不到註冊網站：{e}");
        }
    }
    if !used.is_empty() {
        say!("目前的專案：{}", used.join("、"));
    }
    let mut missing_needed = 0;
    for (prog, args, eco, hint) in TOOLS {
        let needed = eco == "all" || used.contains(&eco) || (eco == "app" && has_app) || (eco == "docker" && crate::docker::has_project(Path::new(".")));
        match version_of(prog, args) {
            Some(v) => say!("  ✓ {prog:<8} {v}"),
            None if needed => {
                missing_needed += 1;
                say!("  ✗ {prog:<8} 找不到（這個專案需要）→ {hint}");
            }
            None => say!("  · {prog:<8} 沒有安裝（{eco} 用）→ {hint}"),
        }
    }
    if Path::new("rupm.lock").exists() {
        match Lock::load() {
            Ok(Some(l)) => {
                say!("  ✓ rupm.lock：{} 個套件", l.packages.len());
                // lock 與 rupm.toml 一致性
                if let Ok(text) = std::fs::read_to_string(crate::sync::FILE)
                    && let Ok(entries) = crate::sync::parse(&text)
                {
                    let missing: Vec<String> = entries
                        .iter()
                        .filter(|e| !l.packages.iter().any(|p| p.eco == e.eco && p.name.eq_ignore_ascii_case(&e.name)))
                        .map(|e| format!("{}:{}", e.eco, e.name))
                        .collect();
                    if missing.is_empty() {
                        say!("  ✓ rupm.toml 的 {} 個依賴都在 rupm.lock 裡", entries.len());
                    } else {
                        problems += 1;
                        say!("  ✗ rupm.toml 有、rupm.lock 沒有：{}（跑 rupm sync）", missing.join("、"));
                    }
                }
                // docker 項目：daemon 與容器狀態
                let dockers: Vec<_> = l.packages.iter().filter(|p| p.eco == "docker").collect();
                if !dockers.is_empty() {
                    match crate::docker::daemon_ok() {
                        Some(true) => say!("  ✓ docker daemon 在跑"),
                        Some(false) => {
                            problems += 1;
                            say!("  ✗ {}", crate::docker::daemon_hint("docker"));
                        }
                        None => {
                            problems += 1;
                            say!("  ✗ 找不到 docker / podman");
                        }
                    }
                    for p in dockers {
                        let dir = p.dir.clone().unwrap_or_else(|| p.name.clone());
                        say!("    docker:{} {}", p.name, crate::docker::status(&p.name, Path::new(&dir)));
                    }
                }
            }
            Ok(None) => {}
            Err(e) => {
                problems += 1;
                say!("  ✗ {e}");
            }
        }
    }
    if missing_needed > 0 {
        say!("\x1b[2m缺少的工具可以用 rupm setup <語言> 安裝（例如 rupm setup lean cpp）\x1b[0m");
        Err(format!("缺少 {missing_needed} 個這個專案需要的工具"))
    } else if problems > 0 {
        Err(format!("doctor 發現 {problems} 個問題（見上面的 ✗）"))
    } else {
        Ok(())
    }
}

// ---------------------------------------------------------------- new

/// rupm new lean <名稱>：建立 Lean 專案（預設用本機的 Lean 版本，見 leantc::for_new_project）（lakefile.toml、lean-toolchain、一個 lean_lib）
pub fn new_project(eco: &str, name: &str, toolchain: Option<String>) -> Result<(), String> {
    if eco != "lean" {
        return Err(format!("rupm new 目前只支援 lean（收到 {eco}）"));
    }
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err("專案名稱只能用英數字、_、-".into());
    }
    let dir = Path::new(name);
    if dir.exists() {
        return Err(format!("{name} 已經存在"));
    }
    let tc = crate::leantc::for_new_project(toolchain)?;
    let lib: String = name.split(['-', '_']).filter(|s| !s.is_empty()).map(|s| s[..1].to_uppercase() + &s[1..]).collect();
    let files = [
        ("lean-toolchain", format!("{tc}\n")),
        ("lakefile.toml", format!("name = \"{name}\"\nversion = \"0.1.0\"\ndefaultTargets = [\"{lib}\"]\n\n[[lean_lib]]\nname = \"{lib}\"\n")),
        (&*format!("{lib}.lean"), format!("/-! {name}：用 rupm new 建立的 Lean 專案。 -/\n\ndef hello : String := \"world\"\n")),
        (".gitignore", "/.lake\n".to_string()),
    ];
    std::fs::create_dir_all(dir).map_err(|e| format!("建立 {name} 失敗：{e}"))?;
    for (f, text) in &files {
        std::fs::write(dir.join(f), text).map_err(|e| format!("寫入 {f} 失敗：{e}"))?;
    }
    say!("已建立 {name}（{}）\n  cd {name}\n  rupm install lean:batteries    # 會挑跟 {} 相容的版本\n  lake build", crate::lean::tc_short(&tc), crate::lean::tc_short(&tc));
    Ok(())
}
