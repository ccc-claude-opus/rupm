//! rupm install lean:<套件> --lib：把 Lean 套件建置後註冊到全域註冊表
//! （~/.rupm/lean-registry.toml），任何工具可用 `rupm lean-path <模組...>`
//! 查 LEAN_PATH，在任何目錄 import。設計見 doc/lean-global-lib.md。
use crate::git;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Default)]
pub struct Module {
    pub name: String,
    pub package: String,
    pub repo: String,
    pub commit: String,
    pub path: String,
    pub toolchain: String,
    pub lib_dir: String,
}

fn registry_path() -> Result<PathBuf, String> {
    crate::publish::rupm_home()
        .map(|h| h.join("lean-registry.toml"))
        .ok_or_else(|| "找不到 rupm 的資料夾（HOME 沒有設定）".to_string())
}

pub fn load() -> Vec<Module> {
    let Ok(p) = registry_path() else { return vec![] };
    let Ok(text) = std::fs::read_to_string(p) else { return vec![] };
    let mut out: Vec<Module> = vec![];
    let mut cur: Option<Module> = None;
    for line in text.lines() {
        let l = line.trim();
        if l == "[[module]]" {
            if let Some(m) = cur.take() {
                if !m.name.is_empty() { out.push(m); }
            }
            cur = Some(Module::default());
        } else if let Some(m) = cur.as_mut() {
            if let Some((k, v)) = l.split_once('=') {
                let v = v.trim().trim_matches('"').to_string();
                match k.trim() {
                    "name" => m.name = v,
                    "package" => m.package = v,
                    "repo" => m.repo = v,
                    "commit" => m.commit = v,
                    "path" => m.path = v,
                    "toolchain" => m.toolchain = v,
                    "lib_dir" => m.lib_dir = v,
                    _ => {}
                }
            }
        }
    }
    if let Some(m) = cur.take() {
        if !m.name.is_empty() { out.push(m); }
    }
    out
}

fn save(mods: &[Module]) -> Result<(), String> {
    let p = registry_path()?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建立 {} 失敗：{e}", dir.display()))?;
    }
    let mut s = String::from("# rupm Lean 全域函式庫註冊表（rupm install lean:<套件> --lib）\n");
    for m in mods {
        s += &format!(
            "\n[[module]]\nname = \"{}\"\npackage = \"{}\"\nrepo = \"{}\"\ncommit = \"{}\"\npath = \"{}\"\ntoolchain = \"{}\"\nlib_dir = \"{}\"\n",
            m.name, m.package, m.repo, m.commit, m.path, m.toolchain, m.lib_dir
        );
    }
    std::fs::write(&p, s).map_err(|e| format!("寫入 {} 失敗：{e}", p.display()))
}

fn short(sha: &str) -> &str {
    &sha[..12.min(sha.len())]
}

fn src_dir(name: &str, commit: &str) -> Result<PathBuf, String> {
    let home = crate::publish::rupm_home().ok_or("找不到 rupm 的資料夾（HOME 沒有設定）")?;
    Ok(home.join("lean-src").join(format!("{}-{}", name.replace('/', "-"), short(commit))))
}

/// lakefile 裡 lean_lib 的名稱
fn lib_targets(dir: &Path) -> Result<Vec<String>, String> {
    if let Ok(t) = std::fs::read_to_string(dir.join("lakefile.toml")) {
        let mut out = vec![];
        let lines: Vec<&str> = t.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            if lines[i].trim() == "[[lean_lib]]" {
                let mut j = i + 1;
                while j < lines.len() && !lines[j].trim_start().starts_with('[') {
                    let l = lines[j].trim();
                    if let Some(v) = l.strip_prefix("name").and_then(|v| v.trim_start().strip_prefix('=')) {
                        let name = v.trim().trim_matches('"').to_string();
                        if !name.is_empty() && !out.contains(&name) { out.push(name); }
                        break;
                    }
                    j += 1;
                }
                i = j;
            } else {
                i += 1;
            }
        }
        return Ok(out);
    }
    if let Ok(t) = std::fs::read_to_string(dir.join("lakefile.lean")) {
        let mut out = vec![];
        for l in t.lines() {
            let Some(rest) = l.trim().strip_prefix("lean_lib") else { continue };
            if !rest.starts_with(char::is_whitespace) { continue; }
            let rest = rest.trim_start();
            let rest = rest.strip_prefix('«').unwrap_or(rest);
            let name: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != '»').collect();
            if name.is_empty() || matches!(name.as_str(), "where" | "root") || out.contains(&name) { continue; }
            out.push(name);
        }
        return Ok(out);
    }
    Err("這個套件沒有 lakefile.toml / lakefile.lean，不是 Lean 套件".into())
}

fn lake_build(dir: &Path, target: &str) -> Result<(), String> {
    say!("\x1b[2m→ lake build {target}（在 {}）\x1b[0m", dir.display());
    let st = Command::new("lake").args(["build", target]).current_dir(dir).status()
        .map_err(|e| format!("執行 lake 失敗：{e}"))?;
    if st.success() { Ok(()) } else { Err(format!("lake 結束碼 {}", st.code().unwrap_or(-1))) }
}

/// 安裝並註冊：only 只註冊指定的 lean_lib（空 = 全部）；force 覆蓋同名模組
pub fn install(p: &Value, want: Option<&str>, only: &[String], force: bool) -> Result<(), String> {
    let i = &p["install"];
    let name = i["lake"].as_str().or(p["name"].as_str()).ok_or("索引資料缺少套件名稱")?.to_string();
    let git_url = i["git"].as_str().ok_or("索引資料缺少 git 位址（--lib 要 clone 原始碼建置）")?;
    let subdir = i["subDir"].as_str().filter(|s| !s.is_empty()).map(String::from);
    let repo = p["repo"].as_str().unwrap_or("").to_string();
    let want = want.or_else(|| i["rev"].as_str().filter(|s| !s.is_empty()));
    let remote = git::ls_remote(git_url)?;
    let r = remote.resolve(want, want.is_none())
        .ok_or_else(|| format!("{git_url} 沒有版本 {}（可用 tag：{}）", want.unwrap_or(""), crate::project::recent_tags(&remote)))?;
    let src = src_dir(&name, &r.commit)?;
    if src.exists() {
        say!("原始碼已經有了：{}", src.display());
    } else {
        crate::app::fetch_dir(git_url, &r.commit, "", &src)?;
    }
    let build = match &subdir { Some(s) => src.join(s), None => src.clone() };
    let all = lib_targets(&build)?;
    if all.is_empty() {
        return Err(format!("{name} 的 lakefile 沒有 lean_lib，沒有可以註冊的模組"));
    }
    for w in only {
        if !all.iter().any(|e| e == w) {
            return Err(format!("{name} 沒有 lean_lib {w}（可用：{}）", all.join("、")));
        }
    }
    let libs: Vec<String> = if only.is_empty() { all.clone() } else { all.iter().filter(|e| only.contains(e)).cloned().collect() };
    // 同名模組衝突檢查（同套件更新不算衝突）
    let existing = load();
    for lib in &libs {
        if let Some(m) = existing.iter().find(|m| &m.name == lib && m.package != name) {
            if !force {
                return Err(format!("模組 {lib} 已由 {} 註冊（{}）；要覆蓋請加 --force", m.package, m.path));
            }
            esay!("注意：模組 {lib} 原由 {} 註冊，--force 覆蓋", m.package);
        }
    }
    // toolchain：本機沒有釘的版本時移開快取副本的 lean-toolchain，用預設版編譯（同 --bin）
    let tc_file = build.join("lean-toolchain");
    let pinned = std::fs::read_to_string(&tc_file).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let elan = crate::leantc::elan_home();
    let default_tc = elan.as_deref().and_then(crate::leantc::local_default);
    let use_default = match &elan {
        Some(e) => crate::leantc::use_default_for_build(pinned.as_deref(), default_tc.as_deref(), |t| crate::leantc::installed(e, t)),
        None => false,
    };
    let mut moved: Option<PathBuf> = None;
    if use_default {
        let bak = tc_file.with_extension("rupm-bak");
        if std::fs::rename(&tc_file, &bak).is_ok() {
            moved = Some(bak);
            say!("\x1b[2mtoolchain：本機沒有 {}，用預設的 {} 編譯\x1b[0m",
                crate::lean::tc_short(pinned.as_deref().unwrap_or("")),
                crate::lean::tc_short(default_tc.as_deref().unwrap_or("")));
        }
    } else if let Some(tc) = &pinned {
        say!("toolchain：{}", crate::lean::tc_short(tc));
    }
    let toolchain = if use_default { default_tc.clone().unwrap_or_default() } else { pinned.clone().unwrap_or_default() };
    for lib in &libs {
        if let Err(e) = lake_build(&build, lib) {
            if let (Some(bak), Some(tc)) = (&moved, &pinned) {
                let _ = std::fs::rename(bak, &tc_file);
                return Err(format!("用本機預設 toolchain 編譯失敗：{e}\n這個套件釘了 {}；先執行 `elan toolchain install {}` 再重跑", crate::lean::tc_short(tc), tc));
            }
            return Err(e);
        }
    }
    let mut mods: Vec<Module> = existing.into_iter()
        .filter(|m| !(libs.contains(&m.name) && (m.package == name || force)))
        .collect();
    for lib in &libs {
        mods.push(Module {
            name: lib.clone(),
            package: name.clone(),
            repo: repo.clone(),
            commit: r.commit.clone(),
            path: build.to_string_lossy().to_string(),
            toolchain: toolchain.clone(),
            lib_dir: ".lake/build/lib/lean".into(),
        });
    }
    save(&mods)?;
    say!("已註冊全域模組（{}）：{}", name, libs.join("、"));
    if let Some(def) = &default_tc
        && !toolchain.is_empty()
        && def != &toolchain
    {
        say!("注意：模組用 {} 編譯，import 時 lean 也要用同版本（目前預設 {}，不同版本會 incompatible header）", crate::lean::tc_short(&toolchain), crate::lean::tc_short(def));
    }
    say!("\x1b[2m任何目錄可用：rupm lean-path {} 查 LEAN_PATH\x1b[0m", libs.first().cloned().unwrap_or_default());
    Ok(())
}

pub fn remove(name: &str) -> Result<(), String> {
    let mods = load();
    let mine: Vec<&Module> = mods.iter().filter(|m| m.package == name || m.name == name).collect();
    if mine.is_empty() {
        return Err(format!("全域註冊表裡沒有 {name}（rupm list --lib 查看）"));
    }
    let paths: Vec<String> = mine.iter().map(|m| m.path.clone()).collect();
    let names: Vec<String> = mine.iter().map(|m| m.name.clone()).collect();
    let rest: Vec<Module> = mods.into_iter().filter(|m| !(m.package == name || m.name == name)).collect();
    save(&rest)?;
    for path in paths {
        if !rest.iter().any(|m| m.path == path) {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
    say!("已解除註冊：{}", names.join("、"));
    Ok(())
}

pub fn list() -> Result<(), String> {
    let mods = load();
    if mods.is_empty() {
        say!("全域註冊表是空的（rupm install lean:<套件> --lib 註冊）");
        return Ok(());
    }
    for m in &mods {
        say!("{}  ← {} ({})  toolchain {}  {}", m.name, m.package, short(&m.commit), crate::lean::tc_short(&m.toolchain), m.path);
    }
    Ok(())
}

/// 輸出模組的 LEAN_PATH（冒號分隔，去重）；查不到的模組 stderr 警告
pub fn lean_path(modules: &[String], all: bool) -> Result<(), String> {
    if modules.is_empty() && !all {
        return Err("用法：rupm lean-path <模組...> 或 rupm lean-path --all（已註冊模組：rupm list --lib）".into());
    }
    let mods = load();
    let mut dirs: Vec<String> = vec![];
    let mut missing: Vec<String> = vec![];
    let want: Vec<String> = if all { mods.iter().map(|m| m.name.clone()).collect() } else { modules.to_vec() };
    for w in &want {
        // 模組名可寫 RStat 或 RStat.Foo（取第一段查註冊）
        let head = w.split('.').next().unwrap_or(w);
        match mods.iter().find(|m| m.name == head) {
            Some(m) => {
                let d = Path::new(&m.path).join(&m.lib_dir).to_string_lossy().to_string();
                if !dirs.contains(&d) { dirs.push(d); }
            }
            None => missing.push(w.clone()),
        }
    }
    if !dirs.is_empty() {
        println!("{}", dirs.join(":"));
    }
    if !missing.is_empty() {
        esay!("未註冊的模組：{}（rupm install lean:<套件> --lib 註冊）", missing.join("、"));
    }
    Ok(())
}

/// 註冊本機既有 Lake 專案（不經 GitHub）：rupm lean-register <路徑> [模組...]
/// 適合本機版本比 GitHub 新、或未發佈的套件。在原地 lake build，註冊表指向原路徑。
pub fn register_local(dir: &str, only: &[String], force: bool, no_build: bool) -> Result<(), String> {
    let build = PathBuf::from(dir).canonicalize().map_err(|e| format!("路徑 {dir} 不存在：{e}"))?;
    let name = build.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "local".into());
    let all = lib_targets(&build)?;
    if all.is_empty() {
        return Err(format!("{} 的 lakefile 沒有 lean_lib", build.display()));
    }
    for w in only {
        if !all.iter().any(|e| e == w) {
            return Err(format!("{name} 沒有 lean_lib {w}（可用：{}）", all.join("、")));
        }
    }
    let libs: Vec<String> = if only.is_empty() { all.clone() } else { all.iter().filter(|e| only.contains(e)).cloned().collect() };
    let existing = load();
    for lib in &libs {
        if let Some(m) = existing.iter().find(|m| &m.name == lib && m.package != name) {
            if !force {
                return Err(format!("模組 {lib} 已由 {} 註冊（{}）；要覆蓋請加 --force", m.package, m.path));
            }
            esay!("注意：模組 {lib} 原由 {} 註冊，--force 覆蓋", m.package);
        }
    }
    if no_build {
        say!("\x1b[2m--no-build：跳過 lake build，用現有 .lake 建置結果註冊\x1b[0m");
    } else {
        for lib in &libs {
            lake_build(&build, lib)?;
        }
    }
    let commit = Command::new("git").args(["rev-parse", "HEAD"]).current_dir(&build).output()
        .ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let toolchain = std::fs::read_to_string(build.join("lean-toolchain"))
        .map(|s| s.trim().to_string()).unwrap_or_default();
    let mut mods: Vec<Module> = existing.into_iter()
        .filter(|m| !(libs.contains(&m.name) && (m.package == name || force)))
        .collect();
    for lib in &libs {
        mods.push(Module {
            name: lib.clone(),
            package: name.clone(),
            repo: format!("local:{}", build.display()),
            commit: commit.clone(),
            path: build.to_string_lossy().to_string(),
            toolchain: toolchain.clone(),
            lib_dir: ".lake/build/lib/lean".into(),
        });
    }
    save(&mods)?;
    say!("已註冊全域模組（{}，本機）：{}", name, libs.join("、"));
    Ok(())
}
