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

fn git(args: &[&str]) -> Result<(), String> {
    crate::tool_in(None, "git", args)
}

/// 下載應用資料夾到 dest；子資料夾用 sparse checkout，只抓需要的部分。
pub fn download(git_url: &str, branch: &str, path: &str, dest: &Path) -> Result<(), String> {
    if dest.exists() {
        if has_wrangler(dest) {
            println!("{} 已經存在，直接使用", dest.display());
            return Ok(());
        }
        return Err(format!("{} 已經存在，而且不是 Cloudflare 應用（用 --to 換一個資料夾）", dest.display()));
    }
    let name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("app");
    let tmp: PathBuf = dest.with_file_name(format!(".{name}.rupm-tmp"));
    let _ = fs::remove_dir_all(&tmp);
    let tmp_s = tmp.to_string_lossy().to_string();
    let result = (|| {
        if path.is_empty() {
            git(&["clone", "--depth", "1", "--branch", branch, git_url, &tmp_s])?;
            fs::rename(&tmp, dest).map_err(|e| format!("搬到 {} 失敗：{e}", dest.display()))
        } else {
            git(&["clone", "--depth", "1", "--filter=blob:none", "--sparse", "--branch", branch, git_url, &tmp_s])?;
            git(&["-C", &tmp_s, "sparse-checkout", "set", path])?;
            let sub = tmp.join(path);
            if !sub.is_dir() {
                return Err(format!("{git_url} 的 {branch} 分支沒有 {path} 資料夾"));
            }
            fs::rename(&sub, dest).map_err(|e| format!("搬到 {} 失敗：{e}", dest.display()))
        }
    })();
    let _ = fs::remove_dir_all(&tmp);
    result?;
    if !has_wrangler(dest) {
        let _ = fs::remove_dir_all(dest);
        return Err("這個資料夾沒有 wrangler.jsonc / wrangler.json / wrangler.toml，不是 Cloudflare 應用".into());
    }
    Ok(())
}

pub fn install(p: &Value, o: &AppOpts) -> Result<(), String> {
    let i = &p["install"];
    let name = p["name"].as_str().unwrap_or("app");
    let git_url = i["git"].as_str().ok_or("索引資料缺少 git 位址")?;
    let branch = i["branch"].as_str().unwrap_or("main");
    let path = i["path"].as_str().unwrap_or("");
    let dest = PathBuf::from(o.to.clone().unwrap_or_else(|| name.to_string()));
    let from = if path.is_empty() { git_url.to_string() } else { format!("{git_url}/tree/{branch}/{path}") };
    println!("下載 {from} → {}", dest.display());
    download(git_url, branch, path, &dest)?;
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
