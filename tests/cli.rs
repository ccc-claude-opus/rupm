//! 端到端測試：起一個假的 rupm 索引網站（RUPM_REGISTRY），在暫存目錄裡跑 rupm 執行檔。
//! 只測 Lean 與 C/C++（--no-sync，不真的呼叫 lake / conan，也不連外網）。
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::{fs, thread};

fn fake_registry() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut line = String::new();
            let mut r = BufReader::new(s.try_clone().unwrap());
            r.read_line(&mut line).unwrap();
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap() == 0 || h == "\r\n" {
                    break;
                }
            }
            let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
            let (status, body) = route(&path);
            let _ = write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
        }
    });
    format!("http://{addr}")
}

fn route(path: &str) -> (&'static str, String) {
    let ok = |v: serde_json::Value| ("200 OK", v.to_string());
    match path {
        "/api/pkg/lean/mathlib" => ok(serde_json::json!({"eco":"lean","name":"mathlib","repo":"leanprover-community/mathlib4",
            "stars": 4809, "description":"The math library of Lean 4","reservoir":true,
            "install":{"lake":"mathlib","scope":"leanprover-community","git":"https://github.com/leanprover-community/mathlib4","rev":"master"},
            "manifest":"lakefile.toml","snippet":"[[require]]\nname = \"mathlib\"\nscope = \"leanprover-community\""})),
        "/api/pkg/lean/leanai" => ok(serde_json::json!({"eco":"lean","name":"leanai","repo":"ccc-lean/leanai","reservoir":false,
            "install":{"lake":"leanai","git":"https://github.com/ccc-lean/leanai","rev":"main"}})),
        "/api/pkg/cpp/fmt" => ok(serde_json::json!({"eco":"cpp","name":"fmt","repo":"fmtlib/fmt","conan":true,
            "install":{"conan":"fmt/12.2.1","git":"https://github.com/fmtlib/fmt","tag":"master","cmake":true}})),
        "/api/pkg/cpp/stb" => ok(serde_json::json!({"eco":"cpp","name":"stb","repo":"nothings/stb","conan":false,
            "install":{"conan":null,"git":"https://github.com/nothings/stb","tag":"master","cmake":false}})),
        p if p.starts_with("/api/search?eco=lean&q=math") => ok(serde_json::json!({"q":"math","results":[{"eco":"lean","results":[
            {"eco":"lean","name":"mathlib","version":"","stars":4809,"description":"The math library of Lean 4"}]}]})),
        "/api/pkg/app/hello" => ok(serde_json::json!({"eco":"app","name":"hello","repo":"x/monorepo","path":"apps/hello",
            "install":{"git": format!("file://{}", src_repo().display()),"branch":"main","path":"apps/hello","app":"hello"}})),
        _ => ("404 Not Found", r#"{"error":"not found"}"#.to_string()),
    }
}

/// 本機的「monorepo」：apps/hello 是一個 Workers 應用，apps/other 是別的
fn src_repo() -> PathBuf {
    std::env::temp_dir().join(format!("rupm-test-src-{}", std::process::id()))
}

fn make_src_repo() {
    let d = src_repo();
    if d.join(".git").exists() {
        return;
    }
    fs::create_dir_all(d.join("apps/hello/src")).unwrap();
    fs::create_dir_all(d.join("apps/other")).unwrap();
    fs::write(d.join("apps/hello/wrangler.jsonc"), r#"{ "name": "hello", "main": "src/index.js" }"#).unwrap();
    fs::write(d.join("apps/hello/src/index.js"), "export default { fetch: () => new Response('hi') };\n").unwrap();
    fs::write(d.join("apps/other/README.md"), "other\n").unwrap();
    let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&d).output().unwrap().status.success(), "git {args:?}");
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "init"]);
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rupm-test-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn rupm(dir: &PathBuf, reg: &str, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rupm")).args(args).current_dir(dir).env("RUPM_REGISTRY", reg).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text)
}

#[test]
fn lean_project() {
    let reg = fake_registry();
    let d = tmpdir("lean");
    fs::write(d.join("lakefile.toml"), "name = \"demo\"\n\n[[lean_lib]]\nname = \"Demo\"\n").unwrap();
    // 沒有語言前綴：從 lakefile 判斷是 Lean
    let (ok, out) = rupm(&d, &reg, &["install", "mathlib", "lean:leanai", "--no-sync"]);
    assert!(ok, "{out}");
    let t = fs::read_to_string(d.join("lakefile.toml")).unwrap();
    assert!(t.contains("name = \"mathlib\"\nscope = \"leanprover-community\""), "{t}");
    assert!(t.contains("git = \"https://github.com/ccc-lean/leanai\"\nrev = \"main\""), "{t}");
    let (_, out) = rupm(&d, &reg, &["list"]);
    assert!(out.contains("mathlib") && out.contains("leanai"), "{out}");
    let (ok, out) = rupm(&d, &reg, &["remove", "leanai", "--no-sync"]);
    assert!(ok, "{out}");
    assert!(!fs::read_to_string(d.join("lakefile.toml")).unwrap().contains("leanai"));
    let (ok, out) = rupm(&d, &reg, &["install", "lean:nope", "--no-sync"]);
    assert!(!ok && out.contains("找不到套件 lean:nope"), "{out}");
    let (ok, out) = rupm(&d, &reg, &["search", "math", "-e", "lean"]);
    assert!(ok && out.contains("lean:mathlib") && out.contains("★4.8k"), "{out}");
    let (ok, out) = rupm(&d, &reg, &["info", "lean:mathlib"]);
    assert!(ok && out.contains("scope = \"leanprover-community\""), "{out}");
}

#[test]
fn cpp_project() {
    let reg = fake_registry();
    let d = tmpdir("cpp");
    fs::write(d.join("CMakeLists.txt"), "cmake_minimum_required(VERSION 3.20)\nproject(demo CXX)\nadd_executable(demo main.cpp)\n").unwrap();
    let (ok, out) = rupm(&d, &reg, &["install", "fmt", "stb", "--no-sync"]);
    assert!(ok, "{out}");
    let conan = fs::read_to_string(d.join("conanfile.txt")).unwrap();
    assert!(conan.starts_with("[requires]\nfmt/12.2.1\n"), "{conan}");
    let deps = fs::read_to_string(d.join("cmake/rupm-deps.cmake")).unwrap();
    assert!(deps.contains("GIT_REPOSITORY https://github.com/nothings/stb"), "{deps}");
    let cm = fs::read_to_string(d.join("CMakeLists.txt")).unwrap();
    assert!(cm.contains("project(demo CXX)\ninclude(cmake/rupm-deps.cmake)\n"), "{cm}");
    let (_, out) = rupm(&d, &reg, &["list"]);
    assert!(out.contains("fmt/12.2.1") && out.contains("stb"), "{out}");
    let (ok, _) = rupm(&d, &reg, &["remove", "fmt", "stb"]);
    assert!(ok);
    assert!(!fs::read_to_string(d.join("conanfile.txt")).unwrap().contains("fmt"));
    assert!(!fs::read_to_string(d.join("cmake/rupm-deps.cmake")).unwrap().contains("stb"));
}

#[test]
fn needs_prefix_when_ambiguous() {
    let reg = fake_registry();
    let d = tmpdir("none");
    let (ok, out) = rupm(&d, &reg, &["install", "fmt"]);
    assert!(!ok && out.contains("請加上語言前綴"), "{out}");
    let (ok, out) = rupm(&d, &reg, &["--help"]);
    assert!(ok && out.contains("rupm search"));
}

#[test]
fn app_install_and_remove() {
    make_src_repo();
    let reg = fake_registry();
    let d = tmpdir("app");
    // 假的 rucloud：把收到的參數記下來
    let bin = d.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = d.join("rucloud.log");
    let fake = bin.join("rucloud");
    fs::write(&fake, format!("#!/bin/sh\necho \"$@\" >> {}\n", log.display())).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_rupm")).args(args).current_dir(&d)
            .env("RUPM_REGISTRY", &reg).env("PATH", &path).env_remove("RUCLOUD_ADMIN").output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
    };
    let (ok, out) = run(&["install", "app:hello", "--admin", "http://127.0.0.1:9999"]);
    assert!(ok, "{out}");
    // 只有子資料夾被搬出來
    assert!(d.join("hello/wrangler.jsonc").exists() && d.join("hello/src/index.js").exists());
    assert!(!d.join("hello/apps").exists() && !d.join(".hello.rupm-tmp").exists());
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.starts_with("deploy hello --app hello -m rupm install file://"), "{calls}");
    assert!(calls.contains("--admin http://127.0.0.1:9999"), "{calls}");
    // 已經下載過就直接用；--app 換部署名稱
    let (ok, out) = run(&["install", "app:hello", "--app", "hi2"]);
    assert!(ok && out.contains("已經存在"), "{out}");
    assert!(fs::read_to_string(&log).unwrap().contains("--app hi2"));
    let (ok, out) = run(&["remove", "app:hello", "--purge"]);
    assert!(ok, "{out}");
    assert!(fs::read_to_string(&log).unwrap().contains("delete hello --purge"));
    // --no-sync：只下載
    let (ok, out) = run(&["install", "app:hello", "--to", "h3", "--no-sync"]);
    assert!(ok && d.join("h3/wrangler.jsonc").exists(), "{out}");
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 3, "--no-sync 不呼叫 rucloud");
}
