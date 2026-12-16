//! rupm run：在專案的環境裡執行（像 uv run、npm run、cargo run）。
//!
//!   rupm run                     列出可以執行的（rupm.toml 的 [scripts]、lean_exe、package.json 的 scripts）；
//!                                沒有 [scripts] 而且只有一個 lean_exe 時直接執行它（像 cargo run）
//!   rupm run <名稱> [參數...]    依序找：rupm.toml 的 [scripts] → lakefile 的 lean_exe（lake exe）→
//!                                package.json 的 scripts（npm run）→ 檔案（.lean、.py、.js…）→ 指令
//!   rupm run --no-sync <名稱>    不先 rupm sync（rupm 自己的選項要放在名稱前面，後面的都交給程式）
//!
//! 執行前：有 rupm.toml 而且它或 rupm.lock 在上次 sync 之後改過，就先 rupm sync（跟 uv run 一樣）。
//! PATH 前面加上專案的 node_modules/.bin、.venv/bin、.lake/build/bin；有 .venv 就設 VIRTUAL_ENV。
//! 結束碼照程式的。
use std::path::{Path, PathBuf};
use std::process::Command;

/// rupm.toml 的 [scripts]：名稱 → 指令（照檔案裡的順序）
pub fn scripts(text: &str) -> Result<Vec<(String, String)>, String> {
    let t: toml::Table = text.parse().map_err(|e| format!("{} 格式錯誤：{e}", crate::sync::FILE))?;
    let Some(s) = t.get("scripts") else { return Ok(vec![]) };
    let s = s.as_table().ok_or_else(|| format!("{}：[scripts] 要是一個 table", crate::sync::FILE))?;
    s.iter()
        .map(|(k, v)| match v.as_str() {
            Some(c) => Ok((k.clone(), c.to_string())),
            None => Err(format!("{}：[scripts] 的 {k} 要寫成指令字串", crate::sync::FILE)),
        })
        .collect()
}

fn lean_exes() -> Vec<String> {
    if let Some(t) = crate::read("lakefile.toml") {
        return crate::manifest::lakefile_toml_exes(&t);
    }
    crate::read("lakefile.lean").map(|t| crate::manifest::lakefile_lean_exes(&t)).unwrap_or_default()
}

fn npm_scripts() -> Vec<String> {
    crate::read("package.json")
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["scripts"].as_object().map(|o| o.keys().cloned().collect()))
        .unwrap_or_default()
}

/// 要執行什麼
#[derive(Debug, PartialEq)]
pub enum Target {
    Script(String),
    LeanExe(String),
    Npm(String),
    File(String, Vec<String>),
    Command(String),
}

/// 名稱 → 要執行什麼（依序：[scripts]、lean_exe、npm scripts、檔案、指令）
pub fn resolve(name: &str, scripts: &[(String, String)], exes: &[String], npm: &[String], lakefile: bool) -> Target {
    if let Some((_, s)) = scripts.iter().find(|(n, _)| n == name) {
        return Target::Script(s.clone());
    }
    if exes.iter().any(|e| e == name) {
        return Target::LeanExe(name.to_string());
    }
    if npm.iter().any(|e| e == name) {
        return Target::Npm(name.to_string());
    }
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let prog: Option<Vec<&str>> = match ext.as_str() {
        "lean" if lakefile => Some(vec!["lake", "env", "lean", "--run"]),
        "lean" => Some(vec!["lean", "--run"]),
        "py" => Some(vec![if cfg!(windows) { "python" } else { "python3" }]),
        "js" | "mjs" | "cjs" => Some(vec!["node"]),
        "ts" | "mts" => Some(vec!["npx", "--yes", "tsx"]),
        "sh" => Some(vec!["sh"]),
        _ => None,
    };
    match prog {
        Some(p) if Path::new(name).is_file() => Target::File(name.to_string(), p.iter().map(|s| s.to_string()).collect()),
        _ => Target::Command(name.to_string()),
    }
}

/// 專案的執行檔資料夾（存在的才加）
fn extra_path() -> Vec<PathBuf> {
    let venv_bin = if cfg!(windows) { ".venv/Scripts" } else { ".venv/bin" };
    ["node_modules/.bin", venv_bin, ".lake/build/bin"]
        .iter()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .filter_map(|p| p.canonicalize().ok())
        .collect()
}

/// 上次 sync 的記號：$RUPM_HOME/run-stamps/<專案路徑的雜湊>（不在專案裡留檔案）
fn stamp() -> Option<PathBuf> {
    let dir = std::env::current_dir().ok()?.canonicalize().ok()?;
    let mut h: u64 = 0xcbf29ce484222325;
    for b in dir.to_string_lossy().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    Some(crate::publish::rupm_home()?.join("run-stamps").join(format!("{h:016x}")))
}

fn mtime(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// rupm.toml 或 rupm.lock 在上次 sync 之後改過（或從沒 sync 過）
fn needs_sync(stamp: &Path) -> bool {
    let Some(s) = mtime(stamp) else { return true };
    [crate::sync::FILE, "rupm.lock"].iter().filter_map(|f| mtime(Path::new(f))).any(|m| m > s)
}

fn auto_sync() -> Result<(), String> {
    if !Path::new(crate::sync::FILE).exists() {
        return Ok(());
    }
    let Some(st) = stamp() else { return Ok(()) };
    if !needs_sync(&st) {
        return Ok(());
    }
    let deps = crate::read(crate::sync::FILE).map(|t| crate::sync::parse(&t)).transpose()?.unwrap_or_default();
    if deps.is_empty() {
        return Ok(()); // 只有 [scripts]：沒有要裝的
    }
    say!("\x1b[2m{} 改過，先 rupm sync（不要的話：rupm run --no-sync …）\x1b[0m", crate::sync::FILE);
    crate::sync::sync(&crate::app::AppOpts { sync: true, ..Default::default() }, false)?;
    if let Some(d) = st.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&st, "");
    Ok(())
}

fn list(scripts: &[(String, String)], exes: &[String], npm: &[String]) {
    if scripts.is_empty() && exes.is_empty() && npm.is_empty() {
        say!("用法：rupm run <指令或檔案> [參數...]\n這裡沒有可以直接執行的名稱：可以在 rupm.toml 加 [scripts]，例如\n  [scripts]\n  test = \"lake build && lake test\"");
        return;
    }
    if !scripts.is_empty() {
        say!("rupm.toml 的 [scripts]：");
        let w = scripts.iter().map(|(n, _)| n.chars().count()).max().unwrap_or(0);
        for (n, c) in scripts {
            say!("  {n:<w$}  {c}");
        }
    }
    if !exes.is_empty() {
        say!("lean_exe（lake exe）：{}", exes.join("、"));
    }
    if !npm.is_empty() {
        say!("package.json 的 scripts（npm run）：{}", npm.join("、"));
    }
}

/// rupm run 的進入點：回傳程式的結束碼
pub fn run(args: &[String]) -> Result<i32, String> {
    let mut sync = true;
    let mut i = 0;
    while i < args.len() && args[i].starts_with("--") {
        match args[i].as_str() {
            "--no-sync" => sync = false,
            "--" => {
                i += 1;
                break;
            }
            f => return Err(format!("rupm run 不認得的選項 {f}（rupm 的選項要放在名稱前面，名稱後面的都交給程式）")),
        }
        i += 1;
    }
    let rest = &args[i..];
    let scripts = crate::read(crate::sync::FILE).map(|t| scripts(&t)).transpose()?.unwrap_or_default();
    let exes = lean_exes();
    let npm = npm_scripts();
    let (name, extra): (String, &[String]) = match rest.split_first() {
        Some((n, e)) => (n.clone(), e),
        // 沒有 [scripts]、只有一個 lean_exe：直接執行它（像 cargo run）
        None if scripts.is_empty() && exes.len() == 1 => (exes[0].clone(), &[]),
        None => {
            list(&scripts, &exes, &npm);
            return Ok(0);
        }
    };
    if sync {
        auto_sync()?;
    }
    let lakefile = Path::new("lakefile.toml").exists() || Path::new("lakefile.lean").exists();
    let target = resolve(&name, &scripts, &exes, &npm, lakefile);
    let mut cmd = match &target {
        Target::Script(s) => {
            say!("\x1b[2m→ {s}\x1b[0m");
            if cfg!(windows) {
                let mut c = Command::new("cmd");
                c.arg("/C").arg(s).args(extra);
                c
            } else {
                // 多的參數接在指令後面（"$@" 保留空白與引號）
                let mut c = Command::new("sh");
                c.arg("-c").arg(format!("{s} \"$@\"")).arg("rupm-run").args(extra);
                c
            }
        }
        Target::LeanExe(e) => {
            crate::leantc::check_before_lake(Path::new("."))?;
            let mut c = Command::new("lake");
            c.args(["exe", e.as_str()]).args(extra);
            c
        }
        Target::Npm(s) => {
            let mut c = Command::new("npm");
            c.args(["run", s.as_str(), "--"]).args(extra);
            c
        }
        Target::File(f, prog) => {
            if prog[0] == "lake" {
                crate::leantc::check_before_lake(Path::new("."))?;
            }
            let mut c = Command::new(&prog[0]);
            c.args(&prog[1..]).arg(f).args(extra);
            c
        }
        Target::Command(c) => {
            let mut x = Command::new(c);
            x.args(extra);
            x
        }
    };
    let add = extra_path();
    if !add.is_empty() {
        let old = std::env::var_os("PATH").unwrap_or_default();
        let all = add.iter().cloned().chain(std::env::split_paths(&old));
        if let Ok(p) = std::env::join_paths(all) {
            cmd.env("PATH", p);
        }
    }
    if let Ok(v) = Path::new(".venv").canonicalize() {
        cmd.env("VIRTUAL_ENV", v);
    }
    let prog = cmd.get_program().to_string_lossy().to_string();
    match cmd.status() {
        Ok(st) => Ok(st.code().unwrap_or(1)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match target {
            Target::Command(_) => Err(format!("找不到 {name}：不是 rupm.toml 的 [scripts]、lean_exe、package.json 的 scripts、檔案，也不是指令（rupm run 列出可以執行的）")),
            _ => Err(format!("找不到 {prog}，請先安裝它（rupm setup）")),
        },
        Err(e) => Err(format!("執行 {prog} 失敗：{e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_order() {
        let s = scripts("[lean]\nbatteries = \"*\"\n[scripts]\ntest = \"lake build && lake test\"\nhello = \"echo hi\"\n").unwrap();
        assert_eq!(s, vec![("test".to_string(), "lake build && lake test".to_string()), ("hello".to_string(), "echo hi".to_string())]);
        assert!(scripts("[scripts]\nx = 1\n").is_err());
        let exes = vec!["hello".to_string(), "gpt".to_string()];
        let npm = vec!["dev".to_string(), "gpt".to_string()];
        // [scripts] 優先於同名的 lean_exe；lean_exe 優先於 npm
        assert_eq!(resolve("hello", &s, &exes, &npm, true), Target::Script("echo hi".into()));
        assert_eq!(resolve("gpt", &s, &exes, &npm, true), Target::LeanExe("gpt".into()));
        assert_eq!(resolve("dev", &s, &exes, &npm, true), Target::Npm("dev".into()));
        // 不存在的檔案當指令
        assert_eq!(resolve("nope.py", &s, &exes, &npm, true), Target::Command("nope.py".into()));
        assert_eq!(resolve("ls", &s, &exes, &npm, true), Target::Command("ls".into()));
        let f = std::env::temp_dir().join(format!("rupm-run-{}.lean", std::process::id()));
        std::fs::write(&f, "def main : IO Unit := pure ()\n").unwrap();
        let fs = f.to_string_lossy().to_string();
        assert_eq!(resolve(&fs, &s, &exes, &npm, true), Target::File(fs.clone(), vec!["lake".into(), "env".into(), "lean".into(), "--run".into()]));
        assert_eq!(resolve(&fs, &s, &exes, &npm, false), Target::File(fs.clone(), vec!["lean".into(), "--run".into()]));
        let _ = std::fs::remove_file(&f);
    }
}
