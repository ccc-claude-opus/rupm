//! rupm clean：找回被佔用的空間。
//!
//! 依語言分組掃描，只列出來、問過才刪：
//! - lean：沒被任何專案用到的 Lean toolchain、~/.elan/tmp 的下載殘留、rupm 的 Lean 原始碼（lean-src）
//! - rust：cargo 的 registry / git 快取
//! - npm：npm cache（npm cache clean）
//! - pip：pip cache（pip cache purge）
//! - rupm：rupm 自己的下載快取（cache/git，各種語言共用）
//!
//! 沒指定語言時：--dry-run 列出全部；終端機上列出全部再問要清哪幾種；--yes 必須指定語言。
use std::collections::HashSet;
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// 支援的清理對象（依序顯示）
const ECOS: [&str; 5] = ["lean", "rust", "npm", "pip", "rupm"];

/// 一個可以刪除的對象
struct Target {
    label: String,
    size: u64,
    what: What,
}

enum What {
    /// 檔案或資料夾，直接刪
    Path(PathBuf),
    /// elan 的 toolchain，用 elan toolchain uninstall
    Toolchain(String),
    /// 交給工具的指令（npm cache clean、pip cache purge）
    Run { prog: String, args: Vec<String> },
}

struct Group {
    eco: &'static str,
    title: &'static str,
    targets: Vec<Target>,
    /// 附註（例如「保留 N 個…」），有才印
    note: Option<String>,
}

/// 大小（跟 du -sh 一樣用 1024 進位）
pub fn sized(n: u64) -> String {
    match n {
        n if n >= 1 << 30 => format!("{:.1}G", n as f64 / (1u64 << 30) as f64),
        n if n >= 1 << 20 => format!("{:.0}M", n as f64 / (1u64 << 20) as f64),
        n if n >= 1 << 10 => format!("{:.0}k", n as f64 / (1u64 << 10) as f64),
        n => format!("{n}B"),
    }
}

/// 資料夾大小（不跟著符號連結跑）
fn dir_size(p: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(md) = e.metadata() else { continue };
            let ft = md.file_type();
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                total += md.len();
            }
        }
    }
    total
}

fn path_size(p: &Path) -> u64 {
    fs::symlink_metadata(p).map(|m| if m.is_dir() { dir_size(p) } else { m.len() }).unwrap_or(0)
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn elan_home() -> Option<PathBuf> {
    std::env::var_os("ELAN_HOME")
        .map(PathBuf::from)
        .or_else(|| home().map(|h| h.join(".elan")))
        .filter(|p| p.is_dir())
}

/// toolchain 名稱 → ~/.elan/toolchains 裡的資料夾（elan 把 / 換成 --、: 換成 ---）
fn toolchain_dir(elan: &Path, tc: &str) -> PathBuf {
    elan.join("toolchains").join(tc.replace('/', "--").replace(':', "---"))
}

/// elan show 列出的 toolchain（含 active 那一段；同一行有 (resolved from default …) 也在內）
fn installed_toolchains() -> Vec<String> {
    let Ok(out) = Command::new("elan").arg("show").output() else { return vec![] };
    if !out.status.success() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut v: Vec<String> = vec![];
    for line in text.lines() {
        let Some(first) = line.split_whitespace().next() else { continue };
        if first.contains('/') && first.contains(':') && !v.iter().any(|x| x == first) {
            v.push(first.to_string());
        }
    }
    v
}

/// 專案在用的 toolchain（只留版本的部分，例如 v4.36.0）與專案資料夾
fn used_toolchains(elan: &Path) -> (HashSet<String>, Vec<PathBuf>) {
    let mut used = HashSet::new();
    let mut projects = vec![];
    let add = |used: &mut HashSet<String>, tc: &str| {
        let t = tc.trim();
        if !t.is_empty() {
            used.insert(crate::lean::tc_short(t).to_string());
        }
    };
    // settings.toml：default_toolchain、overrides
    if let Ok(t) = fs::read_to_string(elan.join("settings.toml")) {
        if let Ok(st) = toml::from_str::<toml::Value>(&t) {
            if let Some(d) = st.get("default_toolchain").and_then(|v| v.as_str()) {
                add(&mut used, d);
            }
            if let Some(o) = st.get("overrides").and_then(|v| v.as_table()) {
                for (dir, tc) in o {
                    if let Some(tc) = tc.as_str() {
                        add(&mut used, tc);
                    }
                    if let Some(tc) = fs::read_to_string(Path::new(dir).join("lean-toolchain")).ok() {
                        add(&mut used, &tc);
                    }
                }
            }
        }
    }
    // elan show：（resolved from default 'leanprover/lean4:stable'）→ 實際版本
    if let Ok(out) = Command::new("elan").arg("show").output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if line.contains("resolved from default") {
                if let Some(tc) = line.split_whitespace().next() {
                    add(&mut used, tc);
                }
            }
        }
    }
    // ~/.elan/known-projects：elan 執行過的專案
    if let Ok(t) = fs::read_to_string(elan.join("known-projects")) {
        for line in t.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let dir = PathBuf::from(line);
            if let Ok(tc) = fs::read_to_string(dir.join("lean-toolchain")) {
                add(&mut used, &tc);
            }
            projects.push(dir);
        }
    }
    // 目前目錄（rupm 一定在專案裡執行）
    if let Some(tc) = crate::lean::project_toolchain() {
        add(&mut used, &tc);
    }
    projects.push(PathBuf::from("."));
    (used, projects)
}

/// rupm.lock 有用到的 Lean --bin 安裝：<名稱>-<commit 12 碼>（跟 lean-src 的資料夾同名）
fn referenced_src(projects: &[PathBuf]) -> HashSet<String> {
    let mut set = HashSet::new();
    for dir in projects {
        let Ok(t) = fs::read_to_string(dir.join(crate::lock::LOCK_FILE)) else { continue };
        let Ok(l) = crate::lock::Lock::parse(&t) else { continue };
        for p in l.packages.iter().filter(|p| p.bins.is_some()) {
            if let Some(c) = p.commit.as_deref() {
                set.insert(format!("{}-{}", p.name.replace('/', "-"), &c[..12.min(c.len())]));
            }
        }
    }
    set
}

/// 一個小工具跑得起來嗎（npm、pip…）
fn tool_ok(prog: &str, args: &[&str]) -> bool {
    Command::new(prog).args(args).output().map(|o| o.status.success()).unwrap_or(false)
}

fn lean_groups(elan: &Path, used: &HashSet<String>, projects: &[PathBuf]) -> Vec<Group> {
    let mut groups = vec![];

    // Lean toolchain
    let mut v = vec![];
    let all = installed_toolchains();
    let mut kept = 0;
    for tc in &all {
        let dir = toolchain_dir(elan, tc);
        if !dir.is_dir() {
            continue;
        }
        if used.contains(crate::lean::tc_short(tc)) {
            kept += 1;
            continue;
        }
        v.push(Target { label: tc.clone(), size: dir_size(&dir), what: What::Toolchain(tc.clone()) });
    }
    let note = (kept > 0 && !v.is_empty()).then(|| format!("（保留 {kept} 個有專案在用的 toolchain）"));
    groups.push(Group { eco: "lean", title: "沒有專案在用的 Lean toolchain（刪了下次要用時 elan 會重新下載）", targets: v, note });

    // ~/.elan/tmp：1 小時內還在寫的可能是下載中，先跳過
    let mut v = vec![];
    let mut busy = 0usize;
    if let Ok(rd) = fs::read_dir(elan.join("tmp")) {
        for entry in rd.flatten() {
            let p = entry.path();
            let fresh = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() < 3600).unwrap_or(false);
            if fresh {
                busy += 1;
                continue;
            }
            v.push(Target { label: p.file_name().unwrap_or_default().to_string_lossy().to_string(), size: path_size(&p), what: What::Path(p) });
        }
    }
    let note = (busy > 0).then(|| format!("（跳過 {busy} 個 1 小時內還有在寫入的檔案，可能正在下載）"));
    groups.push(Group { eco: "lean", title: "elan 的下載暫存（~/.elan/tmp，中斷的下載，elan 不會再用）", targets: v, note });

    // rupm 的 Lean 原始碼
    if let Some(h) = crate::publish::rupm_home() {
        let referenced = referenced_src(projects);
        let mut v = vec![];
        if let Ok(rd) = fs::read_dir(h.join("lean-src")) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                if referenced.contains(&name) {
                    continue;
                }
                v.push(Target { label: name, size: dir_size(&p), what: What::Path(p) });
            }
        }
        groups.push(Group { eco: "lean", title: "rupm 的 Lean 原始碼（lean-src；沒有 rupm.lock 用到，下次安裝會重新下載與建置）", targets: v, note: None });
    }
    groups
}

fn rust_groups() -> Vec<Group> {
    let Some(c) = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| home().map(|h| h.join(".cargo"))) else {
        return vec![];
    };
    let mut v = vec![];
    for rel in ["registry/cache", "registry/src", "git/db", "git/checkouts"] {
        let p = c.join(rel);
        if p.is_dir() {
            v.push(Target { label: rel.to_string(), size: dir_size(&p), what: What::Path(p) });
        }
    }
    vec![Group { eco: "rust", title: "cargo 的快取（registry 與 git，刪了下次會重新下載）", targets: v, note: None }]
}

fn npm_groups() -> Vec<Group> {
    if !tool_ok("npm", &["--version"]) {
        return vec![];
    }
    let mut v = vec![];
    if let Some(d) = home().map(|h| h.join(".npm/_cacache")).filter(|d| d.is_dir()) {
        v.push(Target {
            label: "npm cache".into(),
            size: dir_size(&d),
            what: What::Run { prog: "npm".into(), args: vec!["cache".into(), "clean".into(), "--force".into()] },
        });
    }
    vec![Group { eco: "npm", title: "npm 的快取（用 npm cache clean 清）", targets: v, note: None }]
}

fn pip_groups() -> Vec<Group> {
    let py = crate::python();
    let out = Command::new(&py).args(["-m", "pip", "cache", "dir"]).output();
    let dir = out.ok().filter(|o| o.status.success()).map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())).filter(|d| d.is_dir());
    let Some(dir) = dir else { return vec![] };
    let v = vec![Target {
        label: dir.display().to_string(),
        size: dir_size(&dir),
        what: What::Run { prog: py, args: vec!["-m".into(), "pip".into(), "cache".into(), "purge".into()] },
    }];
    vec![Group { eco: "pip", title: "pip 的快取（用 pip cache purge 清）", targets: v, note: None }]
}

fn rupm_groups() -> Vec<Group> {
    let Some(h) = crate::publish::rupm_home() else { return vec![] };
    let mut v = vec![];
    if let Ok(rd) = fs::read_dir(h.join("cache/git")) {
        for entry in rd.flatten() {
            let p = entry.path();
            v.push(Target { label: p.file_name().unwrap_or_default().to_string_lossy().to_string(), size: path_size(&p), what: What::Path(p) });
        }
    }
    vec![Group { eco: "rupm", title: "rupm 的下載快取（cache/git，各種語言共用；下次安裝會重新下載）", targets: v, note: None }]
}

fn scan() -> Vec<Group> {
    let mut g = match elan_home() {
        Some(e) => {
            let (used, projects) = used_toolchains(&e);
            lean_groups(&e, &used, &projects)
        }
        None => vec![],
    };
    g.extend(rust_groups());
    g.extend(npm_groups());
    g.extend(pip_groups());
    g.extend(rupm_groups());
    g
}

fn print_groups(groups: &[&Group]) {
    for g in groups {
        if g.targets.is_empty() {
            continue;
        }
        if let Some(n) = &g.note {
            say!("\x1b[2m{n}\x1b[0m");
        }
        let total: u64 = g.targets.iter().map(|t| t.size).sum();
        say!("\x1b[1m{}\x1b[0m（{} 項，{}）", g.title, g.targets.len(), sized(total));
        for t in &g.targets {
            say!("  {:>7}  {}", sized(t.size), t.label);
        }
    }
}

/// 用編號選語言：回傳選到的 eco；None＝取消
fn ask_selection(available: &[(&'static str, u64, usize)], total: u64) -> Result<Option<Vec<&'static str>>, String> {
    use std::io::BufRead;
    for (i, (eco, size, n)) in available.iter().enumerate() {
        say!("  [{}] {eco:<5} {}（{n} 項）", i + 1, sized(*size));
    }
    sayp!("要清理哪些？（輸入編號，逗號分隔；a=全部，共 {}；直接 Enter 取消）：", sized(total));
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
    let line = line.trim();
    if line.is_empty() {
        return Ok(None);
    }
    if matches!(line.to_lowercase().as_str(), "a" | "all" | "全部") {
        return Ok(Some(available.iter().map(|(e, _, _)| *e).collect()));
    }
    let mut picked = vec![];
    for part in line.split([',', '，', ' ']).filter(|s| !s.is_empty()) {
        let i: usize = part.parse().map_err(|_| format!("不認得這個編號：{part}"))?;
        match available.get(i.wrapping_sub(1)).filter(|_| i >= 1) {
            Some((eco, _, _)) => picked.push(*eco),
            None => return Err(format!("沒有第 {i} 項")),
        }
    }
    Ok(Some(picked))
}

/// 語言名稱的別名（跟 rupm 其他指令一致）；Ok(None)＝全部
fn norm_eco(e: &str) -> Result<Option<&'static str>, String> {
    Ok(Some(match e {
        "all" | "全部" => return Ok(None),
        "lean" | "lake" => "lean",
        "rust" | "cargo" | "crates" => "rust",
        "npm" | "node" | "js" => "npm",
        "pip" | "python" | "py" => "pip",
        "rupm" | "cache" => "rupm",
        other => return Err(format!("clean 不支援 {other}（可用：{}）", ECOS.join("、"))),
    }))
}

/// rupm clean [語言...] [--dry-run] [--yes]
pub fn clean(which: &[String], dry: bool, yes: bool) -> Result<(), String> {
    // 先驗證語言：不認得的、--yes 沒指定語言的，都在掃描前就結束
    let mut all = false;
    let mut requested: Vec<&'static str> = vec![];
    for w in which {
        match norm_eco(w)? {
            Some(e) => requested.push(e),
            None => all = true,
        }
    }
    if which.is_empty() && yes {
        return Err("--yes 要指定要清哪些語言（例如 rupm clean lean rust --yes）".into());
    }
    say!("\x1b[1m清理空間\x1b[0m：掃描 elan、cargo、npm、pip 與 rupm 的快取（只列出，確認後才刪）");
    let groups = scan();
    let available: Vec<(&'static str, u64, usize)> = ECOS
        .iter()
        .copied()
        .filter_map(|e| {
            let ts: Vec<&Target> = groups.iter().filter(|g| g.eco == e).flat_map(|g| &g.targets).collect();
            (!ts.is_empty()).then(|| (e, ts.iter().map(|t| t.size).sum(), ts.len()))
        })
        .collect();
    if available.is_empty() {
        say!("沒有可以清理的項目");
        return Ok(());
    }
    // all → 全部
    if all {
        requested = available.iter().map(|(e, _, _)| *e).collect();
    }

    // 決定這次要處理哪些語言；印出對應的明細
    let selected: Vec<&'static str> = if which.is_empty() {
        let all_groups: Vec<&Group> = groups.iter().collect();
        print_groups(&all_groups);
        if dry {
            say!("\x1b[2m以上只是列出（--dry-run）；要刪除請指定語言（例如 rupm clean lean npm），或在終端機確認\x1b[0m");
            return Ok(());
        }
        if !std::io::stdin().is_terminal() {
            say!("要刪除請指定語言（例如 rupm clean lean npm）或加 --yes（非互動環境不會詢問）");
            return Ok(());
        }
        let total: u64 = available.iter().map(|(_, s, _)| s).sum();
        match ask_selection(&available, total)? {
            Some(v) => v,
            None => {
                say!("沒有刪除任何東西");
                return Ok(());
            }
        }
    } else {
        let picked: Vec<&'static str> = requested.into_iter().filter(|e| available.iter().any(|(a, _, _)| a == e)).collect();
        let sel: Vec<&Group> = groups.iter().filter(|g| picked.contains(&g.eco) && !g.targets.is_empty()).collect();
        if sel.is_empty() {
            say!("沒有可以清理的項目");
            return Ok(());
        }
        print_groups(&sel);
        if dry {
            say!("\x1b[2m以上只是列出（--dry-run）；要刪除請在終端機確認或加 --yes\x1b[0m");
            return Ok(());
        }
        picked
    };

    let targets: Vec<&Target> = groups.iter().filter(|g| selected.contains(&g.eco)).flat_map(|g| &g.targets).collect();
    let total: u64 = targets.iter().map(|t| t.size).sum();
    esay!("清單依 ~/.elan/known-projects 與目前專案判斷；別的磁碟上的專案不在清單裡，刪之前請自行確認");
    // 有指定語言時（剛剛不是用選單選的）再問一次；--yes 不問
    if !which.is_empty() && !yes {
        if !std::io::stdin().is_terminal() {
            say!("要刪除請加 --yes（非互動環境不會詢問）");
            return Ok(());
        }
        sayp!("要清除以上 {} 項（共 {}）嗎？[y/N] ", targets.len(), sized(total));
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).map_err(|e| e.to_string())?;
        if !matches!(line.trim().to_lowercase().as_str(), "y" | "yes" | "是") {
            say!("沒有刪除任何東西");
            return Ok(());
        }
    }
    let mut freed = 0u64;
    let mut removed = 0usize;
    for t in targets {
        let ok = match &t.what {
            What::Path(p) => {
                let r = if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) };
                match r {
                    Ok(()) => true,
                    Err(e) => {
                        esay!("刪除 {} 失敗：{e}", p.display());
                        false
                    }
                }
            }
            What::Toolchain(tc) => match crate::tool_in(None, "elan", &["toolchain", "uninstall", tc]) {
                Ok(()) => true,
                Err(e) => {
                    esay!("刪除 toolchain {tc} 失敗：{e}");
                    false
                }
            },
            What::Run { prog, args } => {
                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                match crate::tool_in(None, prog, &a) {
                    Ok(()) => true,
                    Err(e) => {
                        esay!("清除 {} 失敗：{e}", t.label);
                        false
                    }
                }
            }
        };
        if ok {
            freed += t.size;
            removed += 1;
        }
    }
    say!("已清除 {removed} 項，回收 {}", sized(freed));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(sized(999), "999B");
        assert_eq!(sized(1536), "2k");
        assert_eq!(sized(3 << 20), "3M");
        assert_eq!(sized((33u64 << 30) / 10), "3.3G");
        let d = std::env::temp_dir().join(format!("rupm-clean-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("a/b")).unwrap();
        fs::write(d.join("a/b/x"), vec![0u8; 1000]).unwrap();
        fs::write(d.join("y"), vec![0u8; 24]).unwrap();
        assert_eq!(dir_size(&d), 1024);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn ecos() {
        assert_eq!(norm_eco("cargo").unwrap(), Some("rust"));
        assert_eq!(norm_eco("python").unwrap(), Some("pip"));
        assert_eq!(norm_eco("all").unwrap(), None);
        assert!(norm_eco("go").is_err());
    }
}
