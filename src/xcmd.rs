//! rupm x <套件> [程式] [參數...]：不安裝、直接執行套件裡的程式（像 uvx、npx）。不改專案、不寫 rupm.lock。
//!
//!   rupm x lean:leanai leanrepl    Lean：clone 到 rupm 的快取並只建置要用的 lean_exe（建置過就直接用，
//!                                  toolchain 照 2.11 盡量用本機的），執行 .lake/build/bin 裡的程式
//!   rupm x npm:cowsay hello        npx --yes cowsay hello
//!   rupm x pip:ruff check .        有 uvx 就交給 uvx，否則用快取的 venv（$RUPM_HOME/x/pip/<套件>）
//!   rupm x rust:ripgrep rg foo     cargo install --root $RUPM_HOME/x/rust/<套件>（裝過就直接用）
//!
//! 套件有多個程式時：--bin <程式> 指定，或把程式名稱寫在套件後面（Lean、Rust 會先看第一個參數是不是程式名稱）；
//! 都沒有就用唯一的那個，或跟套件同名的。rupm 的選項（--bin）要放在套件前面。
use std::path::PathBuf;
use std::process::Command;

/// 套件有好幾個程式時挑哪一個：--bin 指定的 > 第一個參數剛好是程式名稱 > 唯一的 > 跟套件同名的
/// 回傳 (程式, 第一個參數是不是被當成程式名稱用掉了)
pub fn choose_exe(pkg: &str, all: &[String], bin: Option<&str>, first_arg: Option<&str>) -> Result<(String, bool), String> {
    if let Some(b) = bin {
        return if all.iter().any(|e| e == b) { Ok((b.to_string(), false)) } else { Err(format!("{pkg} 沒有程式 {b}（可用：{}）", all.join("、"))) };
    }
    if let Some(a) = first_arg.filter(|a| all.iter().any(|e| e == a)) {
        if all.len() > 1 {
            return Ok((a.to_string(), true));
        }
    }
    if all.len() == 1 {
        return Ok((all[0].clone(), false));
    }
    let short = pkg.rsplit('/').next().unwrap_or(pkg);
    if let Some(e) = all.iter().find(|e| e.eq_ignore_ascii_case(short)) {
        return Ok((e.clone(), false));
    }
    Err(format!("{pkg} 有好幾個程式：{}；用 rupm x {pkg} <程式> 或 --bin <程式> 指定", all.join("、")))
}

fn cache(eco: &str, name: &str) -> Result<PathBuf, String> {
    let home = crate::publish::rupm_home().ok_or("找不到 rupm 的資料夾（HOME 沒有設定）")?;
    Ok(home.join("x").join(eco).join(name.replace(['/', '@', ':'], "-")))
}

fn has(prog: &str) -> bool {
    let p = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&p).any(|d| d.join(prog).is_file() || d.join(format!("{prog}.exe")).is_file())
}

fn status(mut c: Command) -> Result<i32, String> {
    let prog = c.get_program().to_string_lossy().to_string();
    match c.status() {
        Ok(st) => Ok(st.code().unwrap_or(1)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!("找不到 {prog}，請先安裝它（rupm setup）")),
        Err(e) => Err(format!("執行 {prog} 失敗：{e}")),
    }
}

fn quiet(prog: &str, args: &[&str]) -> Result<(), String> {
    say!("\x1b[2m→ {prog} {}\x1b[0m", args.join(" "));
    let st = Command::new(prog).args(args).status().map_err(|e| format!("執行 {prog} 失敗：{e}"))?;
    if st.success() { Ok(()) } else { Err(format!("{prog} 結束碼 {}", st.code().unwrap_or(-1))) }
}

fn lean(spec: &crate::Spec, bin: Option<&str>, args: &[String]) -> Result<i32, String> {
    let p = crate::fetch_pkg(spec)?;
    let first = args.first().map(String::as_str);
    let used = std::cell::Cell::new(false);
    let choose = |name: &str, all: &[String]| -> Result<Vec<String>, String> {
        let (e, u) = choose_exe(name, all, bin, first)?;
        used.set(u);
        Ok(vec![e])
    };
    let b = crate::leanbin::build(&p, spec.version.as_deref(), &choose)?;
    let exe = crate::leanbin::exe_file(&b.bin_src, &b.exes[0]);
    let rest = if used.get() { &args[1..] } else { args };
    let mut c = Command::new(&exe);
    c.args(rest);
    status(c)
}

fn npm(spec: &crate::Spec, bin: Option<&str>, args: &[String]) -> Result<i32, String> {
    let pkg = match &spec.version {
        Some(v) => format!("{}@{v}", spec.name),
        None => spec.name.clone(),
    };
    let mut c = Command::new("npx");
    c.arg("--yes");
    match bin {
        Some(b) => c.args(["--package", &pkg, b]),
        None => c.arg(&pkg),
    };
    c.args(args);
    status(c)
}

fn pip(spec: &crate::Spec, bin: Option<&str>, args: &[String]) -> Result<i32, String> {
    let req = match &spec.version {
        Some(v) if v.starts_with(|c: char| c.is_ascii_digit()) => format!("{}=={v}", spec.name),
        Some(v) => format!("{}{v}", spec.name),
        None => spec.name.clone(),
    };
    let prog = bin.unwrap_or(&spec.name).to_string();
    if has("uvx") {
        let mut c = Command::new("uvx");
        c.args(["--from", &req, &prog]).args(args);
        return status(c);
    }
    // 沒有 uvx：快取的 venv
    let dir = cache("pip", &req)?;
    let vbin = dir.join(if cfg!(windows) { "Scripts" } else { "bin" });
    if !vbin.join(&prog).is_file() && !vbin.join(format!("{prog}.exe")).is_file() {
        let py = crate::python();
        let d = dir.to_string_lossy().to_string();
        quiet(&py, &["-m", "venv", &d])?;
        let pipx = vbin.join("pip").to_string_lossy().to_string();
        quiet(&pipx, &["install", "-q", "--disable-pip-version-check", &req])?;
    }
    let mut c = Command::new(vbin.join(&prog));
    c.args(args);
    status(c)
}

fn rust(spec: &crate::Spec, bin: Option<&str>, args: &[String]) -> Result<i32, String> {
    let dir = cache("rust", &format!("{}{}", spec.name, spec.version.as_deref().map(|v| format!("@{v}")).unwrap_or_default()))?;
    let bdir = dir.join("bin");
    let installed = || -> Vec<String> {
        std::fs::read_dir(&bdir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().trim_end_matches(".exe").to_string()).collect()
    };
    if installed().is_empty() {
        let d = dir.to_string_lossy().to_string();
        let mut a = vec!["install", "--quiet", "--root", d.as_str(), spec.name.as_str()];
        if let Some(v) = &spec.version {
            a.extend(["--version", v.as_str()]);
        }
        quiet("cargo", &a)?;
    }
    let all = installed();
    let (exe, used) = choose_exe(&spec.name, &all, bin, args.first().map(String::as_str))?;
    let rest = if used { &args[1..] } else { args };
    let path = bdir.join(&exe);
    let path = if path.is_file() { path } else { bdir.join(format!("{exe}.exe")) };
    let mut c = Command::new(path);
    c.args(rest);
    status(c)
}

/// rupm x 的進入點：回傳程式的結束碼
pub fn x(args: &[String]) -> Result<i32, String> {
    let mut bin: Option<String> = None;
    let mut i = 0;
    while i < args.len() && args[i].starts_with("--") {
        match args[i].as_str() {
            "--bin" => {
                bin = Some(args.get(i + 1).ok_or("--bin 後面要接程式名稱")?.clone());
                i += 1;
            }
            "--" => {
                i += 1;
                break;
            }
            f => return Err(format!("rupm x 不認得的選項 {f}（rupm 的選項要放在套件前面，套件後面的都交給程式）")),
        }
        i += 1;
    }
    let Some((s, rest)) = args[i..].split_first() else {
        return Err("用法：rupm x <語言:套件>[@版本] [程式] [參數...]（例：rupm x lean:leanai leanrepl、rupm x npm:cowsay hi）".into());
    };
    let spec = crate::parse_spec(s)?;
    if spec.github.is_some() || spec.app.is_some() {
        return Err(format!("rupm x 目前只支援索引或官方 registry 的套件（收到 {s}）"));
    }
    let bin = bin.as_deref();
    match spec.eco.as_str() {
        "lean" => lean(&spec, bin, rest),
        "npm" => npm(&spec, bin, rest),
        "pip" => pip(&spec, bin, rest),
        "rust" => rust(&spec, bin, rest),
        e => Err(format!("rupm x 支援 lean、npm、pip、rust（收到 {e}）")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choose() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let all = v(&["leanrepl", "colabapp", "leanai"]);
        assert_eq!(choose_exe("leanai", &all, Some("colabapp"), None).unwrap(), ("colabapp".into(), false));
        assert!(choose_exe("leanai", &all, Some("nope"), None).is_err());
        // 第一個參數是程式名稱：用掉它
        assert_eq!(choose_exe("leanai", &all, None, Some("leanrepl")).unwrap(), ("leanrepl".into(), true));
        // 否則跟套件同名的
        assert_eq!(choose_exe("leanai", &all, None, Some("--help")).unwrap(), ("leanai".into(), false));
        // 只有一個：就是它（第一個參數就算同名也不用掉，留給程式）
        assert_eq!(choose_exe("rg", &v(&["rg"]), None, Some("rg")).unwrap(), ("rg".into(), false));
        // 好幾個又沒有同名的：報錯並列出
        let e = choose_exe("tools", &v(&["a", "b"]), None, None).unwrap_err();
        assert!(e.contains("a、b"), "{e}");
    }
}
