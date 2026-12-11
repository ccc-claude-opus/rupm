//! 2.6：GitHub 上還沒發佈到 crates.io、npm、PyPI 的套件。
//!
//! `rupm install npm:owner/repo`（rust:、pip: 一樣）直接從 GitHub 安裝，釘在一個 commit：
//! - Rust：`cargo add --git https://github.com/owner/repo --rev <commit> <套件>`（Cargo.toml 記下 rev）
//! - npm：`npm install github:owner/repo#<commit>`（package.json 記下 commit）
//! - Python：`pip install "<套件> @ git+https://github.com/owner/repo@<commit>"`，同一行加到 requirements.txt
//!
//! 套件名稱問 rupm 網站（它讀 repo 的 Cargo.toml、package.json、pyproject.toml）；commit 用 git ls-remote 查。
use std::process::Command;

/// rust / npm / pip 的 owner/repo（npm 的 @scope/name 是一般的套件名稱）
pub fn is_github_name(eco: &str, name: &str) -> bool {
    if !matches!(eco, "rust" | "npm" | "pip") || name.starts_with('@') {
        return false;
    }
    let parts: Vec<&str> = name.split('/').collect();
    parts.len() == 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)))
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

/// requirements.txt 的一行
pub fn requirement(pkg: &str, full: &str, commit: &str) -> String {
    format!("{pkg} @ git+https://github.com/{full}@{commit}")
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
    let (pkg, unpublished) = lookup(eco, full);
    let commit = resolve_commit(full, rref)?;
    let short = &commit[..commit.len().min(12)];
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
            println!("已加到 requirements.txt：{line}");
        }
    }
    let reg = registry_name(eco);
    let note = match unpublished {
        Some(true) => format!("；還沒發佈到 {reg}"),
        Some(false) => format!("；{reg} 上也有發佈的版本：rupm install {eco}:{pkg}"),
        None => String::new(),
    };
    if eco == "pip" && !sync {
        println!("--no-sync：{eco}:{full} 記到 requirements.txt（還沒安裝；套件 {pkg}，commit {short}{note}）");
    } else {
        println!("已從 GitHub 安裝 {eco}:{full}（套件 {pkg}，commit {short}{note}）");
    }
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
        assert!(!is_github_name("pip", "a/b/c"));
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
