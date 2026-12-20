//! Cloudflare 應用（Cloudflare Workers / rucloud）：從 GitHub 下載應用資料夾（可以是 repo 的子資料夾），
//! 需要的話 npm install / npm run build，再用 rucloud deploy（或 wrangler deploy）部署。
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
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
    /// GGUF 模型的量化版本（--quant，例如 Q8_0）
    pub quant: Option<String>,
    /// Lean 套件裝成執行檔（--bin，例如 rupm install lean:xxx --bin）
    pub bin: bool,
    /// --bin 只裝這些 lean_exe（--bin 名稱、名稱可逗號分隔或重複 --bin）；空表示全部
    pub exe: Vec<String>,
    /// Lean 套件全域註冊（--lib，見 doc/lean-global-lib.md）
    pub lib: bool,
    /// --lib 只註冊這些 lean_lib；空表示全部
    pub lib_modules: Vec<String>,
    /// --lib 覆蓋同名模組（--force）
    pub force: bool,
    /// docker image 的 port 對應（--port 8080:80，可重複）
    pub ports: Vec<String>,
    /// docker image 的 volume（--volume 名稱:/data 或 /host:/data，可重複）
    pub volumes: Vec<String>,
    /// docker image 的環境變數（--env KEY=值，可重複）
    pub envs: Vec<String>,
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
    let out = std::process::Command::new("git").arg("-C").arg(dir).args(args).env("GIT_TERMINAL_PROMPT", "0").output().map_err(|e| format!("無法執行 git：{e}（請先安裝 git：https://git-scm.com/downloads）"))?;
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
            say!("{} 已經存在，直接使用", dest.display());
            return Ok(None);
        }
        return Err(format!("{} 已經存在，而且不是 Cloudflare 應用（用 --to 換一個資料夾）", dest.display()));
    }
    let commit = fetch_dir(git_url, rev, path, dest)?;
    if !has_wrangler(dest) {
        let _ = fs::remove_dir_all(dest);
        return Err("這個資料夾沒有 wrangler.jsonc / wrangler.json / wrangler.toml，不是 Cloudflare 應用".into());
    }
    Ok(Some(commit))
}

/// 把 git repo 某個版本的（子）資料夾下載到 dest（dest 不能已經存在）；子資料夾用 sparse checkout。回傳 commit
pub fn fetch_dir(git_url: &str, rev: &str, path: &str, dest: &Path) -> Result<String, String> {
    // 指定了 commit SHA（例如照 rupm.lock 還原）：先找快取，同一個 commit 不重複下載
    let cache = cache_path(git_url, rev, path);
    if let Some(c) = cache.as_ref().filter(|c| c.is_dir()) {
        say!("\x1b[2m→ 用快取 {}\x1b[0m", c.display());
        copy_dir(c, dest)?;
        return Ok(rev.to_string());
    }
    let commit = fetch_dir_git(git_url, rev, path, dest)?;
    // 內容驗證：指定 SHA 時，抓到的必須正是那個 commit
    if crate::git::is_sha(rev) && rev.len() == 40 && commit != rev {
        let _ = fs::remove_dir_all(dest);
        return Err(format!("{git_url} 回傳的 commit {commit} 跟要求的 {rev} 不同，已停止安裝"));
    }
    if let Some(c) = cache {
        // 快取失敗不影響安裝
        let tmp = c.with_extension("tmp");
        let _ = fs::remove_dir_all(&tmp);
        if copy_dir(dest, &tmp).is_ok() && fs::rename(&tmp, &c).is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
    }
    Ok(commit)
}

/// 下載快取：$RUPM_HOME/cache/git/<網址>/<commit>[-<子資料夾>]，只快取完整的 commit SHA（內容不會變）。
/// RUPM_NO_CACHE=1 停用。
fn cache_path(git_url: &str, rev: &str, path: &str) -> Option<PathBuf> {
    if !(crate::git::is_sha(rev) && rev.len() == 40) || std::env::var_os("RUPM_NO_CACHE").is_some() {
        return None;
    }
    let safe = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect::<String>();
    let dir = crate::publish::rupm_home()?.join("cache/git").join(safe(git_url.trim_start_matches("https://").trim_start_matches("file://")));
    fs::create_dir_all(&dir).ok()?;
    Some(dir.join(if path.is_empty() { rev.to_string() } else { format!("{rev}-{}", safe(path)) }))
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("建立 {} 失敗：{e}", to.display()))?;
    for e in fs::read_dir(from).map_err(|e| format!("讀取 {} 失敗：{e}", from.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        let ft = e.file_type().map_err(|e| e.to_string())?;
        if ft.is_dir() {
            copy_dir(&src, &dst)?;
        } else if ft.is_symlink() {
            #[cfg(unix)]
            {
                let target = fs::read_link(&src).map_err(|e| e.to_string())?;
                std::os::unix::fs::symlink(target, &dst).map_err(|e| format!("建立 {} 失敗：{e}", dst.display()))?;
            }
        } else {
            fs::copy(&src, &dst).map_err(|e| format!("複製到 {} 失敗：{e}", dst.display()))?;
        }
    }
    Ok(())
}

fn fetch_dir_git(git_url: &str, rev: &str, path: &str, dest: &Path) -> Result<String, String> {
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
        say!("\x1b[2m→ git fetch {git_url} {rev}\x1b[0m");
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
        if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(|e| format!("建立 {} 失敗：{e}", parent.display()))?;
        }
        fs::rename(&sub, dest).map_err(|e| format!("搬到 {} 失敗：{e}", dest.display()))?;
        Ok(commit)
    })();
    let _ = fs::remove_dir_all(&tmp);
    result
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
    say!("下載 {from} → {}", dest.display());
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
        say!("已記錄到 rupm.lock：app:{name} @ {branch}（{}）", &got[..12.min(got.len())]);
    }
    if !o.sync {
        say!("已下載到 {}（--no-sync：沒有建置與部署）\n本機試跑：cd {} && rucloud dev .", dest.display(), dest.display());
        return Ok(());
    }
    deploy(&dest, &o.app.clone().unwrap_or_else(|| name.to_string()), o, &format!("rupm install {from}"))
}

/// 建置並部署已經下載好的應用資料夾：準備資源（D1 migrations、secrets）→ npm install / build → 部署
pub fn deploy(dest: &Path, app_name: &str, o: &AppOpts, msg: &str) -> Result<(), String> {
    let secrets = prepare(dest);
    // 有 npm 依賴就安裝；有 build script 就建置
    if let Ok(t) = fs::read_to_string(dest.join("package.json")) {
        let pj: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
        let has_deps = ["dependencies", "devDependencies"].iter().any(|k| pj[k].as_object().is_some_and(|o| !o.is_empty()));
        if has_deps {
            crate::tool_in(Some(dest), "npm", &["install"])?;
        }
        if pj["scripts"]["build"].is_string() {
            crate::tool_in(Some(dest), "npm", &["run", "build"])?;
        }
    }
    if o.wrangler {
        crate::tool_in(Some(dest), "npx", &["wrangler", "deploy", "--name", app_name])?;
        ensure_secrets(app_name, &secrets, o, dest)?;
        if uses_d1(dest) && dest.join("migrations").is_dir() {
            say!("D1 的 migrations 請套用到 Cloudflare：cd {} && npx wrangler d1 migrations apply <資料庫> --remote", dest.display());
        }
        return Ok(());
    }
    let dest_s = dest.to_string_lossy().to_string();
    let mut args = vec!["deploy", dest_s.as_str(), "--app", app_name, "-m", msg];
    let admin = admin(o);
    if let Some(a) = &admin {
        args.extend(["--admin", a.as_str()]);
    }
    crate::tool_in(None, "rucloud", &args)?;
    ensure_secrets(app_name, &secrets, o, dest)?; // rucloud secret put 會自己重新載入應用
    say!("已部署 {app_name}（之後要更新：rupm update app:{app_name}）");
    Ok(())
}

fn wrangler_text(dir: &Path) -> String {
    ["wrangler.jsonc", "wrangler.json", "wrangler.toml"].iter().filter_map(|f| fs::read_to_string(dir.join(f)).ok()).collect::<Vec<_>>().join("\n")
}

/// wrangler 設定有 D1 綁定
pub fn uses_d1(dir: &Path) -> bool {
    wrangler_text(dir).contains("d1_databases")
}

/// 部署前的準備，回傳應用需要的 secrets 名稱。
/// - D1：rucloud 部署時會自動套用 migrations/；應用只有 schema.sql 時，轉成 migrations/0001_schema.sql
///   （migrations 會記錄套用過哪些，之後升級不會重複執行）
pub fn prepare(dir: &Path) -> Vec<String> {
    let cfg = wrangler_text(dir);
    if cfg.contains("d1_databases") && !cfg.contains("migrations_dir") && !dir.join("migrations").exists() {
        if let Some(schema) = ["schema.sql", "db/schema.sql", "sql/schema.sql"].iter().map(|f| dir.join(f)).find(|f| f.is_file()) {
            let m = dir.join("migrations");
            if fs::create_dir_all(&m).is_ok() && fs::copy(&schema, m.join("0001_schema.sql")).is_ok() {
                say!("D1：{} 轉成 migrations/0001_schema.sql，部署時自動建立資料表", schema.strip_prefix(dir).unwrap_or(&schema).display());
            }
        }
    }
    secret_keys(dir)
}

/// .dev.vars.example（或 .sample、.template、.env.example）列出的 secrets 名稱
pub fn secret_keys(dir: &Path) -> Vec<String> {
    let Some(t) = [".dev.vars.example", ".dev.vars.sample", ".dev.vars.template", ".env.example"].iter().find_map(|f| fs::read_to_string(dir.join(f)).ok()) else {
        return vec![];
    };
    t.lines()
        .filter_map(|l| {
            let l = l.trim().strip_prefix("export ").unwrap_or(l.trim());
            let (k, _) = l.split_once('=')?;
            let k = k.trim();
            (!l.starts_with('#') && !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then(|| k.to_string())
        })
        .collect()
}

/// 還沒設定的 secrets：環境變數 RUPM_SECRET_<名稱> 有值就用，終端機上就逐一詢問，否則印出設定方式
fn ensure_secrets(app: &str, keys: &[String], o: &AppOpts, dir: &Path) -> Result<(), String> {
    use std::io::{IsTerminal, Write};
    use std::process::{Command, Stdio};
    if keys.is_empty() {
        return Ok(());
    }
    let admin = admin(o);
    let with_admin = |mut v: Vec<String>| {
        if let (false, Some(a)) = (o.wrangler, &admin) {
            v.extend(["--admin".into(), a.clone()]);
        }
        v
    };
    let (prog, list_args): (&str, Vec<String>) = if o.wrangler {
        ("npx", vec!["wrangler".into(), "secret".into(), "list".into(), "--name".into(), app.into()])
    } else {
        ("rucloud", with_admin(vec!["secret".into(), "list".into(), app.into()]))
    };
    let existing = Command::new(prog).args(&list_args).current_dir(dir).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let missing: Vec<&String> = keys.iter().filter(|k| !existing.contains(k.as_str())).collect();
    let mut later = vec![];
    for k in missing {
        let value = match std::env::var(format!("RUPM_SECRET_{k}")) {
            Ok(v) if !v.is_empty() => Some(v),
            _ if std::io::stdin().is_terminal() => {
                sayp!("{app} 需要 secret {k}（直接按 Enter 略過）：");
                let _ = std::io::stdout().flush();
                let mut line = String::new();
                std::io::stdin().read_line(&mut line).map_err(|e| e.to_string())?;
                Some(line.trim().to_string()).filter(|v| !v.is_empty())
            }
            _ => None,
        };
        let Some(v) = value else {
            later.push(k.clone());
            continue;
        };
        let args: Vec<String> = if o.wrangler {
            vec!["wrangler".into(), "secret".into(), "put".into(), k.clone(), "--name".into(), app.into()]
        } else {
            with_admin(vec!["secret".into(), "put".into(), app.into(), k.clone()])
        };
        say!("\x1b[2m→ {prog} {}\x1b[0m", args.join(" "));
        let mut child = Command::new(prog).args(&args).current_dir(dir).stdin(Stdio::piped()).spawn().map_err(|e| format!("執行 {prog} 失敗：{e}"))?;
        child.stdin.take().unwrap().write_all(v.as_bytes()).map_err(|e| e.to_string())?;
        if !child.wait().map_err(|e| e.to_string())?.success() {
            return Err(format!("設定 secret {k} 失敗"));
        }
    }
    if !later.is_empty() {
        say!("還沒設定的 secrets（應用可能無法正常運作）：");
        for k in &later {
            if o.wrangler {
                say!("  npx wrangler secret put {k} --name {app}");
            } else {
                say!("  echo -n 值 | rucloud secret put {app} {k}{}", admin.as_ref().map(|a| format!(" --admin {a}")).unwrap_or_default());
            }
        }
        say!("（也可以設環境變數 RUPM_SECRET_<名稱> 再執行 rupm install / update）");
    }
    Ok(())
}

/// 升級已安裝的應用：下載新版取代資料夾（保留 .dev.vars 與本機資料 .rucloud、.wrangler；
/// 舊版留在 .rupm-backup/），再重新部署。rucloud 上的 D1、KV、R2 資料跟著應用名稱，不受影響；新的 migrations 部署時自動套用。
pub fn upgrade(p: &crate::lock::Locked, commit: &str, o: &AppOpts) -> Result<(), String> {
    let dir = p.dir.clone().unwrap_or_else(|| p.name.clone());
    let dest = PathBuf::from(&dir);
    let git = p.git.as_deref().ok_or("rupm.lock 缺少 git 位址")?;
    let new = dest.with_file_name(format!(".{}.rupm-new", dest.file_name().and_then(|n| n.to_str()).unwrap_or("app")));
    let _ = fs::remove_dir_all(&new);
    download(git, commit, p.subdir.as_deref().unwrap_or(""), &new)?;
    if dest.exists() {
        let old = p.commit.as_deref().map(|c| &c[..12.min(c.len())]).unwrap_or("old");
        let backup = PathBuf::from(".rupm-backup").join(format!("{}-{old}", dest.file_name().and_then(|n| n.to_str()).unwrap_or("app")));
        let _ = fs::remove_dir_all(&backup);
        fs::create_dir_all(backup.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::rename(&dest, &backup).map_err(|e| format!("備份 {} 失敗：{e}", dest.display()))?;
        fs::rename(&new, &dest).map_err(|e| format!("搬到 {} 失敗：{e}", dest.display()))?;
        for keep in [".dev.vars", ".rucloud", ".wrangler", "node_modules"] {
            if backup.join(keep).exists() && !dest.join(keep).exists() {
                let _ = fs::rename(backup.join(keep), dest.join(keep));
            }
        }
        if let Ok(rd) = fs::read_dir(&backup) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with(".dev.vars.") && !dest.join(&n).exists() && ![".example", ".sample", ".template"].iter().any(|x| n.ends_with(x)) {
                    let _ = fs::rename(e.path(), dest.join(&n));
                }
            }
        }
        say!("舊版備份在 {}", backup.display());
    } else {
        fs::rename(&new, &dest).map_err(|e| format!("搬到 {} 失敗：{e}", dest.display()))?;
    }
    if !o.sync {
        say!("已下載新版到 {}（--no-sync：沒有建置與部署）", dest.display());
        return Ok(());
    }
    let app_name = o.app.clone().or(p.app.clone()).unwrap_or_else(|| p.name.clone());
    deploy(&dest, &app_name, o, &format!("rupm update {}", &commit[..12.min(commit.len())]))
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
    say!("已從 rucloud 刪除 {app_name}（下載的資料夾沒有動）");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepare_d1_and_secrets() {
        let d = std::env::temp_dir().join(format!("rupm-prepare-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("wrangler.toml"), "name = \"x\"\n[[d1_databases]]\nbinding = \"DB\"\ndatabase_name = \"x\"\n").unwrap();
        fs::write(d.join("schema.sql"), "CREATE TABLE IF NOT EXISTS t (a);\n").unwrap();
        fs::write(d.join(".dev.vars.example"), "# 說明\nAPI_KEY=\nexport SESSION_SECRET=xxx\n\nbad key=1\n").unwrap();
        assert_eq!(prepare(&d), ["API_KEY", "SESSION_SECRET"]);
        assert!(d.join("migrations/0001_schema.sql").exists());
        // 已經有 migrations：不動
        fs::write(d.join("schema.sql"), "changed").unwrap();
        prepare(&d);
        assert_ne!(fs::read_to_string(d.join("migrations/0001_schema.sql")).unwrap(), "changed");
        let _ = fs::remove_dir_all(&d);
    }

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
