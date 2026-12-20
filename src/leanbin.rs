//! rupm install lean:<套件> --bin：把 Lean 套件的執行檔（lakefile 的 lean_exe）編譯成原生執行檔，
//! 裝到本機的 bin 目錄。等於 Lean 版的「cargo install」。
//!
//! 流程：clone 原始碼（$RUPM_HOME/lean-src/<名稱>-<commit>）→ lake build <lean_exe> →
//! 把 .lake/build/bin/* 複製到 ~/.local/bin（--to 指定別的資料夾）→ 記到 rupm.lock。
//! 套件釘的 toolchain 本機沒有時，把快取副本裡的 lean-toolchain 移開，用本機預設版本編譯；
//! 本機有就不動，照釘的版本編（elan 會自動安裝缺的 toolchain 只發生在兩者皆無的情況）。
use crate::git;
use crate::lock::{self, Lock, Locked};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn short(sha: &str) -> &str {
    &sha[..12.min(sha.len())]
}

/// clone 下來的原始碼放哪：$RUPM_HOME/lean-src/<名稱>-<commit>
fn src_dir(name: &str, commit: &str) -> Result<PathBuf, String> {
    let home = crate::publish::rupm_home().ok_or("找不到 rupm 的資料夾（HOME 沒有設定）")?;
    Ok(home.join("lean-src").join(format!("{}-{}", name.replace('/', "-"), short(commit))))
}

/// 執行檔裝到哪：macOS / Linux 是 ~/.local/bin，Windows 是 $RUPM_HOME\bin
fn default_bin_dir() -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        crate::publish::rupm_home().map(|h| h.join("bin")).ok_or_else(|| "找不到 rupm 的資料夾（HOME 沒有設定）".to_string())
    }
    #[cfg(not(windows))]
    {
        std::env::var("HOME").map(|h| PathBuf::from(h).join(".local").join("bin")).map_err(|_| "找不到家目錄（HOME 沒有設定；用 --to 指定安裝位置）".to_string())
    }
}

fn in_path(dir: &Path) -> bool {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d == dir)).unwrap_or(false)
}

/// lake build（在沒有 lean-toolchain 的目錄跑，用本機預設的 toolchain）
fn build_exes(dir: &Path, exes: &[String]) -> Result<(), String> {
    for exe in exes {
        let mut c = Command::new("lake");
        c.args(["build", exe]).current_dir(dir);
        say!("\x1b[2m→ lake build {exe}{}\x1b[0m", format!("（在 {}）", dir.display()));
        let st = c.status().map_err(|e| format!("執行 {prog} 失敗：{e}", prog = "lake"))?;
        if !st.success() {
            return Err(format!("{prog} 結束碼 {}", st.code().unwrap_or(-1), prog = "lake"));
        }
    }
    Ok(())
}

/// 資料夾裡 lakefile 定義的 lean_exe 名稱
fn exe_targets(dir: &Path) -> Result<Vec<String>, String> {
    if let Ok(t) = std::fs::read_to_string(dir.join("lakefile.toml")) {
        return Ok(crate::manifest::lakefile_toml_exes(&t));
    }
    if let Ok(t) = std::fs::read_to_string(dir.join("lakefile.lean")) {
        return Ok(crate::manifest::lakefile_lean_exes(&t));
    }
    Err("這個套件沒有 lakefile.toml / lakefile.lean，不是 Lean 套件".into())
}

/// 建置好的結果：執行檔在 bin_src（快取副本的 .lake/build/bin）
pub struct Built {
    pub name: String,
    pub git_url: String,
    pub subdir: Option<String>,
    pub label: String,
    pub commit: String,
    pub bin_src: PathBuf,
    pub exes: Vec<String>,
}

/// 執行檔的檔名：Windows 是 <名稱>.exe
pub fn exe_file(bin_src: &Path, exe: &str) -> PathBuf {
    let f = bin_src.join(exe);
    if f.is_file() { f } else { bin_src.join(format!("{exe}.exe")) }
}

/// clone 到快取並建置 lean_exe（已經建置過就直接用）；rupm install --bin 與 rupm x 共用
/// choose(套件名稱, 全部的 lean_exe) → 要建置的（只建要用的，大型套件省很多時間）
pub fn build(p: &Value, want: Option<&str>, choose: &dyn Fn(&str, &[String]) -> Result<Vec<String>, String>) -> Result<Built, String> {
    let i = &p["install"];
    let name = i["lake"].as_str().or(p["name"].as_str()).ok_or("索引資料缺少套件名稱")?.to_string();
    let git_url = i["git"].as_str().ok_or("索引資料缺少 git 位址（--bin 要 clone 原始碼建置）")?;
    let subdir = i["subDir"].as_str().filter(|s| !s.is_empty()).map(String::from);
    // 沒指定版本時照索引的 rev（例如 main），跟 rupm install lean:<套件> 一致；索引也沒寫才用最新的 tag
    let want = want.or_else(|| i["rev"].as_str().filter(|s| !s.is_empty()));
    let remote = git::ls_remote(git_url)?;
    let r = remote
        .resolve(want, want.is_none())
        .ok_or_else(|| format!("{git_url} 沒有版本 {}（可用 tag：{}）", want.unwrap_or(""), crate::project::recent_tags(&remote)))?;
    let src = src_dir(&name, &r.commit)?;
    if src.exists() {
        say!("原始碼已經有了：{}", src.display());
    } else {
        crate::app::fetch_dir(git_url, &r.commit, "", &src)?;
    }
    let build = match &subdir {
        Some(s) => src.join(s),
        None => src.clone(),
    };
    let all = exe_targets(&build)?;
    if all.is_empty() {
        return Err(format!("{name} 的 lakefile 沒有 lean_exe，沒有可以安裝的執行檔（它是函式庫）"));
    }
    let exes = choose(&name, &all)?;
    let bin_src = build.join(".lake/build/bin");
    let done = |e: &String| exe_file(&bin_src, e).is_file();
    if exes.iter().all(done) {
        say!("\x1b[2m已經建置過：{}\x1b[0m", src.display());
        return Ok(Built { name, git_url: git_url.to_string(), subdir, label: r.label, commit: r.commit, bin_src, exes });
    }
    // 套件釘的 toolchain 本機沒有、預設的有：把快取副本裡的 lean-toolchain 移開，
    // 用本機預設的版本編譯（不下載幾 GB 的指定版本，之後執行檔在這個目錄跑 lake 也沿用本機版本）。
    // 編不過就還原檔案並說明怎麼照指定版本手動建置。本機有釘的版本時不動檔案，照釘的編。
    let pinned = crate::lean::toolchain_at(git_url, &r.commit, subdir.as_deref());
    let elan = crate::leantc::elan_home();
    let tc_file = build.join("lean-toolchain");
    let local_pinned = std::fs::read_to_string(&tc_file).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let pinned = pinned.or(local_pinned);
    let default_tc = elan.as_deref().and_then(crate::leantc::local_default);
    let use_default = match &elan {
        Some(e) => crate::leantc::use_default_for_build(pinned.as_deref(), default_tc.as_deref(), |t| crate::leantc::installed(e, t)),
        None => false,
    };
    let mut moved: Option<PathBuf> = None;
    if use_default {
        let bak = tc_file.with_extension("rupm-bak");
        match std::fs::rename(&tc_file, &bak) {
            Ok(()) => {
                moved = Some(bak);
                say!("\x1b[2mtoolchain：本機沒有 {}，用預設的 {} 編譯（快取副本內不釘版本，不下載指定的版本）\x1b[0m", crate::lean::tc_short(pinned.as_deref().unwrap_or("")), crate::lean::tc_short(default_tc.as_deref().unwrap_or("")));
            }
            Err(_) => say!("toolchain：{}（elan 會自動安裝）", crate::lean::tc_short(pinned.as_deref().unwrap_or(""))),
        }
    } else if let Some(tc) = &pinned {
        say!("toolchain：{}", crate::lean::tc_short(tc));
    }
    if let Err(e) = build_exes(&build, &exes) {
        if let (Some(bak), Some(tc)) = (&moved, &pinned) {
            let _ = std::fs::rename(bak, &tc_file);
            return Err(format!(
                "用本機預設 toolchain 編譯失敗：{e}\n這個套件釘了 {}；要照指定版本建置，先執行 `elan toolchain install {}`，再重跑一次 rupm install",
                crate::lean::tc_short(tc),
                tc
            ));
        }
        return Err(e);
    }
    Ok(Built { name, git_url: git_url.to_string(), subdir, label: r.label, commit: r.commit, bin_src, exes })
}

/// 安裝：p 是索引或 GitHub 的記錄（install.git）；want 是指定的版本；to 是執行檔要放的資料夾；
/// only 只裝指定的 lean_exe（空的話就是全部）
pub fn install(p: &Value, want: Option<&str>, to: Option<&str>, only: &[String]) -> Result<(), String> {
    let choose = |name: &str, all: &[String]| -> Result<Vec<String>, String> {
        for w in only {
            if !all.iter().any(|e| e == w) {
                return Err(format!("{name} 沒有 lean_exe {w}（可用：{}）", all.join("、")));
            }
        }
        Ok(if only.is_empty() { all.to_vec() } else { all.iter().filter(|e| only.contains(e)).cloned().collect() })
    };
    let Built { name, git_url, subdir, label, commit, bin_src, exes } = build(p, want, &choose)?;
    let bindir = match to {
        Some(d) => PathBuf::from(d),
        None => default_bin_dir()?,
    };
    std::fs::create_dir_all(&bindir).map_err(|e| format!("建立 {} 失敗：{e}", bindir.display()))?;
    let mut installed = vec![];
    for exe in &exes {
        let from = exe_file(&bin_src, exe);
        let file = from.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| exe.clone());
        if !from.is_file() {
            return Err(format!("{} 裡沒有執行檔", bin_src.display()));
        }
        std::fs::copy(&from, bindir.join(&file)).map_err(|e| format!("複製 {} 失敗：{e}", bindir.display()))?;
        installed.push(file);
    }
    if installed.is_empty() {
        return Err(format!("{} 裡沒有執行檔", bin_src.display()));
    }
    if !in_path(&bindir) {
        esay!("注意：{} 不在 PATH 裡，加進 PATH 才能直接執行", bindir.display());
    }
    let dir_s = bindir.to_string_lossy().to_string();
    // 同一個套件、同一個版本裝到同一個資料夾：合併之前裝過的（--bin gpt 不會蓋掉 clidemo）
    let mut bins = installed.clone();
    if let Some(prev) = Lock::load()?.and_then(|l| l.get("lean", &name).cloned()) {
        if prev.rev.as_deref() == Some(label.as_str()) && prev.dir.as_deref() == Some(dir_s.as_str()) {
            for b in prev.bins.unwrap_or_default() {
                if !bins.contains(&b) {
                    bins.push(b);
                }
            }
        }
    }
    lock::record(Locked {
        eco: "lean".into(),
        name: name.clone(),
        source: "git".into(),
        git: Some(git_url),
        rev: Some(label),
        commit: Some(commit),
        subdir,
        bins: Some(bins),
        dir: Some(dir_s),
        ..Default::default()
    })?;
    say!("已安裝到 {}：{}", bindir.display(), installed.join("、"));
    Ok(())
}

/// 照 rupm.lock 的記錄重新安裝（rupm install 不帶參數時用）：檔案都還在就回傳 false
pub fn restore(p: &Locked, sync: bool) -> Result<bool, String> {
    let dir = PathBuf::from(p.dir.clone().unwrap_or_default());
    let missing: Vec<&String> = p.bins.iter().flatten().filter(|b| !dir.join(b.as_str()).is_file()).collect();
    if missing.is_empty() {
        return Ok(false);
    }
    if !sync {
        esay!("注意：lean:{} 的執行檔不在 {}（執行 rupm install 會重新建置）", p.name, dir.display());
        return Ok(false);
    }
    let rec = serde_json::json!({"name": p.name, "install": {"git": p.git, "subDir": p.subdir}});
    let dir_s = dir.to_string_lossy().to_string();
    for b in missing {
        install(&rec, p.rev.as_deref(), Some(&dir_s), &[b.trim_end_matches(".exe").to_string()])?;
    }
    Ok(true)
}

/// 移除用 --bin 裝的執行檔（刪檔案、原始碼與 rupm.lock 的記錄）
pub fn remove(name: &str) -> Result<(), String> {
    // --bin 是全域安裝：目前目錄沒有 lock 時，直接刪 ~/.local/bin 裡的執行檔
    let Some(mut l) = Lock::load()? else {
        let exe = name.trim_end_matches('/').rsplit('/').next().unwrap_or(name);
        let f = std::env::var("HOME").map(|h| PathBuf::from(h).join(".local/bin").join(exe)).unwrap_or_default();
        if f.exists() {
            std::fs::remove_file(&f).map_err(|e| format!("刪除 {} 失敗：{e}", f.display()))?;
            say!("已移除 {}（目前目錄沒有 rupm.lock，只刪執行檔）", f.display());
            return Ok(());
        }
        return Err(format!("找不到用 --bin 安裝的 {name}（{} 不存在，目前目錄也沒有 rupm.lock）", f.display()));
    };
    let found = l.get("lean", name).filter(|p| p.bins.is_some()).cloned();
    let p = match found {
        Some(p) => p,
        None if name.contains('/') => {
            // lean:owner/repo：問索引真正的 lake 套件名稱
            let lake = crate::net::info("lean", name).ok().flatten().and_then(|v| v["install"]["lake"].as_str().map(String::from)).unwrap_or_default();
            l.get("lean", &lake).filter(|p| p.bins.is_some()).cloned().ok_or_else(|| format!("rupm.lock 裡沒有用 --bin 安裝的 {name}"))?
        }
        None => return Err(format!("rupm.lock 裡沒有用 --bin 安裝的 {name}")),
    };
    let dir = PathBuf::from(p.dir.clone().unwrap_or_default());
    for b in p.bins.iter().flatten() {
        let f = dir.join(b);
        if f.exists() {
            std::fs::remove_file(&f).map_err(|e| format!("刪除 {} 失敗：{e}", f.display()))?;
        }
    }
    if let Some(c) = &p.commit {
        if let Ok(src) = src_dir(&p.name, c) {
            let _ = std::fs::remove_dir_all(src);
        }
    }
    l.remove("lean", &p.name);
    l.save()?;
    say!("已移除 {}", p.bins.unwrap_or_default().join("、"));
    Ok(())
}
