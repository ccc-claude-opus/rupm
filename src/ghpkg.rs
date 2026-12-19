//! 2.6：GitHub 上還沒發佈到 crates.io、npm、PyPI 的套件。
//!
//! `rupm install npm:owner/repo`（rust:、pip: 一樣）直接從 GitHub 安裝，釘在一個 commit：
//! - Rust：`cargo add --git https://github.com/owner/repo --rev <commit> <套件>`（Cargo.toml 記下 rev）
//! - npm：`npm install github:owner/repo#<commit>`（package.json 記下 commit）
//! - Python：`pip install "<套件> @ git+https://github.com/owner/repo@<commit>"`，同一行加到 requirements.txt
//!
//! 套件名稱問 rupm 網站（它讀 repo 的 Cargo.toml、package.json、pyproject.toml）；commit 用 git ls-remote 查。
use std::process::Command;

/// rust / npm / pip 的 owner/repo（npm 的 @scope/name 是一般的套件名稱）。
/// 允許 repo 之後的子資料夾：owner/repo/subdir/...（套件在 repo 的子資料夾裡）
pub fn is_github_name(eco: &str, name: &str) -> bool {
    if !matches!(eco, "rust" | "npm" | "pip") || name.starts_with('@') {
        return false;
    }
    let parts: Vec<&str> = name.split('/').collect();
    parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)))
}

/// owner/repo 與子資料夾（第三段之後全是子資料夾路徑）
pub fn split_repo(full: &str) -> (&str, Option<&str>) {
    match full.split_once('/') {
        Some((owner, rest)) => match rest.split_once('/') {
            Some((repo, sub)) if !sub.is_empty() => (&full[..owner.len() + 1 + repo.len()], Some(sub)),
            _ => (full, None),
        },
        _ => (full, None),
    }
}

/// 套件名稱與是否已發佈：問 rupm 網站；網站連不上或找不到就用 repo 名稱（是否已發佈不知道）
pub fn lookup(eco: &str, full: &str) -> (String, Option<bool>) {
    let v = crate::net::info(eco, full).ok().flatten();
    let pkg = v
        .as_ref()
        .and_then(|v| v["package"].as_str().map(String::from))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| full.rsplit('/').next().unwrap_or(full).to_string());
    (pkg, v.and_then(|v| v["unpublished"].as_bool()))
}

pub fn package_name(eco: &str, full: &str) -> String {
    lookup(eco, full).0
}

fn is_commit(r: &str) -> bool {
    (7..=40).contains(&r.len()) && r.chars().all(|c| c.is_ascii_hexdigit())
}

/// git ls-remote 的輸出 → commit；tag 優先用 ^{} 那一行（annotated tag 指向的 commit）
pub fn pick_commit(out: &str) -> Option<String> {
    let lines: Vec<(&str, &str)> = out.lines().filter_map(|l| l.split_once('\t')).collect();
    lines.iter().find(|(_, r)| r.ends_with("^{}")).or(lines.first()).map(|(sha, _)| sha.to_string())
}

/// 分支、tag 或 commit（沒寫就是預設分支）→ commit
pub fn resolve_commit(full: &str, rref: Option<&str>) -> Result<String, String> {
    if let Some(r) = rref.filter(|r| is_commit(r)) {
        return Ok(r.to_string());
    }
    let url = format!("https://github.com/{full}");
    let want = rref.unwrap_or("HEAD");
    let mut args = vec!["ls-remote".to_string(), url.clone(), want.to_string()];
    if rref.is_some() {
        args.push(format!("refs/tags/{want}^{{}}"));
    }
    let out = Command::new("git").args(&args).output().map_err(|e| format!("執行 git 失敗：{e}（需要 git）"))?;
    if !out.status.success() {
        return Err(format!("找不到 GitHub repo {full}（git ls-remote 失敗）"));
    }
    pick_commit(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| format!("{full} 沒有 {want} 這個分支或 tag"))
}

/// requirements.txt 的一行（有子資料夾時加 #subdirectory=）
pub fn requirement(pkg: &str, full: &str, commit: &str) -> String {
    let (repo, subdir) = split_repo(full);
    let base = format!("{pkg} @ git+https://github.com/{repo}@{commit}");
    match subdir {
        Some(s) => format!("{base}#subdirectory={s}"),
        None => base,
    }
}

/// 安裝指令（程式、參數）
pub fn install_command(eco: &str, full: &str, pkg: &str, commit: &str, python: &str) -> (String, Vec<String>) {
    let git = format!("https://github.com/{full}");
    match eco {
        "rust" => ("cargo".into(), vec!["add".into(), "--git".into(), git, "--rev".into(), commit.into(), pkg.into()]),
        "npm" => ("npm".into(), vec!["install".into(), format!("github:{full}#{commit}")]),
        _ => (python.into(), vec!["-m".into(), "pip".into(), "install".into(), requirement(pkg, full, commit)]),
    }
}

pub fn install(eco: &str, full: &str, rref: Option<&str>, sync: bool, python: &str) -> Result<(), String> {
    let (repo, subdir) = split_repo(full);
    let (pkg, unpublished) = lookup(eco, repo);
    let commit = resolve_commit(repo, rref)?;
    let short = &commit[..commit.len().min(12)];
    // 有子資料夾：cargo / npm 的 git 依賴不支援子資料夾，
    // 把子資料夾抓進 rupm 的快取，再用本機路徑安裝（rupm.lock 記下 git + commit，rupm install 會重新取得）
    if let Some(sub) = subdir {
        return install_subdir(eco, full, repo, sub, &pkg, &commit, sync, python);
    }
    let (prog, args) = install_command(eco, full, &pkg, &commit, python);
    if eco != "pip" || sync {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        crate::tool(&prog, &a)?;
    }
    if eco == "pip" {
        let line = requirement(&pkg, full, &commit);
        let text = std::fs::read_to_string("requirements.txt").unwrap_or_default();
        // 已經有同名的（舊的 commit 或 PyPI 版本）先拿掉，再加新的一行
        let text = crate::manifest::requirements_remove(&text, &pkg).unwrap_or(text);
        if let Some(t) = crate::manifest::requirements_add(&text, &line) {
            std::fs::write("requirements.txt", t).map_err(|e| format!("寫入 requirements.txt 失敗：{e}"))?;
            say!("已加到 requirements.txt：{line}");
        }
    }
    let reg = registry_name(eco);
    let note = match unpublished {
        Some(true) => format!("；還沒發佈到 {reg}"),
        Some(false) => format!("；{reg} 上也有發佈的版本：rupm install {eco}:{pkg}"),
        None => String::new(),
    };
    if eco == "pip" && !sync {
        say!("--no-sync：{eco}:{full} 記到 requirements.txt（還沒安裝；套件 {pkg}，commit {short}{note}）");
    } else {
        say!("已從 GitHub 安裝 {eco}:{full}（套件 {pkg}，commit {short}{note}）");
    }
    Ok(())
}

/// 子資料夾的套件名稱：讀抓下來的 manifest（Cargo.toml / package.json / pyproject.toml）
fn manifest_name(eco: &str, src: &std::path::Path) -> String {
    let read = |f: &str| std::fs::read_to_string(src.join(f)).unwrap_or_default();
    match eco {
        "rust" => read("Cargo.toml").lines().find_map(|l| {
            let t = l.trim();
            t.strip_prefix("name").and_then(|r| r.trim().strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_string())
        }),
        "npm" => serde_json::from_str::<serde_json::Value>(&read("package.json")).ok().and_then(|v| v["name"].as_str().map(String::from)),
        _ => read("pyproject.toml").lines().find_map(|l| {
            let t = l.trim();
            t.strip_prefix("name").and_then(|r| r.trim().strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_string())
        }),
    }
    .unwrap_or_else(|| src.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())
}

/// 子資料夾套件：抓進 $RUPM_HOME/cache/git/<owner>--<repo>/<commit> 的子資料夾，再用本機路徑安裝
fn install_subdir(eco: &str, full: &str, repo: &str, sub: &str, _pkg: &str, commit: &str, sync: bool, python: &str) -> Result<(), String> {
    let short = &commit[..commit.len().min(12)];
    let home = crate::publish::rupm_home().ok_or("找不到 rupm 的資料夾（HOME 沒有設定）")?;
    // fetch_dir 會把「子資料夾的內容」放進 dest
    let src = home.join("cache").join("git").join(repo.replace('/', "--")).join(format!("{short}-{}", sub.replace('/', "__")));
    if !src.is_dir() {
        crate::app::fetch_dir(&format!("https://github.com/{repo}"), commit, sub, &src)?;
    }
    // 真正的套件名稱以子資料夾的 manifest 為準（lookup 只查得到 repo）
    let pkg = &manifest_name(eco, &src);
    match eco {
        "rust" => {
            if !sync {
                esay!("--no-sync：只抓原始碼到 {}（未加入 Cargo.toml）", src.display());
                return Ok(());
            }
            crate::tool("cargo", &["add", "--path", src.to_string_lossy().as_ref()])?;
        }
        "npm" => {
            if !sync {
                esay!("--no-sync：只抓原始碼到 {}（未 npm install）", src.display());
                return Ok(());
            }
            crate::tool("npm", &["install", src.to_string_lossy().as_ref()])?;
        }
        _ => {
            // pip 原生支援子資料夾，不需要快取
            let line = requirement(pkg, full, commit);
            if sync {
                crate::tool(python, &["-m", "pip", "install", &line])?;
            }
            let text = std::fs::read_to_string("requirements.txt").unwrap_or_default();
            let text = crate::manifest::requirements_remove(&text, pkg).unwrap_or(text);
            if let Some(t) = crate::manifest::requirements_add(&text, &line) {
                std::fs::write("requirements.txt", t).map_err(|e| format!("寫入 requirements.txt 失敗：{e}"))?;
                say!("已加到 requirements.txt：{line}");
            }
            say!("已從 GitHub 安裝 {eco}:{full}（套件 {pkg}，commit {short}）");
            return Ok(());
        }
    }
    crate::lock::record(crate::lock::Locked {
        eco: eco.into(),
        name: full.into(),
        source: "github".into(),
        git: Some(format!("https://github.com/{repo}")),
        rev: Some(commit.to_string()),
        commit: Some(commit.to_string()),
        subdir: Some(sub.into()),
        dir: Some(src.to_string_lossy().to_string()),
        ..Default::default()
    })?;
    say!("已從 GitHub 安裝 {eco}:{full}（套件 {pkg}，commit {short}；原始碼在 {}，rupm.lock 有記錄，rupm install 會重新取得）", src.display());
    Ok(())
}

pub fn registry_name(eco: &str) -> &'static str {
    match eco {
        "rust" => "crates.io",
        "npm" => "npm",
        _ => "PyPI",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(is_github_name("npm", "immerjs/use-immer"));
        assert!(is_github_name("rust", "leanprover/elan"));
        assert!(!is_github_name("npm", "@types/node"));
        assert!(!is_github_name("npm", "react"));
        assert!(!is_github_name("lean", "leanprover/std"));
        assert!(is_github_name("pip", "a/b/c"));
    }

    #[test]
    fn commits() {
        let out = "1111111111111111111111111111111111111111\trefs/tags/v1.0\n2222222222222222222222222222222222222222\trefs/tags/v1.0^{}\n";
        assert_eq!(pick_commit(out).unwrap(), "2222222222222222222222222222222222222222");
        assert_eq!(pick_commit("abc\tHEAD\n").unwrap(), "abc");
        assert_eq!(pick_commit(""), None);
        assert!(is_commit("23749fe") && !is_commit("v1.0") && !is_commit("main"));
    }

    #[test]
    fn commands() {
        let c = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(install_command("rust", "a/b", "b-core", c, "python3").1, ["add", "--git", "https://github.com/a/b", "--rev", c, "b-core"]);
        assert_eq!(install_command("npm", "a/b", "b", c, "python3").1, ["install", &format!("github:a/b#{c}")]);
        assert_eq!(install_command("pip", "a/b", "b_py", c, "py").0, "py");
        assert_eq!(requirement("b_py", "a/b", c), format!("b_py @ git+https://github.com/a/b@{c}"));
    }
}

/// Rust 套件裝成執行檔：rupm install rust:owner/repo --bin
/// （cargo install --git … --rev <commit> <套件> --force）
pub fn install_bin(eco: &str, full: &str, rref: Option<&str>, to: Option<&str>) -> Result<(), String> {
    if eco != "rust" {
        return Err(format!("--bin 只適用於 Lean / Rust 套件，{eco}:{full} 不是"));
    }
    let (repo, _subdir) = split_repo(full);
    let (pkg, _unpublished) = lookup(eco, repo);
    let commit = resolve_commit(repo, rref)?;
    let mut args = vec![
        "install".to_string(),
        "--git".into(),
        format!("https://github.com/{repo}"),
        "--rev".into(),
        commit.clone(),
        pkg.clone(),
        "--force".into(),
    ];
    if let Some(to) = to {
        args.push("--root".into());
        args.push(to.into());
    }
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    crate::tool("cargo", &a)?;
    let short = &commit[..commit.len().min(12)];
    say!("已從 GitHub 安裝執行檔 rust:{full}（套件 {pkg}，commit {short}）");
    Ok(())
}
