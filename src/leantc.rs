//! 本機的 Lean toolchain：盡量用本機已經裝好的版本，不為了一個專案再下載幾 GB。
//!
//! - 查詢一律看 ~/.elan 的資料夾與 settings.toml，不在專案裡執行 elan / lean / lake：
//!   專案釘的 toolchain 本機沒有時，在專案裡跑 `elan show` 就會開始下載。
//! - `rupm lean use-local`：專案改用本機的預設版本（elan override，只在這台電腦生效；--write 改寫 lean-toolchain）。
//! - 執行 lake 前，專案釘的版本本機沒有時先提醒（終端機上會問要不要繼續）。
//! - `rupm new lean` 預設用本機的預設版本。
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

pub fn elan_home() -> Option<PathBuf> {
    std::env::var_os("ELAN_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".elan")))
        .filter(|p| p.is_dir())
}

/// toolchain 名稱 → ~/.elan/toolchains 裡的資料夾（elan 把 / 換成 --、: 換成 ---）
pub fn tc_dir(elan: &Path, tc: &str) -> PathBuf {
    elan.join("toolchains").join(tc.trim().replace('/', "--").replace(':', "---"))
}

pub fn installed(elan: &Path, tc: &str) -> bool {
    tc_dir(elan, tc).is_dir()
}

/// 釘的是具體的版本（v4.37.0、v4.38.0-rc1），不是 stable、nightly 這種會變的名稱
pub fn concrete(tc: &str) -> bool {
    crate::lean::tc_version(tc).is_some()
}

fn settings(elan: &Path) -> Option<toml::Value> {
    toml::from_str(&std::fs::read_to_string(elan.join("settings.toml")).ok()?).ok()
}

/// 本機裝好的正式版（leanprover/lean4:vX.Y.Z），新的在前
pub fn installed_stable(elan: &Path) -> Vec<String> {
    let mut v: Vec<(Vec<u64>, String)> = std::fs::read_dir(elan.join("toolchains"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let tc = e.file_name().to_string_lossy().replace("---", ":").replace("--", "/");
            match crate::lean::tc_version(&tc) {
                Some((ver, true)) if tc.starts_with("leanprover/lean4:") => Some((ver, tc)),
                _ => None,
            }
        })
        .collect();
    v.sort();
    v.into_iter().rev().map(|(_, t)| t).collect()
}

/// 本機的預設版本：settings.toml 的 default_toolchain 是具體版本而且裝了就用它；
/// 是 stable 這種頻道名稱時，用本機裝好的最新正式版（跟 elan 解析的結果相同，但不連網、不下載）
pub fn local_default(elan: &Path) -> Option<String> {
    let d = settings(elan).and_then(|s| s.get("default_toolchain").and_then(|v| v.as_str()).map(String::from));
    if let Some(d) = d.filter(|d| concrete(d) && installed(elan, d)) {
        return Some(d);
    }
    installed_stable(elan).into_iter().next()
}

/// 資料夾（或它的上層）設了 elan override 的話，回傳那個 toolchain（最接近的那層）
pub fn override_for(elan: &Path, dir: &Path) -> Option<String> {
    let s = settings(elan)?;
    let o = s.get("overrides")?.as_table()?;
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    o.iter()
        .filter_map(|(k, v)| {
            let p = Path::new(k);
            let p = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
            (dir.starts_with(&p)).then(|| (p.components().count(), v.as_str().map(String::from)))
        })
        .max_by_key(|(n, _)| *n)
        .and_then(|(_, v)| v)
}

/// --bin：要不要把快取副本的 lean-toolchain 移開、改用本機預設版本編譯。
/// 釘的版本本機沒有、預設版本有（而且兩者不同）才改；其他情況照釘的編（兩者都沒有時 elan 會下載）。
pub fn use_default_for_build(pinned: Option<&str>, default: Option<&str>, has: impl Fn(&str) -> bool) -> bool {
    match (pinned, default) {
        (Some(p), Some(d)) => crate::lean::tc_short(p) != crate::lean::tc_short(d) && !has(p) && has(d),
        _ => false,
    }
}

/// 新專案的 toolchain：--toolchain 指定的；`latest` 是網路上最新的正式版；沒指定就用本機的預設版本（本機沒有才用最新的）
pub fn for_new_project(toolchain: Option<String>) -> Result<String, String> {
    let latest = || crate::lean::latest_toolchain().ok_or_else(|| "查不到最新的 Lean 版本（可以用 --toolchain v4.x.0 指定）".to_string());
    match toolchain.as_deref() {
        Some("latest") => latest(),
        Some(t) if t.contains(':') => Ok(t.to_string()),
        Some(t) => Ok(format!("leanprover/lean4:{t}")),
        None => match elan_home().and_then(|e| local_default(&e)) {
            Some(d) => {
                say!("\x1b[2m用本機的 Lean {}（要網路上最新的版本：--toolchain latest）\x1b[0m", crate::lean::tc_short(&d));
                Ok(d)
            }
            None => latest(),
        },
    }
}

/// 在 dir 執行 lake 會不會先下載 toolchain：釘的具體版本本機沒有、也沒有 override 時回傳 (釘的, 本機預設)
pub fn will_download(dir: &Path) -> Option<(String, Option<String>)> {
    let elan = elan_home()?;
    let tc = std::fs::read_to_string(dir.join("lean-toolchain")).ok()?.trim().to_string();
    if !concrete(&tc) || installed(&elan, &tc) || override_for(&elan, dir).is_some() {
        return None;
    }
    Some((tc, local_default(&elan)))
}

/// 執行 lake 之前呼叫：會下載 toolchain 時提醒；在終端機上問要不要繼續（預設不繼續），不是終端機就照常繼續
pub fn check_before_lake(dir: &Path) -> Result<(), String> {
    let Some((tc, default)) = will_download(dir) else { return Ok(()) };
    let p = crate::lean::tc_short(&tc).to_string();
    match &default {
        Some(d) => esay!(
            "注意：專案釘的 Lean {p} 本機沒有，接下來 lake 會先下載它（1～2 GB）。\n要改用本機的 {}：rupm lean use-local（只在這台電腦生效，不改 lean-toolchain）",
            crate::lean::tc_short(d)
        ),
        None => esay!("注意：專案釘的 Lean {p} 本機沒有，接下來 lake 會先下載它（1～2 GB）。"),
    }
    if std::io::stdin().is_terminal() && std::io::stderr().is_terminal() {
        eprint!("{}", crate::i18n::tr("要下載並繼續嗎？[y/N] "));
        let mut a = String::new();
        let _ = std::io::stdin().read_line(&mut a);
        if !matches!(a.trim(), "y" | "Y" | "yes") {
            return Err("已取消（沒有下載）".into());
        }
    }
    Ok(())
}

/// 檢查 lakefile 的依賴跟 target 相容的版本；apply 時改寫 lakefile（與 rupm.lock），sync 時接著 lake update
pub fn check_deps(target: &str, apply: bool, sync: bool) -> Result<(), String> {
    use crate::lean::Pick;
    let (file, toml) = if Path::new("lakefile.toml").exists() {
        ("lakefile.toml", true)
    } else if Path::new("lakefile.lean").exists() {
        ("lakefile.lean", false)
    } else {
        return Ok(());
    };
    let mut text = crate::read(file).ok_or_else(|| format!("讀不到 {file}"))?;
    let reqs = crate::manifest::lakefile_requires(&text, toml);
    if reqs.is_empty() {
        return Ok(());
    }
    let ts = crate::lean::tc_short(target).to_string();
    say!("檢查依賴有沒有跟 {ts} 相容的版本：");
    let mut changes: Vec<(String, crate::git::Resolved)> = vec![];
    for r in &reqs {
        let name = &r.name;
        let Some(rev) = r.rev.clone() else {
            say!("  {name}：沒有釘版本，由 lake update 決定");
            continue;
        };
        if crate::git::version_key(&rev).is_none() {
            say!("  {name}：跟著分支 {rev}，由 lake update 決定");
            continue;
        }
        let from_index = || crate::net::info("lean", name).ok().flatten().and_then(|p| p["install"]["git"].as_str().map(String::from));
        let Some(url) = r.git.clone().or_else(from_index) else {
            say!("  {name}：查不到 git 位址，請自己確認版本");
            continue;
        };
        let remote = match crate::git::ls_remote(&url) {
            Ok(x) => x,
            Err(e) => {
                say!("  {name}：{e}");
                continue;
            }
        };
        match crate::lean::pick(&url, &remote, r.sub_dir.as_deref(), target) {
            Pick::Exact(c) | Pick::Older(c) if c.version.label == rev => say!("  {name}：{rev} 可以用"),
            Pick::Exact(c) => {
                say!("  {name}：{rev} → {}", c.version.label);
                changes.push((name.clone(), c.version));
            }
            Pick::Older(c) => {
                say!(
                    "  {name}：{rev} → {}（沒有用 {ts} 的版本，這個用 {}，比較舊，多半能用）",
                    c.version.label,
                    c.toolchain.as_deref().map(crate::lean::tc_short).unwrap_or("?")
                );
                changes.push((name.clone(), c.version));
            }
            Pick::None { .. } => say!("  {name}：沒有跟 {ts} 相容的版本，留在 {rev}（可能編不過）"),
        }
    }
    if changes.is_empty() {
        return Ok(());
    }
    if !apply {
        say!("要一起改 lakefile 的依賴版本：rupm lean use-local --write");
        return Ok(());
    }
    let mut lock = crate::lock::Lock::load()?;
    for (name, v) in &changes {
        if let Some(t) = crate::manifest::lakefile_set_rev(&text, toml, name, &v.label) {
            text = t;
        }
        if let Some(p) = lock.as_mut().and_then(|l| l.packages.iter_mut().find(|p| p.eco == "lean" && p.name.eq_ignore_ascii_case(name))) {
            p.rev = Some(v.label.clone());
            p.commit = Some(v.commit.clone());
        }
    }
    crate::write(file, &text)?;
    if let Some(l) = &lock {
        l.save()?;
    }
    say!("已更新 {file} 的 {} 個依賴版本", changes.len());
    if sync {
        let mut args = vec!["update"];
        args.extend(changes.iter().map(|(n, _)| n.as_str()));
        crate::tool("lake", &args)?;
    } else {
        say!("接著執行 lake update");
    }
    Ok(())
}

/// rupm lean use-local [--write | --unset]
pub fn use_local(write: bool, unset: bool, sync: bool) -> Result<(), String> {
    let tc = crate::lean::project_toolchain().ok_or("這裡沒有 lean-toolchain（請在 Lean 專案的根目錄執行）")?;
    let elan = elan_home().ok_or("找不到 elan（~/.elan）：先執行 rupm setup lean")?;
    if unset {
        crate::tool("elan", &["override", "unset"])?;
        say!("已取消這個資料夾的 override，改回照 lean-toolchain（{}）", crate::lean::tc_short(&tc));
        return Ok(());
    }
    let d = local_default(&elan).ok_or("本機還沒有裝任何 Lean 正式版：先執行 rupm setup lean")?;
    let (p, ds) = (crate::lean::tc_short(&tc).to_string(), crate::lean::tc_short(&d).to_string());
    if p == ds {
        say!("專案釘的就是本機的 {ds}，不必改");
        return Ok(());
    }
    if write {
        std::fs::write("lean-toolchain", format!("{d}\n")).map_err(|e| format!("寫入 lean-toolchain 失敗：{e}"))?;
        if override_for(&elan, Path::new(".")).is_some() {
            let _ = crate::tool("elan", &["override", "unset"]);
        }
        say!("已把 lean-toolchain 從 {p} 改成 {ds}（記得 commit）");
    } else {
        if installed(&elan, &tc) {
            say!("提醒：本機也有專案釘的 {p}；改用 {ds} 是你的選擇，不是必要的");
        }
        crate::tool("elan", &["override", "set", &d])?;
        say!("這個資料夾改用本機的 {ds}（只在這台電腦生效，lean-toolchain 還是 {p}）\n要還原：rupm lean use-local --unset");
    }
    check_deps(&d, write, sync)?;
    say!("\x1b[2m還是編不過的話：rupm lean use-local --unset，再 elan toolchain install {tc}\x1b[0m");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_elan(name: &str, tcs: &[&str], settings: &str) -> PathBuf {
        let e = std::env::temp_dir().join(format!("rupm-leantc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&e);
        std::fs::create_dir_all(e.join("toolchains")).unwrap();
        for t in tcs {
            std::fs::create_dir_all(tc_dir(&e, t)).unwrap();
        }
        // 下載中斷留下的 lock 檔不算裝好
        std::fs::write(e.join("toolchains/leanprover--lean4---v4.40.lock"), "1").unwrap();
        std::fs::write(e.join("settings.toml"), settings).unwrap();
        e
    }

    #[test]
    fn build_choice() {
        let has = |t: &str| t.ends_with("v4.37.0");
        let (p36, p37) = ("leanprover/lean4:v4.36.0", "leanprover/lean4:v4.37.0");
        // 釘的本機沒有、預設有：改用預設
        assert!(use_default_for_build(Some(p36), Some(p37), has));
        // 釘的本機有：照釘的
        assert!(!use_default_for_build(Some(p37), Some(p37), has));
        assert!(!use_default_for_build(Some(p37), Some(p36), |_| true));
        // 兩個都沒有、沒有預設、沒有釘：不改（elan 照常處理）
        assert!(!use_default_for_build(Some(p36), Some("leanprover/lean4:v4.35.0"), has));
        assert!(!use_default_for_build(Some(p36), None, has));
        assert!(!use_default_for_build(None, Some(p37), has));
    }

    #[test]
    fn defaults_and_overrides() {
        let e = fake_elan("a", &["leanprover/lean4:v4.33.0", "leanprover/lean4:v4.37.0", "leanprover/lean4:v4.38.0-rc1"], "default_toolchain = \"leanprover/lean4:stable\"\n");
        // 頻道名稱：本機裝好的最新正式版（rc 不算、lock 檔不算）
        assert_eq!(installed_stable(&e), vec!["leanprover/lean4:v4.37.0", "leanprover/lean4:v4.33.0"]);
        assert_eq!(local_default(&e).as_deref(), Some("leanprover/lean4:v4.37.0"));
        // 具體版本而且裝了：用它
        let proj = e.join("proj");
        std::fs::create_dir_all(proj.join("sub")).unwrap();
        std::fs::write(
            e.join("settings.toml"),
            format!("default_toolchain = \"leanprover/lean4:v4.33.0\"\n[overrides]\n\"{}\" = \"leanprover/lean4:v4.37.0\"\n", proj.display()),
        )
        .unwrap();
        assert_eq!(local_default(&e).as_deref(), Some("leanprover/lean4:v4.33.0"));
        // override 也管子資料夾，不管上層與隔壁
        assert_eq!(override_for(&e, &proj.join("sub")).as_deref(), Some("leanprover/lean4:v4.37.0"));
        assert_eq!(override_for(&e, &e), None);
        // 預設版本沒裝：退回最新的正式版
        std::fs::write(e.join("settings.toml"), "default_toolchain = \"leanprover/lean4:v4.20.0\"\n").unwrap();
        assert_eq!(local_default(&e).as_deref(), Some("leanprover/lean4:v4.37.0"));
        assert!(concrete("leanprover/lean4:v4.37.0") && !concrete("leanprover/lean4:stable") && !concrete("leanprover/lean4:nightly-2026-01-01"));
        let _ = std::fs::remove_dir_all(&e);
    }
}
