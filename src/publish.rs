//! rupm login / logout / whoami / publish / unpublish：
//! 把已經放在 GitHub 上的專案收錄進 rupm 索引（專案留在 GitHub，rupm 只記錄位置）。
//! 身分用 GitHub token：rupm login 時取得（gh auth token 或貼上 personal access token），
//! 存在 ~/.config/rupm/credentials.json（權限 600）。網站用它向 GitHub 確認身分與 push 權限，不保存。
use crate::net;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

/// rupm 自己的資料夾（快取、使用者的語言描述檔）：$RUPM_HOME，預設 ~/.rupm
pub fn rupm_home() -> Option<PathBuf> {
    env::var("RUPM_HOME").ok().map(PathBuf::from).or_else(|| env::var("HOME").ok().map(|h| PathBuf::from(h).join(".rupm")))
}

fn cred_path() -> PathBuf {
    if let Ok(h) = env::var("RUPM_HOME") {
        return PathBuf::from(h).join("credentials.json");
    }
    let base = env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(env::var("HOME").unwrap_or_else(|_| ".".into())).join(".config"));
    base.join("rupm").join("credentials.json")
}

/// 目前的 GitHub token：環境變數 RUPM_GITHUB_TOKEN 優先，其次是 rupm login 存的
pub fn token() -> Result<String, String> {
    if let Ok(t) = env::var("RUPM_GITHUB_TOKEN") {
        if !t.trim().is_empty() {
            return Ok(t.trim().to_string());
        }
    }
    let text = fs::read_to_string(cred_path()).map_err(|_| "還沒登入：先執行 rupm login".to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|_| "登入資料壞了，請重新 rupm login".to_string())?;
    v["github_token"].as_str().map(String::from).ok_or_else(|| "登入資料壞了，請重新 rupm login".into())
}

/// 用 GitHub API 問 token 是誰的
fn github_login(token: &str) -> Result<String, String> {
    let (status, v) = net::request("GET", &format!("{}/user", net::github_api()), token, None)?;
    if status == 401 {
        return Err("GitHub 不接受這個 token（無效或已過期）".into());
    }
    if status >= 400 {
        return Err(format!("GitHub 回應 {status}"));
    }
    v["login"].as_str().map(String::from).ok_or_else(|| "GitHub 沒有回傳帳號".into())
}

fn read_secret(prompt: &str) -> Result<String, String> {
    print!("{prompt}");
    std::io::stdout().flush().ok();
    // 終端機上關掉回顯（不是終端機時 stty 會失敗，沒關係）
    let tty = Command::new("stty").arg("-echo").stdin(std::process::Stdio::inherit()).status().is_ok_and(|s| s.success());
    let mut line = String::new();
    let r = std::io::stdin().lock().read_line(&mut line);
    if tty {
        let _ = Command::new("stty").arg("echo").stdin(std::process::Stdio::inherit()).status();
        println!();
    }
    r.map_err(|e| format!("讀取失敗：{e}"))?;
    Ok(line.trim().to_string())
}

pub fn login(token_arg: Option<String>) -> Result<(), String> {
    let token = match token_arg {
        Some(t) => t,
        None => {
            let gh = Command::new("gh").args(["auth", "token"]).output().ok().filter(|o| o.status.success());
            match gh.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|t| !t.is_empty()) {
                Some(t) => {
                    println!("使用 gh 的 GitHub 登入（gh auth token）");
                    t
                }
                None => {
                    println!("請貼上 GitHub personal access token（https://github.com/settings/tokens；公開 repo 不需要勾任何權限）");
                    read_secret("token：")?
                }
            }
        }
    };
    if token.is_empty() {
        return Err("沒有 token".into());
    }
    let login = github_login(&token)?;
    let path = cred_path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("建立 {} 失敗：{e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(&json!({ "github_token": token, "login": login })).unwrap();
    write_private(&path, &text)?;
    println!("已登入：{login}（存在 {}）", path.display());
    Ok(())
}

#[cfg(unix)]
fn write_private(path: &PathBuf, text: &str) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path).map_err(|e| format!("寫入 {} 失敗：{e}", path.display()))?;
    f.write_all(text.as_bytes()).map_err(|e| format!("寫入 {} 失敗：{e}", path.display()))
}

#[cfg(not(unix))]
fn write_private(path: &PathBuf, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|e| format!("寫入 {} 失敗：{e}", path.display()))
}

pub fn logout() -> Result<(), String> {
    let path = cred_path();
    if fs::remove_file(&path).is_ok() {
        println!("已登出（刪除 {}）", path.display());
    } else {
        println!("本來就沒有登入");
    }
    Ok(())
}

fn api_error(status: u16, v: &Value) -> String {
    let msg = v["error"].as_str().unwrap_or("未知錯誤");
    format!("rupm 網站回應 {status}：{msg}")
}

pub fn whoami() -> Result<(), String> {
    let token = token()?;
    let (status, v) = net::request("GET", &format!("{}/api/whoami", net::registry()), &token, None)?;
    if status >= 400 {
        return Err(api_error(status, &v));
    }
    println!("{}", v["login"].as_str().unwrap_or("?"));
    let list = v["published"].as_array().cloned().unwrap_or_default();
    if !list.is_empty() {
        println!("收錄的套件：");
        for p in list {
            println!("  {}:{}  （{}）", p["eco"].as_str().unwrap_or(""), p["name"].as_str().unwrap_or(""), p["repo"].as_str().unwrap_or(""));
        }
    }
    Ok(())
}

/// git remote 網址 → owner/repo（只認 GitHub）
pub fn github_repo_of(url: &str) -> Option<String> {
    let u = url.trim();
    let rest = u
        .strip_prefix("git@github.com:")
        .or_else(|| u.strip_prefix("ssh://git@github.com/"))
        .or_else(|| u.strip_prefix("https://github.com/"))
        .or_else(|| u.strip_prefix("http://github.com/"))
        .or_else(|| u.strip_prefix("git://github.com/"))?;
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let parts: Vec<&str> = rest.split('/').collect();
    (parts.len() == 2 && parts.iter().all(|p| !p.is_empty())).then(|| rest.to_string())
}

fn git_out(args: &[&str]) -> Option<String> {
    let o = Command::new("git").args(args).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// 依目前目錄的檔案判斷可以收錄成哪一種
pub fn detect_eco() -> Result<String, String> {
    let has = |f: &str| std::path::Path::new(f).exists();
    let mut found = vec![];
    if has("lakefile.toml") || has("lakefile.lean") {
        found.push("lean");
    }
    if has("wrangler.jsonc") || has("wrangler.json") || has("wrangler.toml") {
        found.push("app");
    }
    if has("CMakeLists.txt") {
        found.push("cpp");
    }
    for l in crate::langs::all().iter().filter(|l| l.kind == "indexed") {
        // 有 manifest 的看 manifest；應用（沒有 manifest）看 markers 與內容
        let hit = if l.manifest.is_empty() { crate::langs::markers_match(l, std::path::Path::new(".")) } else { !l.manifest.contains('/') && has(&l.manifest) };
        if hit {
            found.push(l.id.as_str());
        }
    }
    match found.as_slice() {
        [one] => Ok(one.to_string()),
        [] => Err("目前目錄看不出是 Lean（lakefile）、C/C++（CMakeLists.txt）還是 Cloudflare 應用（wrangler 設定）；請指定，例如 rupm publish app".into()),
        many => Err(format!("目前目錄同時像 {}，請指定，例如 rupm publish {}", many.join("、"), many[0])),
    }
}

pub struct PublishOpts {
    pub eco: Option<String>,
    pub name: Option<String>,
    pub github: bool,
    pub path: Option<String>,
    pub branch: Option<String>,
    pub repo: Option<String>,
}

pub fn publish(o: &PublishOpts) -> Result<(), String> {
    let token = token()?;
    let eco = match &o.eco {
        Some(e) => e.clone(),
        None => detect_eco()?,
    };
    if !crate::indexed_eco(&eco) {
        return Err(format!("rupm 只收錄 lean、cpp、app 與描述檔裡 kind = \"indexed\" 的語言；{eco} 請用它自己的套件管理器發佈（cargo publish / npm publish / twine upload）"));
    }
    let repo = match &o.repo {
        Some(r) => r.clone(),
        None => {
            let url = git_out(&["remote", "get-url", "origin"]).ok_or("目前目錄不是 git repo，或沒有 origin remote（也可以用 --repo owner/repo 指定）")?;
            github_repo_of(&url).ok_or_else(|| format!("origin 不是 GitHub 的 repo：{url}"))?
        }
    };
    let path = match &o.path {
        Some(p) => p.trim_matches('/').to_string(),
        None if o.repo.is_none() => git_out(&["rev-parse", "--show-prefix"]).unwrap_or_default().trim_end_matches('/').to_string(),
        None => String::new(),
    };
    if o.repo.is_none() {
        if let Some(st) = git_out(&["status", "--porcelain", "--", "."]) {
            if !st.is_empty() {
                println!("注意：還有沒 commit 的修改；rupm 收錄的是 GitHub 上的版本");
            }
        }
    }
    let mut body = json!({ "eco": eco, "repo": repo, "path": path });
    if let Some(b) = &o.branch {
        body["branch"] = json!(b);
    }
    if o.github {
        body["github"] = json!(true);
    } else if let Some(n) = &o.name {
        body["name"] = json!(n);
    }
    let where_ = if path.is_empty() { repo.clone() } else { format!("{repo}/{path}") };
    println!("收錄 {where_} 為 {eco} …");
    let (status, v) = net::request("POST", &format!("{}/api/publish", net::registry()), &token, Some(&body))?;
    if status == 409 {
        let mut msg = api_error(status, &v);
        if let Some(s) = v["suggestion"].as_str() {
            msg.push_str(&format!("\n  換名稱：rupm publish {eco} --name <新名稱>\n  或用 GitHub 位址：rupm publish {eco} --github   （會收錄成 {eco}:{s}）"));
        }
        return Err(msg);
    }
    if status >= 400 {
        return Err(api_error(status, &v));
    }
    let p = &v["package"];
    let name = p["name"].as_str().unwrap_or("");
    println!(
        "{}：{eco}:{name}（{}）\n安裝：rupm install {eco}:{name}",
        if v["updated"] == json!(true) { "已更新" } else { "已收錄" },
        p["description"].as_str().filter(|d| !d.is_empty()).unwrap_or("沒有說明")
    );
    Ok(())
}

pub fn unpublish(eco: &str, name: &str) -> Result<(), String> {
    let token = token()?;
    let url = format!("{}/api/publish/{eco}/{}", net::registry(), net::enc(name));
    let (status, v) = net::request("DELETE", &url, &token, None)?;
    if status >= 400 {
        return Err(api_error(status, &v));
    }
    println!("已移除 {}", v["removed"].as_str().unwrap_or(name));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes() {
        assert_eq!(github_repo_of("git@github.com:ccc-claude-opus/rupm.git").as_deref(), Some("ccc-claude-opus/rupm"));
        assert_eq!(github_repo_of("https://github.com/ccc-lean/leanai").as_deref(), Some("ccc-lean/leanai"));
        assert_eq!(github_repo_of("ssh://git@github.com/a/b.git/").as_deref(), Some("a/b"));
        assert_eq!(github_repo_of("https://gitlab.com/a/b"), None);
        assert_eq!(github_repo_of("https://github.com/a"), None);
    }
}
