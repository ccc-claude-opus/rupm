//! Docker / Docker Compose 專案套件（eco = docker）：從 rupm 索引或 GitHub 下載 compose 專案，
//! `compose up -d --build` 啟動，生命週期用 `rupm docker up|down|ps|logs|restart|pull` 管理。
//! 只有 Dockerfile 的專案會產生一份最小 compose.yaml 後照常管理（doc/docker.md 決策 1A）。
//! 引擎依序找 docker compose → docker-compose → podman compose → podman-compose。

use crate::app::AppOpts;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const COMPOSE_FILES: [&str; 4] = ["compose.yaml", "compose.yml", "docker-compose.yaml", "docker-compose.yml"];

pub fn compose_file(dir: &Path) -> Option<PathBuf> {
    if let Some(f) = COMPOSE_FILES.iter().map(|f| dir.join(f)).find(|f| f.is_file()) {
        return Some(f);
    }
    // docker-compose.vm.yml 這種變體檔名也算（執行時用 -f 指定）
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    (n.starts_with("docker-compose.") || n.starts_with("compose.")) && (n.ends_with(".yml") || n.ends_with(".yaml"))
                })
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found.into_iter().next()
}

/// 非標準檔名時要加的 -f 參數
fn file_args(dir: &Path) -> Vec<String> {
    match compose_file(dir) {
        Some(f) if !COMPOSE_FILES.iter().any(|c| f.ends_with(c)) => {
            vec!["-f".into(), f.file_name().unwrap_or_default().to_string_lossy().to_string()]
        }
        _ => vec![],
    }
}

pub fn has_project(dir: &Path) -> bool {
    compose_file(dir).is_some() || dir.join("Dockerfile").is_file()
}

/// compose 的 project name：小寫英數字與 -、_（其他字元換成 -）
pub fn project_name(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "rupm".into() } else { s }
}

/// 只有 Dockerfile 時產生的最小 compose
pub fn generated_compose(name: &str) -> String {
    format!(
        "# 由 rupm 產生（原專案只有 Dockerfile）：需要 port / volume / 環境變數請自己補\nservices:\n  {name}:\n    build: .\n    image: rupm/{name}:latest\n"
    )
}

/// compose 檔裡沒有 image / build / extends 的 service（overlay 檔疊在別的 compose 上，不能獨立跑）
pub fn overlay_services(text: &str) -> Vec<String> {
    let mut bad = vec![];
    let mut in_services = false;
    let mut current: Option<(String, bool)> = None;
    let flush = |current: &mut Option<(String, bool)>, bad: &mut Vec<String>| {
        if let Some((name, ok)) = current.take()
            && !ok
        {
            bad.push(name);
        }
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            flush(&mut current, &mut bad);
            in_services = trimmed == "services:";
            continue;
        }
        if !in_services {
            continue;
        }
        if indent == 2 && trimmed.ends_with(':') && !trimmed.contains(' ') {
            flush(&mut current, &mut bad);
            current = Some((trimmed.trim_end_matches(':').to_string(), false));
        } else if indent >= 4
            && let Some((_, ok)) = &mut current
            && (trimmed.starts_with("image:") || trimmed.starts_with("build:") || trimmed.starts_with("extends:"))
        {
            *ok = true;
        }
    }
    flush(&mut current, &mut bad);
    bad
}

/// 確認資料夾是 compose 專案；只有 Dockerfile 就產生 compose.yaml。
/// overlay 檔（service 沒有 image/build）不是獨立專案，直接給清楚錯誤。
pub fn ensure_compose(dir: &Path, name: &str) -> Result<(), String> {
    if let Some(f) = compose_file(dir) {
        let text = fs::read_to_string(&f).unwrap_or_default();
        let bad = overlay_services(&text);
        if !bad.is_empty() {
            return Err(format!(
                "{} 的 service {} 沒有 image 也沒有 build，看起來是疊在別的 compose 檔上的 overlay，不能獨立啟動",
                f.file_name().unwrap_or_default().to_string_lossy(),
                bad.join("、")
            ));
        }
        return Ok(());
    }
    if dir.join("Dockerfile").is_file() {
        fs::write(dir.join("compose.yaml"), generated_compose(&project_name(name))).map_err(|e| e.to_string())?;
        say!("只有 Dockerfile，已產生最小的 compose.yaml（port / volume 請自己補）");
        return Ok(());
    }
    Err(format!("{} 沒有 compose.yaml / docker-compose.yml / Dockerfile，不是 Docker 專案", dir.display()))
}

/// 引擎指令前綴（例如 ["docker", "compose"]）；RUPM_DOCKER_ENGINE 可指定（空白分隔，測試用）
pub fn engine() -> Result<Vec<String>, String> {
    if let Ok(e) = std::env::var("RUPM_DOCKER_ENGINE") {
        let v: Vec<String> = e.split_whitespace().map(String::from).collect();
        if !v.is_empty() {
            return Ok(v);
        }
    }
    for cand in [["docker", "compose"], ["docker-compose", ""], ["podman", "compose"], ["podman-compose", ""]] {
        let args: Vec<&str> = cand.iter().copied().filter(|s| !s.is_empty()).chain(["version"]).collect();
        if Command::new(cand[0]).args(&args[1..]).output().is_ok_and(|o| o.status.success()) {
            return Ok(cand.iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect());
        }
    }
    Err("找不到 Docker Compose（docker compose / docker-compose / podman compose 都沒有）；請先安裝 Docker Desktop 或 podman".into())
}

pub fn compose_args(project: &str, action: &[&str]) -> Vec<String> {
    let mut v = vec!["--project-name".to_string(), project_name(project)];
    v.extend(action.iter().map(|s| s.to_string()));
    v
}

pub fn daemon_hint(eng: &str) -> String {
    if cfg!(target_os = "macos") || cfg!(target_os = "windows") {
        format!("{eng} daemon 沒在跑，請先啟動 Docker Desktop（或 podman machine start）再試")
    } else {
        format!("{eng} daemon 沒在跑，請先啟動它（sudo systemctl start {eng}，或 podman machine start）再試")
    }
}

/// 啟動前預檢：引擎與 daemon 都在才下載/寫 lock，避免裝一半失敗
pub fn precheck() -> Result<(), String> {
    let eng = engine()?;
    if (eng[0] == "docker" || eng[0] == "podman") && !Command::new(&eng[0]).arg("info").output().is_ok_and(|o| o.status.success()) {
        return Err(daemon_hint(&eng[0]));
    }
    Ok(())
}

fn run_compose(dir: &Path, project: &str, action: &[&str]) -> Result<(), String> {
    let eng = engine()?;
    precheck()?;
    let mut args = file_args(dir);
    args.extend(compose_args(project, action));
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    crate::tool_in(Some(dir), &eng[0], &[&eng[1..].iter().map(String::as_str).collect::<Vec<_>>()[..], &a[..]].concat())
}

/// up 之後確認容器真的活著：exited/unhealthy 直接失敗並印 logs 尾巴；
/// starting/created 等一下（RUPM_DOCKER_WAIT_SECS，預設 10 秒）；查不到狀態不擋
fn wait_compose_healthy(dir: &Path, project: &str) -> Result<(), String> {
    let wait: u64 = std::env::var("RUPM_DOCKER_WAIT_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
    if wait >= 2 {
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    for attempt in 0..=wait {
        let states = compose_states(dir, project);
        if states.is_empty() {
            return Ok(());
        }
        if let Some(bad) = states.iter().find(|s| s.starts_with("exited") || s.starts_with("dead") || s.contains("unhealthy")) {
            let logs = compose_logs_tail(dir, project);
            return Err(format!("容器沒有正常啟動（狀態 {bad}）。最近的 logs：\n{logs}"));
        }
        if states.iter().all(|s| s.starts_with("running") || s.starts_with("Up")) {
            return Ok(());
        }
        if attempt < wait {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    say!("注意：等了 {wait} 秒容器還沒完全 running（rupm docker ps {project} 看狀態）");
    Ok(())
}

fn compose_states(dir: &Path, project: &str) -> Vec<String> {
    let Ok(eng) = engine() else { return vec![] };
    let mut args = file_args(dir);
    args.extend(compose_args(project, &["ps", "--format", "json"]));
    let out = Command::new(&eng[0]).args(&eng[1..]).args(&args).current_dir(dir).output();
    let Ok(o) = out else { return vec![] };
    if !o.status.success() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&o.stdout);
    let mut states = vec![];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            let items: Vec<&Value> = v.as_array().map(|a| a.iter().collect()).unwrap_or_else(|| vec![&v]);
            for it in items {
                let st = it["State"].as_str().or_else(|| it["state"].as_str()).unwrap_or("");
                let health = it["Health"].as_str().unwrap_or("");
                states.push(if health.is_empty() { st.to_string() } else { format!("{st} ({health})") });
            }
        }
    }
    states
}

fn compose_logs_tail(dir: &Path, project: &str) -> String {
    let Ok(eng) = engine() else { return String::new() };
    let mut args = file_args(dir);
    args.extend(compose_args(project, &["logs", "--tail", "30"]));
    match Command::new(&eng[0]).args(&eng[1..]).args(&args).current_dir(dir).output() {
        Ok(o) => {
            let t = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
            t.trim().to_string()
        }
        Err(_) => String::new(),
    }
}

/// 單一 image run 之後確認容器還活著（exited 直接失敗並印 logs）
fn wait_image_healthy(name: &str) -> Result<(), String> {
    let wait: u64 = std::env::var("RUPM_DOCKER_WAIT_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
    // 先等一下再查：剛 run 的容器可能還沒來得及結束（busybox 無指令立刻 exited），
    // 立刻查會看到 running 而誤判健康
    if wait >= 2 {
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    for attempt in 0..=wait {
        let Ok(eng) = container_engine() else { return Ok(()) };
        let out = Command::new(&eng)
            .args(["inspect", "-f", "{{.State.Status}}", name])
            .output();
        let Ok(o) = out else { return Ok(()) };
        if !o.status.success() {
            return Ok(());
        }
        let st = String::from_utf8_lossy(&o.stdout).trim().to_string();
        match st.as_str() {
            "" | "running" => return Ok(()),
            "exited" | "dead" => {
                let logs = Command::new(&eng).args(["logs", "--tail", "30", name]).output();
                let tail = logs
                    .map(|o| (String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr)).trim().to_string())
                    .unwrap_or_default();
                return Err(format!("容器 {name} 啟動後就結束了。最近的 logs：\n{tail}"));
            }
            _ if attempt < wait => std::thread::sleep(std::time::Duration::from_secs(1)),
            "restarting" => {
                return Err(format!("容器 {name} 一直重啟（crash loop），請看 rupm docker logs {name}"));
            }
            _ => return Ok(()),
        }
    }
    Ok(())
}

/// .env.example 列出的變數：RUPM_SECRET_<名稱> 有值就用，終端機上詢問，寫進 .env（不覆蓋已有的）
fn prepare_env(dir: &Path) {
    use std::io::{IsTerminal, Write};
    let keys = crate::app::secret_keys(dir);
    if keys.is_empty() {
        return;
    }
    let env_path = dir.join(".env");
    let existing = fs::read_to_string(&env_path).unwrap_or_default();
    let mut add = String::new();
    for k in &keys {
        if existing.lines().any(|l| l.trim_start().starts_with(&format!("{k}="))) {
            continue;
        }
        let value = match std::env::var(format!("RUPM_SECRET_{k}")) {
            Ok(v) if !v.is_empty() => Some(v),
            _ if std::io::stdin().is_terminal() => {
                sayp!("需要環境變數 {k}（直接按 Enter 略過）：");
                let _ = std::io::stdout().flush();
                let mut line = String::new();
                let _ = std::io::stdin().read_line(&mut line);
                Some(line.trim().to_string()).filter(|v| !v.is_empty())
            }
            _ => None,
        };
        match value {
            Some(v) => add.push_str(&format!("{k}={v}\n")),
            None => say!("還沒設定 {k}（寫進 {} 的 .env，或設環境變數 RUPM_SECRET_{k} 再 install）", dir.display()),
        }
    }
    if !add.is_empty() {
        let sep = if existing.is_empty() || existing.ends_with('\n') { "" } else { "\n" };
        if fs::write(&env_path, format!("{existing}{sep}{add}")).is_ok() {
            say!("已寫入 {}", env_path.display());
        }
    }
}

/// 安裝：下載專案資料夾 → 準備 .env → compose up -d --build（--no-sync 只下載）
pub fn install(p: &Value, o: &AppOpts, want: Option<&str>, commit: Option<&str>) -> Result<(), String> {
    let i = &p["install"];
    // --app / rupm.toml 的 [docker] 名稱可以覆蓋套件名稱（資料夾與 project name 跟著它）
    let name_owned;
    let name = match &o.app {
        Some(a) => {
            name_owned = a.clone();
            &name_owned
        }
        None => p["name"].as_str().unwrap_or("docker"),
    };
    let git_url = i["git"].as_str().ok_or("索引資料缺少 git 位址")?;
    let branch = want.unwrap_or(i["branch"].as_str().unwrap_or("main"));
    let path = i["path"].as_str().unwrap_or("");
    if o.sync {
        precheck()?;
    }
    let dir = o.to.clone().unwrap_or_else(|| name.to_string());
    let dest = PathBuf::from(&dir);
    if dest.exists() {
        if has_project(&dest) {
            say!("{} 已經存在，直接使用", dest.display());
        } else {
            return Err(format!("{} 已經存在，而且不是 Docker 專案（用 --to 換一個資料夾）", dest.display()));
        }
    } else {
        say!("下載 {git_url} → {}", dest.display());
        let got = crate::app::fetch_dir(git_url, commit.unwrap_or(branch), path, &dest)?;
        if let Err(e) = ensure_compose(&dest, name) {
            let _ = fs::remove_dir_all(&dest);
            return Err(e);
        }
        crate::lock::record(crate::lock::Locked {
            eco: "docker".into(),
            name: name.to_string(),
            source: "git".into(),
            git: Some(git_url.to_string()),
            rev: Some(branch.to_string()),
            commit: Some(got.clone()),
            subdir: Some(path.to_string()).filter(|s| !s.is_empty()),
            dir: Some(dir.clone()),
            ..Default::default()
        })?;
        say!("已記錄到 rupm.lock：docker:{name} @ {branch}（{}）", &got[..12.min(got.len())]);
    }
    ensure_compose(&dest, name)?;
    prepare_env(&dest);
    if !o.sync {
        say!("已下載到 {}（--no-sync：沒有啟動）\n啟動：rupm docker up {name}", dest.display());
        return Ok(());
    }
    run_compose(&dest, name, &["up", "-d", "--build"])?;
    wait_compose_healthy(&dest, name)?;
    say!("已啟動 {name}（狀態：rupm docker ps {name}；停止：rupm docker down {name}）");
    Ok(())
}

/// 升級：下載新版取代資料夾（保留 .env，舊版留在 .rupm-backup/），重新 up（volume 不受影響）
pub fn upgrade(p: &crate::lock::Locked, commit: &str, o: &AppOpts) -> Result<(), String> {
    let dir = p.dir.clone().unwrap_or_else(|| p.name.clone());
    let dest = PathBuf::from(&dir);
    let git = p.git.as_deref().ok_or("rupm.lock 缺少 git 位址")?;
    let new = dest.with_file_name(format!(".{}.rupm-new", dest.file_name().and_then(|n| n.to_str()).unwrap_or("docker")));
    let _ = fs::remove_dir_all(&new);
    crate::app::fetch_dir(git, commit, p.subdir.as_deref().unwrap_or(""), &new)?;
    ensure_compose(&new, &p.name)?;
    if dest.exists() {
        let old = p.commit.as_deref().map(|c| &c[..12.min(c.len())]).unwrap_or("old");
        let backup = PathBuf::from(".rupm-backup").join(format!("{}-{old}", dest.file_name().and_then(|n| n.to_str()).unwrap_or("docker")));
        let _ = fs::remove_dir_all(&backup);
        fs::create_dir_all(backup.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::rename(&dest, &backup).map_err(|e| format!("備份 {} 失敗：{e}", dest.display()))?;
        fs::rename(&new, &dest).map_err(|e| format!("搬到 {} 失敗：{e}", dest.display()))?;
        if backup.join(".env").exists() && !dest.join(".env").exists() {
            let _ = fs::rename(backup.join(".env"), dest.join(".env"));
        }
        say!("舊版備份在 {}", backup.display());
    } else {
        fs::rename(&new, &dest).map_err(|e| format!("搬到 {} 失敗：{e}", dest.display()))?;
    }
    prepare_env(&dest);
    if !o.sync {
        say!("已下載新版到 {}（--no-sync：沒有啟動）", dest.display());
        return Ok(());
    }
    run_compose(&dest, &p.name, &["up", "-d", "--build"])?;
    wait_compose_healthy(&dest, &p.name)?;
    say!("已升級並重新啟動 {}", p.name);
    Ok(())
}

/// 容器引擎（docker / podman 本體，不是 compose）：RUPM_DOCKER_ENGINE 指定時用它的第一個字
fn container_engine() -> Result<String, String> {
    if let Ok(e) = std::env::var("RUPM_DOCKER_ENGINE") {
        if let Some(first) = e.split_whitespace().next() {
            return Ok(first.to_string());
        }
    }
    for cand in ["docker", "podman"] {
        if Command::new(cand).arg("--version").output().is_ok_and(|o| o.status.success()) {
            return Ok(cand.to_string());
        }
    }
    Err("找不到 docker / podman，請先安裝 Docker Desktop 或 podman".into())
}

fn run_container(args: &[&str]) -> Result<(), String> {
    let eng = container_engine()?;
    if (eng == "docker" || eng == "podman") && !Command::new(&eng).arg("info").output().is_ok_and(|o| o.status.success()) {
        return Err(daemon_hint(&eng));
    }
    crate::tool_in(None, &eng, args)
}

/// image 名稱 → 容器名稱（取最後一段、去掉 tag）
pub fn image_container_name(image: &str) -> String {
    let last = image.rsplit('/').next().unwrap_or(image);
    project_name(last.split(':').next().unwrap_or(last))
}

/// 安裝單一 image：pull 後 run -d（--app 換容器名稱、--port 8080:80 可重複、--no-sync 只 pull）
pub fn install_image(image: &str, tag: Option<&str>, o: &AppOpts) -> Result<(), String> {
    if image.is_empty() {
        return Err("用法：rupm install docker:image:<image>[@tag]（例如 docker:image:nginx@1.27）".into());
    }
    let reference = match tag {
        Some(t) if !image.contains(':') => format!("{image}:{t}"),
        _ => image.to_string(),
    };
    let name = o.app.clone().unwrap_or_else(|| image_container_name(image));
    // --env 只給名稱（不含 =）：值從目前環境帶入，不寫進 rupm.toml/lock（密碼用這個）
    for e in &o.envs {
        if !e.contains('=') && std::env::var(e).is_err() {
            say!("注意：--env {e} 只給了名稱，但目前環境沒有 {e}，容器裡會是空的（先 export {e}=…）");
        }
    }
    run_container(&["pull", &reference])?;
    crate::lock::record(crate::lock::Locked {
        eco: "docker".into(),
        name: name.clone(),
        source: "image".into(),
        reference: Some(reference.clone()),
        rev: tag.map(String::from),
        ports: if o.ports.is_empty() { None } else { Some(o.ports.clone()) },
        volumes: if o.volumes.is_empty() { None } else { Some(o.volumes.clone()) },
        envs: if o.envs.is_empty() { None } else { Some(o.envs.clone()) },
        ..Default::default()
    })?;
    say!("已記錄到 rupm.lock：docker:{name}（image {reference}）");
    if !o.sync {
        say!("已拉取 {reference}（--no-sync：沒有啟動）\n啟動：rupm docker up {name}");
        return Ok(());
    }
    start_image(&name, &reference, &o.ports, &o.volumes, &o.envs)?;
    say!("已啟動 {name}（狀態：rupm docker ps {name}；停止：rupm docker down {name}）");
    Ok(())
}

fn start_image(name: &str, reference: &str, ports: &[String], volumes: &[String], envs: &[String]) -> Result<(), String> {
    // 同名舊容器先移除（重裝/升級）
    let _ = run_container(&["rm", "-f", name]);
    let mut args: Vec<&str> = vec!["run", "-d", "--name", name, "--restart", "unless-stopped"];
    for p in ports {
        args.extend(["-p", p.as_str()]);
    }
    for v in volumes {
        args.extend(["-v", v.as_str()]);
    }
    for e in envs {
        args.extend(["-e", e.as_str()]);
    }
    args.push(reference);
    run_container(&args)?;
    wait_image_healthy(name)
}

/// 升級 image 容器：pull 新版後重建；port 對應沿用 lock 記錄的，
/// 這次有給 --port 就改用新的並寫回 lock
pub fn upgrade_image(p: &crate::lock::Locked, o: &AppOpts) -> Result<(), String> {
    let reference = p.reference.clone().ok_or("rupm.lock 缺少 image reference")?;
    run_container(&["pull", &reference])?;
    let ports = if o.ports.is_empty() { p.ports.clone().unwrap_or_default() } else { o.ports.clone() };
    let volumes = if o.volumes.is_empty() { p.volumes.clone().unwrap_or_default() } else { o.volumes.clone() };
    let envs = if o.envs.is_empty() { p.envs.clone().unwrap_or_default() } else { o.envs.clone() };
    if !o.ports.is_empty() || !o.volumes.is_empty() || !o.envs.is_empty() {
        let mut rec = p.clone();
        rec.ports = Some(ports.clone());
        rec.volumes = Some(volumes.clone());
        rec.envs = Some(envs.clone());
        crate::lock::record(rec)?;
    }
    if o.sync {
        start_image(&p.name, &reference, &ports, &volumes, &envs)?;
    }
    say!("已升級 {}（{reference}）", p.name);
    Ok(())
}

fn lock_entry(name: &str) -> Option<crate::lock::Locked> {
    crate::lock::Lock::load().ok().flatten().and_then(|l| l.get("docker", name).cloned())
}

/// 名稱 → (資料夾, project name)：先查 rupm.lock，沒有就用 ./<名稱>
fn resolve(name: Option<&str>) -> Result<(PathBuf, String), String> {
    match name {
        Some(n) => {
            let dir = crate::lock::Lock::load()?
                .and_then(|l| l.get("docker", n).and_then(|p| p.dir.clone()))
                .unwrap_or_else(|| n.to_string());
            Ok((PathBuf::from(dir), n.to_string()))
        }
        None => {
            let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
            let base = cwd.file_name().and_then(|s| s.to_str()).unwrap_or("rupm").to_string();
            Ok((cwd, base))
        }
    }
}

/// rupm docker up|down|ps|logs|restart|pull [名稱] [其他參數...]
pub fn lifecycle(action: &str, name: Option<&str>, extra: &[String]) -> Result<(), String> {
    // 單一 image 容器（lock source = image）：用容器指令，不是 compose
    if let Some(n) = name
        && let Some(p) = lock_entry(n)
        && p.source == "image"
    {
        let reference = p.reference.clone().unwrap_or_default();
        return match action {
            "up" => start_image(
                n,
                &reference,
                &p.ports.clone().unwrap_or_default(),
                &p.volumes.clone().unwrap_or_default(),
                &p.envs.clone().unwrap_or_default(),
            ),
            "down" => run_container(&["stop", n]),
            "ps" => run_container(&["ps", "-a", "--filter", &format!("name=^/{n}$")]),
            "logs" => run_container(&[&["logs", "--tail", "100", n][..], &extra.iter().map(String::as_str).collect::<Vec<_>>()[..]].concat()),
            "restart" => run_container(&["restart", n]),
            "pull" => upgrade_image(&p, &AppOpts { sync: true, ..Default::default() }),
            "exec" => {
                if extra.is_empty() {
                    return Err(format!("用法：rupm docker exec {n} <指令...>（例如 rupm docker exec {n} sh）"));
                }
                run_container(&[&["exec", "-it", n][..], &extra.iter().map(String::as_str).collect::<Vec<_>>()[..]].concat())
            }
            "inspect" => run_container(&["inspect", n]),
            other => Err(format!("rupm docker 的動作只能是 up、down、ps、logs、restart、pull、exec、inspect（收到 {other}）")),
        };
    }
    if name.is_none() && action == "ps" {
        let dockers: Vec<_> = crate::lock::Lock::load().ok().flatten().map(|l| l.packages.into_iter().filter(|p| p.eco == "docker").collect()).unwrap_or_default();
        if !dockers.is_empty() {
            for p in &dockers {
                let dir = p.dir.clone().unwrap_or_else(|| p.name.clone());
                say!("docker:{} {}", p.name, status(&p.name, Path::new(&dir)));
            }
            return Ok(());
        }
    }
    let (dir, project) = resolve(name)?;
    if !dir.is_dir() {
        return Err(format!("{} 不存在（先 rupm install docker:{}）", dir.display(), project));
    }
    ensure_compose(&dir, &project)?;
    if action == "exec" {
        // compose 要指定 service：rupm docker exec <名稱> <service> <指令...>
        let Some((service, cmd)) = extra.split_first() else {
            return Err(format!("用法：rupm docker exec {project} <service> <指令...>（service 名稱看 compose 檔）"));
        };
        if cmd.is_empty() {
            return Err(format!("用法：rupm docker exec {project} {service} <指令...>（例如 sh）"));
        }
        let mut a: Vec<&str> = vec!["exec", service.as_str()];
        a.extend(cmd.iter().map(String::as_str));
        return run_compose(&dir, &project, &a);
    }
    if action == "inspect" {
        return run_compose(&dir, &project, &["ps", "--format", "json"]);
    }
    let mut args: Vec<&str> = match action {
        "up" => vec!["up", "-d", "--build"],
        "down" => vec!["down"],
        "ps" => vec!["ps"],
        "logs" => vec!["logs", "--tail", "100"],
        "restart" => vec!["restart"],
        "pull" => vec!["pull"],
        other => return Err(format!("rupm docker 的動作只能是 up、down、ps、logs、restart、pull、exec、inspect（收到 {other}）")),
    };
    args.extend(extra.iter().map(String::as_str));
    run_compose(&dir, &project, &args)?;
    if action == "up" || action == "restart" {
        wait_compose_healthy(&dir, &project)?;
    }
    Ok(())
}

/// 移除：compose down（資料夾與 volume 保留）；--purge 連 volume 與資料夾一起刪
pub fn remove(name: &str, o: &AppOpts) -> Result<(), String> {
    if let Some(p) = lock_entry(name)
        && p.source == "image"
    {
        let mut args = vec!["rm", "-f"];
        if o.purge {
            args.push("-v");
        }
        args.push(name);
        if let Err(e) = run_container(&args) {
            esay!("移除容器失敗（繼續移除）：{e}");
        }
        if o.purge
            && let Some(r) = &p.reference
        {
            let _ = run_container(&["rmi", r]);
        }
        say!("已移除容器 {name}{}", if o.purge { " 與 image" } else { "" });
        return Ok(());
    }
    let (dir, project) = resolve(Some(name))?;
    if dir.is_dir() && has_project(&dir) {
        ensure_compose(&dir, &project)?;
        let mut args = vec!["down"];
        if o.purge {
            args.push("--volumes");
        }
        // 引擎不在或容器沒在跑都不要擋住移除，但要誠實說沒停成功
        if let Err(e) = run_compose(&dir, &project, &args) {
            esay!("警告：compose down 失敗，容器可能還在跑：{e}");
            say!("{name} 沒有停止成功（資料夾 {} 保留；daemon 啟動後跑 rupm docker down {name}）", dir.display());
            return Ok(());
        }
    }
    if o.purge && dir.is_dir() {
        fs::remove_dir_all(&dir).map_err(|e| format!("刪除 {} 失敗：{e}", dir.display()))?;
        say!("已刪除 {} 與它的 volume", dir.display());
    } else {
        say!("已停止 {name}（資料夾 {} 與 volume 保留；連資料一起刪：--purge）", dir.display());
    }
    Ok(())
}

/// doctor 用：docker/podman daemon 是否在跑（找不到引擎回 None）
pub fn daemon_ok() -> Option<bool> {
    let eng = container_engine().ok()?;
    Some(Command::new(&eng).arg("info").output().is_ok_and(|o| o.status.success()))
}

/// rupm list 用：容器狀態摘要（引擎不在或查不到就標示，不失敗）
pub fn status(name: &str, dir: &Path) -> String {
    if let Some(p) = lock_entry(name)
        && p.source == "image"
    {
        let Ok(eng) = container_engine() else {
            return "（找不到 docker / podman）".into();
        };
        let out = Command::new(&eng)
            .args(["ps", "-a", "--filter", &format!("name=^/{name}$"), "--format", "{{.Image}}\t{{.Status}}\t{{.Ports}}"])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if s.is_empty() {
                    "（沒有容器）".into()
                } else {
                    let parts: Vec<&str> = s.split('\t').collect();
                    let mut label = parts.get(1).copied().unwrap_or("").to_string();
                    if let Some(img) = parts.first().filter(|i| !i.is_empty()) {
                        label = format!("{img}，{label}");
                    }
                    if let Some(ports) = parts.get(2).filter(|p| !p.is_empty()) {
                        label = format!("{label}，{ports}");
                    }
                    format!("（{label}）")
                }
            }
            _ => "（狀態未知）".into(),
        };
    }
    let Ok(eng) = engine() else {
        return "（找不到 Docker Compose）".into();
    };
    if !dir.is_dir() {
        return "（資料夾不在了）".into();
    }
    let mut args = file_args(dir);
    args.extend(compose_args(name, &["ps", "--format", "json"]));
    let out = Command::new(&eng[0]).args(&eng[1..]).args(&args).current_dir(dir).output();
    match out {
        Ok(o) if o.status.success() => {
            let text = String::from_utf8_lossy(&o.stdout);
            // compose v2 每行一個 JSON；podman 可能是陣列
            let mut total = 0;
            let mut running = 0;
            let mut unhealthy = 0;
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                if let Ok(v) = serde_json::from_str::<Value>(line) {
                    let items: Vec<&Value> = v.as_array().map(|a| a.iter().collect()).unwrap_or_else(|| vec![&v]);
                    for it in items {
                        total += 1;
                        let st = it["State"].as_str().or_else(|| it["state"].as_str()).unwrap_or("");
                        if st.starts_with("running") || st.starts_with("Up") {
                            running += 1;
                        }
                        if it["Health"].as_str() == Some("unhealthy") || st.contains("unhealthy") {
                            unhealthy += 1;
                        }
                    }
                }
            }
            if total == 0 {
                "（沒有容器）".into()
            } else if unhealthy > 0 {
                format!("（容器 {running}/{total} 執行中，{unhealthy} 個 unhealthy）")
            } else {
                format!("（容器 {running}/{total} 執行中）")
            }
        }
        _ => "（狀態未知）".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_compose_and_dockerfile() {
        let dir = std::env::temp_dir().join(format!("rupm-docker-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(!has_project(&dir));
        fs::write(dir.join("Dockerfile"), "FROM busybox\n").unwrap();
        assert!(has_project(&dir));
        ensure_compose(&dir, "My App").unwrap();
        let text = fs::read_to_string(dir.join("compose.yaml")).unwrap();
        assert!(text.contains("my-app:"));
        assert!(text.contains("image: rupm/my-app:latest"));
        // 已有 compose 就不覆蓋
        ensure_compose(&dir, "other").unwrap();
        assert_eq!(fs::read_to_string(dir.join("compose.yaml")).unwrap(), text);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn overlay_detection() {
        let overlay = "services:\n  rucloud:\n    volumes:\n      - ./x.toml:/etc/x.toml:ro\n    healthcheck:\n      test: [\"CMD\", \"true\"]\n";
        assert_eq!(overlay_services(overlay), ["rucloud"]);
        let normal = "services:\n  web:\n    image: nginx\n  app:\n    build: .\nvolumes:\n  data:\n";
        assert!(overlay_services(normal).is_empty());
        let mixed = "services:\n  web:\n    image: nginx\n  side:\n    command: sleep 1\n";
        assert_eq!(overlay_services(mixed), ["side"]);
    }

    #[test]
    fn project_names_and_args() {
        assert_eq!(project_name("RuSearch"), "rusearch");
        assert_eq!(project_name("my.app_v2"), "my-app_v2");
        assert_eq!(compose_args("My App", &["up", "-d"]), ["--project-name", "my-app", "up", "-d"]);
    }
}
