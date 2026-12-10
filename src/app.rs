//! Cloudflare 應用（Cloudflare Workers / rucloud）：從 GitHub 下載應用資料夾（可以是 repo 的子資料夾），
//! 需要的話 npm install / npm run build，再用 rucloud deploy（或 wrangler deploy）部署。
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct AppOpts {
    /// false：只下載，不建置、不部署（--no-sync）
    pub sync: bool,
    /// 下載到哪個資料夾（--to，預設 ./<名稱>）
    pub to: Option<String>,
    /// 部署用的應用名稱（--app，預設用套件名稱）
    pub app: Option<String>,
    /// rucloud 管理埠（--admin 或環境變數 RUCLOUD_ADMIN）
    pub admin: Option<String>,
    /// 改用 npx wrangler deploy 部署到 Cloudflare（--wrangler）
    pub wrangler: bool,
    /// remove 時連資料一起刪（--purge）
    pub purge: bool,
}

/// GitHub 上的位置：owner/repo、分支、子資料夾
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub repo: String,
    pub branch: Option<String>,
    pub path: String,
}

/// 解析 https://github.com/owner/repo/tree/branch/path、github:owner/repo/path、owner/repo/path
pub fn parse_source(s: &str) -> Option<Source> {
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s)
        .strip_prefix("github.com/")
        .or_else(|| s.strip_prefix("github:"))
        .unwrap_or(s);
    let s = s.trim_end_matches('/');
    let parts: Vec<&str> = s.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() < 2 || parts[0].starts_with("http") {
        return None;
    }
    let repo = format!("{}/{}", parts[0], parts[1].trim_end_matches(".git"));
    if parts.len() >= 4 && (parts[2] == "tree" || parts[2] == "blob") {
        return Some(Source { repo, branch: Some(parts[3].to_string()), path: parts[4..].join("/") });
    }
    Some(Source { repo, branch: None, path: parts[2..].join("/") })
}

/// 索引沒收錄的應用 → 跟索引一樣格式的記錄
pub fn record(src: &Source, branch: &str, description: &str) -> Value {
    let name = src.path.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or_else(|| src.repo.split('/').nth(1).unwrap_or("app"));
    json!({"eco": "app", "name": name.to_lowercase(), "repo": src.repo, "path": src.path, "description": description,
        "install": {"git": format!("https://github.com/{}", src.repo), "branch": branch, "path": src.path, "app": name}})
}

pub fn has_wrangler(dir: &Path) -> bool {
    ["wrangler.jsonc", "wrangler.json", "wrangler.toml"].iter().any(|f| dir.join(f).exists())
}

fn git_out(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new("git").arg("-C").arg(dir).args(args).env("GIT_TERMINAL_PROMPT", "0").output().map_err(|e| format!("無法執行 git：{e}"))?;
    if !out.status.success() {
        return Err(format!("git {} 失敗：{}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// 下載應用資料夾到 dest；子資料夾用 sparse checkout，只抓需要的部分。
/// rev：分支、tag 或 commit SHA。回傳實際下載的 commit（dest 已經存在時回傳 None）。
pub fn download(git_url: &str, rev: &str, path: &str, dest: &Path) -> Result<Option<String>, String> {
    if dest.exists() {
        if has_wrangler(dest) {
            println!("{} 已經存在，直接使用", dest.display());
            return Ok(None);
        }
        return Err(format!("{} 已經存在，而且不是 Cloudflare 應用（用 --to 換一個資料夾）", dest.display()));
    }
    let name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("app");
    let tmp: PathBuf = dest.with_file_name(format!(".{name}.rupm-tmp"));
    let _ = fs::remove_dir_all(&tmp);
    let result = (|| {
        fs::create_dir_all(&tmp).map_err(|e| format!("建立 {} 失敗：{e}", tmp.display()))?;
        git_out(&tmp, &["init", "-q"])?;
        git_out(&tmp, &["remote", "add", "origin", git_url])?;
        if !path.is_empty() {
            git_out(&tmp, &["sparse-checkout", "set", path])?;
        }
        println!("\x1b[2m→ git fetch {git_url} {rev}\x1b[0m");
        git_out(&tmp, &["fetch", "-q", "--depth", "1", "origin", rev]).map_err(|e| format!("{git_url} 抓不到 {rev}：{e}"))?;
        git_out(&tmp, &["checkout", "-q", "FETCH_HEAD"])?;
        let commit = git_out(&tmp, &["rev-parse", "HEAD"])?;
        let sub = if path.is_empty() { tmp.clone() } else { tmp.join(path) };
        if !sub.is_dir() {
            return Err(format!("{git_url} 的 {rev} 沒有 {path} 資料夾"));
        }
        if path.is_empty() {
            let _ = fs::remove_dir_all(tmp.join(".git"));
        }
        fs::rename(&sub, dest).map_err(|e| format!("搬到 {} 失敗：{e}", dest.display()))?;
        Ok(commit)
    })();
    let _ = fs::remove_dir_all(&tmp);
    let commit = result?;
    if !has_wrangler(dest) {
        let _ = fs::remove_dir_all(dest);
        return Err("這個資料夾沒有 wrangler.jsonc / wrangler.json / wrangler.toml，不是 Cloudflare 應用".into());
    }
    Ok(Some(commit))
}

/// want：使用者指定的版本（分支、tag 或 SHA）；commit：rupm.lock 記錄的版本（還原時用）
pub fn install(p: &Value, o: &AppOpts, want: Option<&str>, commit: Option<&str>) -> Result<(), String> {
    let i = &p["install"];
    let name = p["name"].as_str().unwrap_or("app");
    let git_url = i["git"].as_str().ok_or("索引資料缺少 git 位址")?;
    let branch = want.unwrap_or(i["branch"].as_str().unwrap_or("main"));
    let path = i["path"].as_str().unwrap_or("");
    let dir = o.to.clone().unwrap_or_else(|| name.to_string());
    let dest = PathBuf::from(&dir);
    let from = if path.is_empty() { git_url.to_string() } else { format!("{git_url}/tree/{branch}/{path}") };
    println!("下載 {from} → {}", dest.display());
    if let Some(got) = download(git_url, commit.unwrap_or(branch), path, &dest)? {
        crate::lock::record(crate::lock::Locked {
            eco: "app".into(),
            name: name.to_string(),
            source: "git".into(),
            git: Some(git_url.to_string()),
            rev: Some(branch.to_string()),
            commit: Some(got.clone()),
            subdir: Some(path.to_string()).filter(|s| !s.is_empty()),
            dir: Some(dir.clone()),
            app: Some(o.app.clone().unwrap_or_else(|| i["app"].as_str().unwrap_or(name).to_string())),
            ..Default::default()
        })?;
        println!("已記錄到 rupm.lock：app:{name} @ {branch}（{}）", &got[..12.min(got.len())]);
    }
    if !o.sync {
        println!("已下載到 {}（--no-sync：沒有建置與部署）\n本機試跑：cd {} && rucloud dev .", dest.display(), dest.display());
        return Ok(());
    }
    // 有 npm 依賴就安裝；有 build script 就建置
    if let Ok(t) = fs::read_to_string(dest.join("package.json")) {
        let pj: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
        let has_deps = ["dependencies", "devDependencies"].iter().any(|k| pj[k].as_object().is_some_and(|o| !o.is_empty()));
        if has_deps {
            crate::tool_in(Some(&dest), "npm", &["install"])?;
        }
        if pj["scripts"]["build"].is_string() {
            crate::tool_in(Some(&dest), "npm", &["run", "build"])?;
        }
    }
    let app_name = o.app.clone().unwrap_or_else(|| name.to_string());
    if o.wrangler {
        return crate::tool_in(Some(&dest), "npx", &["wrangler", "deploy", "--name", &app_name]);
    }
    let dest_s = dest.to_string_lossy().to_string();
    let msg = format!("rupm install {from}");
    let mut args = vec!["deploy", dest_s.as_str(), "--app", app_name.as_str(), "-m", msg.as_str()];
    let admin = admin(o);
    if let Some(a) = &admin {
        args.extend(["--admin", a.as_str()]);
    }
    crate::tool_in(None, "rucloud", &args)?;
    println!("已部署 {app_name}（之後要更新：rucloud deploy {dest_s} --app {app_name}）");
    Ok(())
}

fn admin(o: &AppOpts) -> Option<String> {
    o.admin.clone().or_else(|| std::env::var("RUCLOUD_ADMIN").ok()).filter(|s| !s.is_empty())
}

pub fn remove(name: &str, o: &AppOpts) -> Result<(), String> {
    let app_name = o.app.clone().unwrap_or_else(|| name.to_string());
    if o.wrangler {
        return crate::tool_in(None, "npx", &["wrangler", "delete", "--name", &app_name]);
    }
    let mut args = vec!["delete", app_name.as_str()];
    if o.purge {
        args.push("--purge");
    }
    let admin = admin(o);
    if let Some(a) = &admin {
        args.extend(["--admin", a.as_str()]);
    }
    crate::tool_in(None, "rucloud", &args)?;
    println!("已從 rucloud 刪除 {app_name}（下載的資料夾沒有動）");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources() {
        let s = parse_source("https://github.com/ccc-claude-opus/rucloud/tree/main/apps/friendbook").unwrap();
        assert_eq!(s, Source { repo: "ccc-claude-opus/rucloud".into(), branch: Some("main".into()), path: "apps/friendbook".into() });
        let s = parse_source("github:cloudflare/templates/d1-template").unwrap();
        assert_eq!((s.repo.as_str(), s.branch, s.path.as_str()), ("cloudflare/templates", None, "d1-template"));
        let s = parse_source("owner/repo.git").unwrap();
        assert_eq!((s.repo.as_str(), s.path.as_str()), ("owner/repo", ""));
        assert!(parse_source("friendbook").is_none());
        let r = record(&parse_source("ccc-claude-opus/rucloud/apps/Map").unwrap(), "main", "");
        assert_eq!(r["name"], "map");
        assert_eq!(r["install"]["path"], "apps/Map");
    }
}
