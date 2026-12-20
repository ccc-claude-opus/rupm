//! 端到端測試：起一個假的 rupm 索引網站（RUPM_REGISTRY），在暫存目錄裡跑 rupm 執行檔。
//! 只測 Lean 與 C/C++（--no-sync，不真的呼叫 lake / conan，也不連外網）。
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::{fs, thread};

/// 收到的安裝次數回報（所有測試共用，用套件名稱區分）
static STATS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn fake_registry() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut line = String::new();
            let mut r = BufReader::new(s.try_clone().unwrap());
            r.read_line(&mut line).unwrap();
            let (mut len, mut auth) = (0usize, String::new());
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap() == 0 || h == "\r\n" {
                    break;
                }
                let lower = h.to_ascii_lowercase();
                if let Some(v) = lower.strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
                if lower.starts_with("authorization:") {
                    auth = h["authorization:".len()..].trim().to_string();
                }
            }
            let mut body = vec![0u8; len];
            std::io::Read::read_exact(&mut r, &mut body).unwrap();
            let method = line.split_whitespace().next().unwrap_or("GET").to_string();
            let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
            let (status, body) = route_auth(&method, &path, &auth, &String::from_utf8_lossy(&body));
            let _ = write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
        }
    });
    format!("http://{addr}")
}

/// 需要 token 的路徑（假的 GitHub API 與 rupm 的 publish）；其他交給 route
fn route_auth(method: &str, path: &str, auth: &str, body: &str) -> (&'static str, String) {
    let ok = |v: serde_json::Value| ("200 OK", v.to_string());
    let good = auth == "Bearer good-token";
    match (method, path) {
        ("GET", "/user") if good => ok(serde_json::json!({"login": "alice"})),
        ("GET", "/user") => ("401 Unauthorized", r#"{"message":"Bad credentials"}"#.into()),
        ("POST", "/api/publish") if good => {
            let b: serde_json::Value = serde_json::from_str(body).unwrap();
            if b["name"] == "taken" {
                return ("409 Conflict", serde_json::json!({"error": "名稱 lean:taken 已經被 x/y 使用", "suggestion": "alice/mylib/lib"}).to_string());
            }
            // 把收到的內容放進 description，讓測試檢查
            ok(serde_json::json!({"ok": true, "updated": false, "package": {"name": b["name"].as_str().unwrap_or("mylib"), "description": b.to_string()}}))
        }
        ("POST", "/api/stats/install") => {
            STATS.lock().unwrap().push(body.to_string());
            ok(serde_json::json!({"ok": true}))
        }
        ("POST", "/v1/querybatch") => {
            // 假的 OSV：crates.io 的 time 0.1.43 有漏洞
            let b: serde_json::Value = serde_json::from_str(body).unwrap();
            let results: Vec<serde_json::Value> = b["queries"].as_array().unwrap().iter().map(|q| {
                if q["package"]["name"] == "time" && q["version"] == "0.1.43" { serde_json::json!({"vulns": [{"id": "RUSTSEC-2020-0071"}]}) } else { serde_json::json!({}) }
            }).collect();
            ok(serde_json::json!({"results": results}))
        }
        ("GET", "/v1/vulns/RUSTSEC-2020-0071") => ok(serde_json::json!({"id": "RUSTSEC-2020-0071", "summary": "Potential segfault in the time crate",
            "affected": [{"ranges": [{"events": [{"introduced": "0"}, {"fixed": "0.2.23"}]}]}]})),
        ("DELETE", "/api/publish/lean/mylib") if good => ok(serde_json::json!({"ok": true, "removed": "lean:mylib"})),
        ("POST", _) | ("DELETE", _) => ("401 Unauthorized", r#"{"error":"需要登入"}"#.into()),
        _ => route(path),
    }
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
        "/api/pkg/docker/db" => ok(serde_json::json!({"eco":"docker","name":"db","repo":"x/db",
            "install":{"git": format!("file://{}", docker_repo().display()),"branch":"main","path":""}})),
        "/api/pkg/app/upg" => ok(serde_json::json!({"eco":"app","name":"upg","repo":"x/upg",
            "install":{"git": format!("file://{}", upg_repo().display()),"branch":"main","path":"","app":"upg"}})),
        "/api/pkg/veryl/vlib" => ok(serde_json::json!({"eco":"veryl","name":"vlib","repo":"x/vlib","install":{"git": format!("file://{}", hdl_repo("vlib").display())}})),
        "/api/pkg/verilog/uart" => ok(serde_json::json!({"eco":"verilog","name":"uart","repo":"x/uart","install":{"git": format!("file://{}", hdl_repo("uart").display())}})),
        "/api/pkg/data/mnist" => ok(serde_json::json!({"eco":"data","name":"mnist","repo":"x/data-mnist","install":{"git": format!("file://{}", hdl_repo("data-mnist").display())}})),
        "/api/pkg/react/webapp" => ok(serde_json::json!({"eco":"react","name":"webapp","repo":"x/webapp","install":{"git": format!("file://{}", hdl_repo("uart").display())}})),
        "/api/pkg/zig/zl" => ok(serde_json::json!({"eco":"zig","name":"zl","repo":"x/zl","install":{"git": format!("file://{}", hdl_repo("uart").display())}})),
        "/api/pkg/toy/vlib" => ok(serde_json::json!({"eco":"toy","name":"vlib","repo":"x/vlib","install":{"git": format!("file://{}", hdl_repo("vlib").display())}})),
        "/api/pkg/cpp/syncc" => ok(serde_json::json!({"eco":"cpp","name":"syncc","repo":"x/syncc","install":{"conan":null,"git": format!("file://{}", hdl_repo("sync").display()),"tag":"main","cmake":true}})),
        "/api/pkg/lean/synl" => ok(serde_json::json!({"eco":"lean","name":"synl","repo":"x/synl","reservoir":false,"install":{"lake":"synl","git": format!("file://{}", hdl_repo("sync").display()),"rev":"main"}})),
        "/api/pkg/lean/foo" => ok(serde_json::json!({"eco":"lean","name":"foo","repo":"x/foo","reservoir":false,
            "install":{"lake":"foo","git": format!("file://{}", tagged_repo().display()),"rev":"main"}})),
        "/api/pkg/cpp/bar" => ok(serde_json::json!({"eco":"cpp","name":"bar","repo":"x/bar","conan":false,
            "install":{"conan":null,"git": format!("file://{}", tagged_repo().display()),"tag":"main","cmake":true}})),
        "/api/pkg/lean/tc2" => ok(serde_json::json!({"eco":"lean","name":"tc2","repo":"x/tc","reservoir":false,
            "install":{"lake":"tc2","git": format!("file://{}", tc_repo().display()),"rev":"main"}})),
        "/api/pkg/lean/tc" => ok(serde_json::json!({"eco":"lean","name":"tc","repo":"x/tc","reservoir":false,
            "install":{"lake":"tc","git": format!("file://{}", tc_repo().display()),"rev":"main"}})),
        _ => ("404 Not Found", r#"{"error":"not found"}"#.to_string()),
    }
}

/// Lean 套件，每個版本用不同的 toolchain：v1.0.0 → v4.1.0、v1.1.0 → v4.2.0、v1.2.0 → v4.3.0
fn tc_repo() -> PathBuf {
    std::env::temp_dir().join(format!("rupm-test-tc-{}", std::process::id()))
}

fn make_tc_repo() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(build_tc_repo);
}

fn build_tc_repo() {
    let d = tc_repo();
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&d).output().unwrap().status.success(), "git {args:?}");
    git(&["init", "-q", "-b", "main"]);
    fs::write(d.join("lakefile.toml"), "name = \"tc\"\n").unwrap();
    for (tag, tc, bat) in [("v1.0.0", "v4.1.0", "b1"), ("v1.1.0", "v4.2.0", "b2"), ("v1.2.0", "v4.3.0", "b3")] {
        fs::write(d.join("lean-toolchain"), format!("leanprover/lean4:{tc}\n")).unwrap();
        fs::write(d.join("lake-manifest.json"), format!(r#"{{"packages":[{{"name":"batteries","rev":"{bat}"}}]}}"#)).unwrap();
        git(&["add", "."]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", tag]);
        git(&["tag", tag]);
    }
}

/// 有 tag 的本機 repo：v1.0.0、v1.1.0（測試中再加 v1.2.0）
fn tagged_repo() -> PathBuf {
    std::env::temp_dir().join(format!("rupm-test-tagged-{}", std::process::id()))
}

fn tagged_git(args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(tagged_repo()).output().unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn tag_commit(tag: &str) -> String {
    tagged_git(&["rev-parse", &format!("{tag}^{{commit}}")])
}

fn add_release(tag: &str) {
    let d = tagged_repo();
    fs::write(d.join("VERSION"), tag).unwrap();
    tagged_git(&["add", "."]);
    tagged_git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", tag]);
    // CI runner 沒設 git 身分，annotated tag 要帶 -c
    tagged_git(&["-c", "user.name=t", "-c", "user.email=t@t", "tag", "-a", tag, "-m", tag]);
}

fn make_tagged_repo() {
    let d = tagged_repo();
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("lakefile.toml"), "name = \"foo\"\n").unwrap();
    fs::write(d.join("CMakeLists.txt"), "project(bar)\n").unwrap();
    tagged_git(&["init", "-q", "-b", "main"]);
    add_release("v1.0.0");
    add_release("v1.1.0");
}

/// 本機的「monorepo」：apps/hello 是一個 Cloudflare 應用，apps/other 是別的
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

fn docker_repo() -> PathBuf {
    std::env::temp_dir().join(format!("rupm-test-docker-{}", std::process::id()))
}

fn make_docker_repo() {
    let d = docker_repo();
    if d.join(".git").exists() {
        return;
    }
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("compose.yaml"), "services:\n  db:\n    image: busybox:latest\n    command: [\"sleep\", \"3600\"]\n").unwrap();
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
    rupm_env(dir, reg, args, &[])
}

fn rupm_env(dir: &PathBuf, reg: &str, args: &[&str], envs: &[(&str, &str)]) -> (bool, String) {
    // 只允許 file:// 的 git，測試不連外網（https 的 ls-remote 會立刻失敗，rupm 沿用索引的設定）
    // RUPM_LANG 固定繁中：斷言的訊息文字是繁中，不跟著機器的 locale 變
    let out = Command::new(env!("CARGO_BIN_EXE_rupm")).args(args).current_dir(dir).env("RUPM_REGISTRY", reg).env("GIT_ALLOW_PROTOCOL", "file").env("RUPM_LANG", "zh-TW")
        .env("RUPM_HOME", std::env::temp_dir().join(format!("rupm-test-home-{}", std::process::id())))
        .env_remove("RUPM_NO_TELEMETRY").env_remove("DO_NOT_TRACK").envs(envs.iter().copied()).output().unwrap();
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
            .env("RUPM_REGISTRY", &reg).env("PATH", &path).env("RUPM_LANG", "zh-TW").env_remove("RUCLOUD_ADMIN").output().unwrap();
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
    // rupm.lock 記下下載的 commit；資料夾不見了，rupm install 照 lock 重新下載
    let lock = fs::read_to_string(d.join("rupm.lock")).unwrap();
    assert!(lock.contains("eco = \"app\"") && lock.contains("dir = \"h3\"") && lock.contains("commit = "), "{lock}");
    fs::remove_dir_all(d.join("h3")).unwrap();
    let (ok, out) = run(&["install", "--no-sync"]);
    assert!(ok && d.join("h3/wrangler.jsonc").exists(), "{out}");
}

#[test]
fn login_publish_unpublish() {
    let reg = fake_registry();
    let d = tmpdir("publish");
    let home = d.join("home");
    let run = |dir: &PathBuf, args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_rupm")).args(args).current_dir(dir)
            .env("RUPM_REGISTRY", &reg).env("RUPM_GITHUB_API", &reg).env("RUPM_HOME", &home).env("RUPM_LANG", "zh-TW").env_remove("RUPM_GITHUB_TOKEN")
            .output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
    };
    // 還沒登入
    let (ok, out) = run(&d, &["publish", "lean"]);
    assert!(!ok && out.contains("rupm login"), "{out}");
    let (ok, out) = run(&d, &["login", "--token", "bad"]);
    assert!(!ok && out.contains("不接受"), "{out}");
    let (ok, out) = run(&d, &["login", "--token", "good-token"]);
    assert!(ok && out.contains("已登入：alice"), "{out}");
    let cred = home.join("credentials.json");
    assert!(fs::read_to_string(&cred).unwrap().contains("good-token"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&cred).unwrap().permissions().mode() & 0o777, 0o600);
    }
    // 子資料夾裡的 Lean 專案：repo 從 origin 取得，path 是相對 repo 根目錄的位置
    let repo = d.join("mylib");
    fs::create_dir_all(repo.join("lib")).unwrap();
    fs::write(repo.join("lib/lakefile.toml"), "name = \"mylib\"\n").unwrap();
    let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&repo).output().unwrap().status.success());
    git(&["init", "-q"]);
    git(&["remote", "add", "origin", "git@github.com:alice/mylib.git"]);
    let lib = repo.join("lib");
    let (ok, out) = run(&lib, &["publish"]);
    assert!(ok, "{out}");
    assert!(out.contains(r#""eco":"lean""#) && out.contains(r#""repo":"alice/mylib""#) && out.contains(r#""path":"lib""#), "{out}");
    assert!(out.contains("rupm install lean:mylib"), "{out}");
    // 名稱重複：提示換名稱或用 --github
    let (ok, out) = run(&lib, &["publish", "--name", "taken"]);
    assert!(!ok && out.contains("--github") && out.contains("lean:alice/mylib/lib"), "{out}");
    let (ok, out) = run(&lib, &["publish", "--github"]);
    assert!(ok && out.contains(r#""github":true"#), "{out}");
    // Rust 不收
    let (ok, out) = run(&lib, &["publish", "rust"]);
    assert!(!ok && out.contains("cargo publish"), "{out}");
    let (ok, out) = run(&d, &["unpublish", "lean:mylib"]);
    assert!(ok && out.contains("已移除 lean:mylib"), "{out}");
    let (ok, _) = run(&d, &["logout"]);
    assert!(ok && !cred.exists());
}

#[test]
fn lock_outdated_update_restore() {
    make_tagged_repo();
    let reg = fake_registry();
    let d = tmpdir("lock");
    fs::write(d.join("lakefile.toml"), "name = \"demo\"\n").unwrap();
    fs::write(d.join("CMakeLists.txt"), "cmake_minimum_required(VERSION 3.20)\nproject(demo)\n").unwrap();
    let (v11, v10) = (tag_commit("v1.1.0"), tag_commit("v1.0.0"));

    // 預設裝最新的穩定版 tag，commit 記在 rupm.lock
    let (ok, out) = rupm(&d, &reg, &["install", "lean:foo", "--no-sync"]);
    assert!(ok, "{out}");
    let lake = fs::read_to_string(d.join("lakefile.toml")).unwrap();
    assert!(lake.contains("rev = \"v1.1.0\""), "{lake}");
    let lock = fs::read_to_string(d.join("rupm.lock")).unwrap();
    assert!(lock.contains(&format!("commit = \"{v11}\"")), "{lock}");

    // 指定版本；FetchContent 用 commit
    let (ok, out) = rupm(&d, &reg, &["install", "cpp:bar@v1.0.0", "--no-sync"]);
    assert!(ok, "{out}");
    let deps = fs::read_to_string(d.join("cmake/rupm-deps.cmake")).unwrap();
    assert!(deps.contains(&format!("GIT_TAG {v10}  # v1.0.0")), "{deps}");
    let (ok, out) = rupm(&d, &reg, &["install", "cpp:nope@v1.0.0", "--no-sync"]);
    assert!(!ok, "{out}");
    fs::remove_file(d.join("cmake/rupm-deps.cmake")).unwrap();
    fs::write(d.join("cmake/rupm-deps.cmake"), "").unwrap();
    let (ok, out) = rupm(&d, &reg, &["install", "cpp:bar@v9.9.9", "--no-sync"]);
    assert!(!ok && out.contains("v1.1.0"), "找不到版本時列出可用的 tag：{out}");
    let (ok, out) = rupm(&d, &reg, &["install", "cpp:bar@v1.0.0", "--no-sync"]);
    assert!(ok, "{out}");

    // outdated：cpp:bar v1.0.0 → v1.1.0；上游出 v1.2.0 後兩個都有新版
    let (ok, out) = rupm(&d, &reg, &["outdated"]);
    assert!(ok && out.contains("cpp:bar") && out.contains("v1.1.0") && !out.contains("lean:foo"), "{out}");
    add_release("v1.2.0");
    let v12 = tag_commit("v1.2.0");
    let (_, out) = rupm(&d, &reg, &["outdated"]);
    assert!(out.contains("lean:foo") && out.contains("v1.2.0"), "{out}");

    // update 只升級指定的套件
    let (ok, out) = rupm(&d, &reg, &["update", "cpp:bar", "--no-sync"]);
    assert!(ok, "{out}");
    let deps = fs::read_to_string(d.join("cmake/rupm-deps.cmake")).unwrap();
    assert!(deps.contains(&format!("GIT_TAG {v12}  # v1.2.0")) && deps.matches("rupm:begin bar").count() == 1, "{deps}");
    assert!(fs::read_to_string(d.join("lakefile.toml")).unwrap().contains("v1.1.0"));
    let (ok, out) = rupm(&d, &reg, &["update", "--no-sync"]);
    assert!(ok, "{out}");
    assert!(fs::read_to_string(d.join("lakefile.toml")).unwrap().contains("rev = \"v1.2.0\""));
    let (_, out) = rupm(&d, &reg, &["outdated"]);
    assert!(out.contains("都是最新的"), "{out}");

    // 照 rupm.lock 還原（像是剛 clone 下來、manifest 沒有依賴）
    fs::write(d.join("lakefile.toml"), "name = \"demo\"\n").unwrap();
    fs::remove_file(d.join("cmake/rupm-deps.cmake")).unwrap();
    let (ok, out) = rupm(&d, &reg, &["install", "--no-sync"]);
    assert!(ok && out.contains("補上 2 個"), "{out}");
    assert!(fs::read_to_string(d.join("lakefile.toml")).unwrap().contains("rev = \"v1.2.0\""));
    assert!(fs::read_to_string(d.join("cmake/rupm-deps.cmake")).unwrap().contains(&v12));
    let (ok, out) = rupm(&d, &reg, &["install", "--no-sync"]);
    assert!(ok && out.contains("補上 0 個") && out.contains("一致"), "{out}");

    let (ok, out) = rupm(&d, &reg, &["tree"]);
    assert!(ok && out.contains("foo v1.2.0") && out.contains("bar v1.2.0"), "{out}");

    // remove 也從 rupm.lock 拿掉
    let (ok, out) = rupm(&d, &reg, &["remove", "lean:foo", "--no-sync"]);
    assert!(ok, "{out}");
    let lock = fs::read_to_string(d.join("rupm.lock")).unwrap();
    assert!(!lock.contains("name = \"foo\"") && lock.contains("name = \"bar\""), "{lock}");
}

#[test]
fn lean_toolchain_compat() {
    make_tc_repo();
    let reg = fake_registry();
    let project = |tag: &str, tc: &str| {
        let d = tmpdir(tag);
        fs::write(d.join("lakefile.toml"), "name = \"demo\"\n").unwrap();
        fs::write(d.join("lean-toolchain"), format!("leanprover/lean4:{tc}\n")).unwrap();
        d
    };
    let rev = |d: &PathBuf| {
        let t = fs::read_to_string(d.join("lakefile.toml")).unwrap();
        t.lines().find_map(|l| l.strip_prefix("rev = ")).map(|v| v.trim_matches('"').to_string()).unwrap_or_default()
    };

    // toolchain 相同的最新版
    let d = project("tc42", "v4.2.0");
    // 專案的 batteries 跟套件用的不同：提醒
    fs::write(d.join("lake-manifest.json"), r#"{"packages":[{"name":"batteries","rev":"zzz"}]}"#).unwrap();
    let (ok, out) = rupm(&d, &reg, &["install", "lean:tc", "--no-sync"]);
    assert!(ok, "{out}");
    assert_eq!(rev(&d), "v1.1.0", "{out}");
    assert!(out.contains("batteries 版本不一致"), "{out}");
    // 最新版用更新的 toolchain：outdated 說明不相容、不建議升級
    let (ok, out) = rupm(&d, &reg, &["outdated"]);
    assert!(ok && out.contains("v1.2.0 用 v4.3.0") && out.contains("都是最新的"), "{out}");
    // 換了 toolchain 之後可以升級
    fs::write(d.join("lean-toolchain"), "leanprover/lean4:v4.3.0\n").unwrap();
    let (ok, out) = rupm(&d, &reg, &["update", "--no-sync"]);
    assert!(ok && rev(&d) == "v1.2.0", "{out}");

    let d = project("tc41", "v4.1.0");
    let (ok, out) = rupm(&d, &reg, &["install", "lean:tc", "--no-sync"]);
    assert!(ok && rev(&d) == "v1.0.0", "{out}");

    // 沒有 toolchain 相同的：用比專案舊的最新版並提醒
    let d = project("tc45", "v4.5.0");
    let (ok, out) = rupm(&d, &reg, &["install", "lean:tc", "--no-sync"]);
    assert!(ok && rev(&d) == "v1.2.0" && out.contains("比專案舊"), "{out}");

    // 全都比專案新：失敗，說明要換哪個 toolchain
    let d = project("tc40", "v4.0.0");
    let (ok, out) = rupm(&d, &reg, &["install", "lean:tc", "--no-sync"]);
    assert!(!ok && out.contains("沒有跟你的專案（v4.0.0）相容的版本") && out.contains("v4.3.0"), "{out}");
    // 自己指定版本：照裝，但提醒
    let (ok, out) = rupm(&d, &reg, &["install", "lean:tc@v1.0.0", "--no-sync"]);
    assert!(ok && rev(&d) == "v1.0.0" && out.contains("可能編不過"), "{out}");

    // rupm new lean
    let d = tmpdir("newlean");
    let (ok, out) = rupm(&d, &reg, &["new", "lean", "my-proj", "--toolchain", "v4.20.0"]);
    assert!(ok, "{out}");
    assert_eq!(fs::read_to_string(d.join("my-proj/lean-toolchain")).unwrap(), "leanprover/lean4:v4.20.0\n");
    assert!(fs::read_to_string(d.join("my-proj/lakefile.toml")).unwrap().contains("name = \"MyProj\""));
    assert!(d.join("my-proj/MyProj.lean").exists());
}

#[test]
fn telemetry_and_audit() {
    make_tc_repo();
    let reg = fake_registry();
    let d = tmpdir("audit");
    fs::write(d.join("lakefile.toml"), "name = \"demo\"\n").unwrap();
    // 安裝成功後回報安裝次數；RUPM_NO_TELEMETRY / DO_NOT_TRACK 時不送
    let (ok, out) = rupm(&d, &reg, &["install", "lean:tc2", "--no-sync"]);
    assert!(ok, "{out}");
    let count = || STATS.lock().unwrap().iter().filter(|b| serde_json::from_str::<serde_json::Value>(b).is_ok_and(|v| v["eco"] == "lean" && v["name"] == "tc2")).count();
    assert_eq!(count(), 1);
    rupm(&d, &reg, &["remove", "lean:tc2", "--no-sync"]);
    let (ok, _) = rupm_env(&d, &reg, &["install", "lean:tc2", "--no-sync"], &[("RUPM_NO_TELEMETRY", "1")]);
    assert!(ok);
    rupm(&d, &reg, &["remove", "lean:tc2", "--no-sync"]);
    rupm_env(&d, &reg, &["install", "lean:tc2", "--no-sync"], &[("DO_NOT_TRACK", "1")]);
    assert_eq!(count(), 1);

    // audit：Cargo.lock 裡有漏洞的 crate
    let osv = [("RUPM_OSV_API", reg.as_str())];
    fs::write(d.join("Cargo.lock"), "version = 4\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n").unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["audit"], &osv);
    assert!(ok && out.contains("沒有已知的漏洞") && out.contains("Cargo.lock、rupm.lock"), "{out}");
    fs::write(d.join("Cargo.lock"), "version = 4\n[[package]]\nname = \"time\"\nversion = \"0.1.43\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n").unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["audit"], &osv);
    assert!(!ok, "有漏洞時結束碼不是 0：{out}");
    assert!(out.contains("crates.io:time@0.1.43") && out.contains("RUSTSEC-2020-0071") && out.contains("Potential segfault") && out.contains("修正於 0.2.23"), "{out}");
}

fn upg_repo() -> PathBuf {
    std::env::temp_dir().join(format!("rupm-test-upgrepo-{}", std::process::id()))
}

#[test]
fn app_resources_and_upgrade() {
    let r = upg_repo();
    let _ = fs::remove_dir_all(&r);
    fs::create_dir_all(&r).unwrap();
    let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&r).output().unwrap().status.success(), "git {args:?}");
    fs::write(r.join("wrangler.toml"), "name = \"upg\"\nmain = \"index.js\"\n[[d1_databases]]\nbinding = \"DB\"\ndatabase_name = \"upg\"\n").unwrap();
    fs::write(r.join("index.js"), "v1\n").unwrap();
    fs::write(r.join("schema.sql"), "CREATE TABLE IF NOT EXISTS t (a);\n").unwrap();
    fs::write(r.join(".dev.vars.example"), "API_KEY=\nOTHER=\n").unwrap();
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "-A"]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "v1"]);

    let reg = fake_registry();
    let d = tmpdir("upg");
    let bin = d.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = d.join("rucloud.log");
    // 假的 rucloud：記下參數；secret list 回報 OTHER 已經設定；secret put 記下收到的值
    fs::write(bin.join("rucloud"), format!("#!/bin/sh\necho \"$@\" >> {l}\nif [ \"$1 $2\" = \"secret list\" ]; then echo OTHER; fi\nif [ \"$1 $2\" = \"secret put\" ]; then echo \"value=$(cat)\" >> {l}; fi\n", l = log.display())).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(bin.join("rucloud"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let env = [("PATH", path.as_str()), ("RUPM_SECRET_API_KEY", "k123"), ("RUPM_NO_TELEMETRY", "1")];
    let (ok, out) = rupm_env(&d, &reg, &["install", "app:upg"], &env);
    assert!(ok, "{out}");
    assert!(d.join("upg/migrations/0001_schema.sql").exists(), "schema.sql 轉成 migration");
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.contains("secret put upg API_KEY") && calls.contains("value=k123") && !calls.contains("put upg OTHER"), "{calls}");
    fs::write(d.join("upg/.dev.vars"), "API_KEY=local\n").unwrap();
    let (_, out) = rupm(&d, &reg, &["list"]);
    assert!(out.contains("upg @ main"), "{out}");

    // 上游出了新版：rupm update 換掉資料夾、保留 .dev.vars、重新部署
    fs::write(r.join("index.js"), "v2\n").unwrap();
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "v2"]);
    let (ok, out) = rupm_env(&d, &reg, &["outdated"], &env);
    assert!(ok && out.contains("app:upg"), "{out}");
    let (ok, out) = rupm_env(&d, &reg, &["update", "app:upg"], &env);
    assert!(ok, "{out}");
    assert_eq!(fs::read_to_string(d.join("upg/index.js")).unwrap(), "v2\n");
    assert_eq!(fs::read_to_string(d.join("upg/.dev.vars")).unwrap(), "API_KEY=local\n");
    assert!(fs::read_dir(d.join(".rupm-backup")).unwrap().count() == 1, "舊版備份");
    let deploys = fs::read_to_string(&log).unwrap().lines().filter(|l| l.starts_with("deploy upg")).count();
    assert_eq!(deploys, 2);
    let lock = fs::read_to_string(d.join("rupm.lock")).unwrap();
    let head = String::from_utf8(Command::new("git").args(["rev-parse", "HEAD"]).current_dir(&r).output().unwrap().stdout).unwrap();
    assert!(lock.contains(head.trim()), "{lock}");
}

fn hdl_repo(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rupm-test-hdlrepo-{tag}-{}", std::process::id()))
}

fn make_hdl_repos() {
    let commit = |d: &PathBuf, m: &str| {
        let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(d).output().unwrap().status.success(), "git {args:?}");
        git(&["add", "-A"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", m]);
        String::from_utf8(Command::new("git").args(["rev-parse", "HEAD"]).current_dir(d).output().unwrap().stdout).unwrap().trim().to_string()
    };
    // Veryl 套件：Veryl.pub 記錄 0.1.0
    let v = hdl_repo("vlib");
    let _ = fs::remove_dir_all(&v);
    fs::create_dir_all(v.join("src")).unwrap();
    fs::write(v.join("Veryl.toml"), "[project]\nname = \"vlib_core\"\nversion = \"0.1.0\"\n").unwrap();
    fs::write(v.join("src/a.veryl"), "module A {}\n").unwrap();
    assert!(Command::new("git").args(["init", "-q", "-b", "main"]).current_dir(&v).status().unwrap().success());
    let c1 = commit(&v, "v0.1.0");
    fs::write(v.join("Veryl.pub"), format!("[[releases]]\nversion = \"0.1.0\"\nrevision = \"{c1}\"\n")).unwrap();
    commit(&v, "publish");
    // Verilog IP：rtl/ 與 tb/，tag v1.0
    let u = hdl_repo("uart");
    let _ = fs::remove_dir_all(&u);
    fs::create_dir_all(u.join("rtl")).unwrap();
    fs::create_dir_all(u.join("tb")).unwrap();
    fs::write(u.join("rtl/uart.sv"), "module uart; endmodule\n").unwrap();
    fs::write(u.join("rtl/uart_pkg.svh"), "`define X 1\n").unwrap();
    fs::write(u.join("tb/tb.sv"), "module tb; endmodule\n").unwrap();
    assert!(Command::new("git").args(["init", "-q", "-b", "main"]).current_dir(&u).status().unwrap().success());
    commit(&u, "v1");
    assert!(Command::new("git").args(["tag", "v1.0"]).current_dir(&u).status().unwrap().success());
    // 資料集：DATASET.md + 壓縮包（images/ + labels.csv），zip 由 python3 -m zipfile 產生
    let m = hdl_repo("data-mnist");
    let _ = fs::remove_dir_all(&m);
    fs::create_dir_all(m.join("images")).unwrap();
    fs::write(m.join("DATASET.md"), "# mnist\n").unwrap();
    fs::write(m.join("images/0000.png"), "png-bytes").unwrap();
    fs::write(m.join("labels.csv"), "file,label\nimages/0000.png,7\n").unwrap();
    assert!(Command::new("git").args(["init", "-q", "-b", "main"]).current_dir(&m).status().unwrap().success());
    let st = Command::new("python3").args(["-m", "zipfile", "-c", "mnist-100.zip", "images", "labels.csv", "DATASET.md"]).current_dir(&m).output().unwrap();
    assert!(st.status.success(), "{}", String::from_utf8_lossy(&st.stderr));
    commit(&m, "data");
}

#[test]
fn descriptor_languages() {
    make_hdl_repos();
    let reg = fake_registry();
    let d = tmpdir("langs");
    let home = d.join("home");
    let env = [("RUPM_HOME", home.to_str().unwrap()), ("RUPM_NO_TELEMETRY", "1")];

    // Veryl：加到 Veryl.toml 的 [dependencies]，版本來自 Veryl.pub
    fs::write(d.join("Veryl.toml"), "[project]\nname = \"top\"\nversion = \"0.1.0\"\n\n[build]\nsources = [\"src\"]\n").unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["install", "vlib", "--no-sync"], &env);
    assert!(ok, "{out}");
    let t = fs::read_to_string(d.join("Veryl.toml")).unwrap();
    assert!(t.contains(&format!("[dependencies]\nvlib_core = {{ git = \"file://{}\", version = \"0.1.0\" }}", hdl_repo("vlib").display())), "{t}");
    let (_, out) = rupm_env(&d, &reg, &["list"], &env);
    assert!(out.contains("（Veryl.toml，1 個）") && out.contains("vlib_core"), "{out}");
    let (ok, out) = rupm_env(&d, &reg, &["remove", "veryl:vlib", "--no-sync"], &env);
    assert!(ok && !fs::read_to_string(d.join("Veryl.toml")).unwrap().contains("vlib_core ="), "{out}");

    // Verilog：下載到 ip/uart，檔案清單 ip/rupm.f（略過 tb/，標頭檔用 +incdir+）
    let (ok, out) = rupm_env(&d, &reg, &["install", "sv:uart"], &env);
    assert!(ok, "{out}");
    let f = fs::read_to_string(d.join("ip/rupm.f")).unwrap();
    assert!(f.starts_with("// >>> rupm uart @ v1.0") && f.contains("+incdir+ip/uart/rtl\nip/uart/rtl/uart.sv\n// <<< rupm uart") && !f.contains("tb.sv"), "{f}");
    assert!(!d.join("ip/uart/.git").exists());
    // rupm.lock 還原：資料夾不見了就重新下載
    fs::remove_dir_all(d.join("ip/uart")).unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["install"], &env);
    // 照 rupm.lock 的 commit 還原：用下載快取（$RUPM_HOME/cache/git），不再 git fetch
    assert!(ok && d.join("ip/uart/rtl/uart.sv").exists() && out.contains("用快取"), "{out}");
    let (ok, _) = rupm_env(&d, &reg, &["remove", "verilog:uart"], &env);
    assert!(ok && !d.join("ip/uart").exists() && !fs::read_to_string(d.join("ip/rupm.f")).unwrap().contains("uart"));

    // Zig：--no-sync 只印出 zig fetch 指令
    let (ok, out) = rupm_env(&d, &reg, &["install", "zig:zl", "--no-sync"], &env);
    assert!(ok && out.contains(&format!("zig fetch --save=zl git+file://{}#", hdl_repo("uart").display())), "{out}");

    // 資料集（vendor + unzip）：下載到 data/mnist，zip 自動解壓並移除
    let (ok, out) = rupm_env(&d, &reg, &["install", "data:mnist"], &env);
    assert!(ok, "{out}");
    assert!(d.join("data/mnist/images/0000.png").exists() && d.join("data/mnist/labels.csv").exists() && d.join("data/mnist/DATASET.md").exists(), "{out}");
    assert!(!d.join("data/mnist/mnist-100.zip").exists());
    let (ok, out) = rupm_env(&d, &reg, &["remove", "data:mnist"], &env);
    assert!(ok && !d.join("data/mnist").exists(), "{out}");

    // 應用（2.1，style = "app"）：整個 repo 下載到 ./webapp，不改專案檔；--no-sync 只印出 npm install；remove 保留資料夾
    let (ok, out) = rupm_env(&d, &reg, &["install", "react:webapp", "--no-sync"], &env);
    assert!(ok && d.join("webapp/rtl/uart.sv").exists() && !d.join("webapp/.git").exists(), "{out}");
    assert!(out.contains("cd webapp && npm install") && out.contains("npm run dev"), "{out}");
    let (_, out) = rupm_env(&d, &reg, &["list"], &env);
    assert!(out.contains("react") && out.contains("webapp @ v1.0"), "{out}");
    let (ok, out) = rupm_env(&d, &reg, &["remove", "react:webapp"], &env);
    assert!(ok && d.join("webapp").exists() && out.contains("資料夾保留"), "{out}");
    assert!(!fs::read_to_string(d.join("rupm.lock")).unwrap().contains("webapp"));

    // 使用者自己加的語言（~/.rupm/langs/toy.toml），不改 rupm
    fs::create_dir_all(home.join("langs")).unwrap();
    fs::write(home.join("langs/toy.toml"), "id = \"toy\"\nlabel = \"Toy\"\nkind = \"indexed\"\nmanifest = \"toy.toml\"\n[install]\nstyle = \"toml\"\ntable = \"deps\"\nentry = '\"{commit}\"'\n").unwrap();
    fs::write(d.join("toy.toml"), "").unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["install", "toy:vlib"], &env);
    assert!(ok, "{out}");
    assert!(fs::read_to_string(d.join("toy.toml")).unwrap().starts_with("[deps]\nvlib = \""), "{out}");
    let (_, out) = rupm_env(&d, &reg, &["langs"], &env);
    assert!(out.contains("toy") && out.contains("veryl"), "{out}");
}

#[test]
fn rupm_toml_sync() {
    // 有 v1.2.0、v1.2.5、v1.9.0、v2.0.0 的 repo（同時是 Lean 與 CMake 套件）
    let r = hdl_repo("sync");
    let _ = fs::remove_dir_all(&r);
    fs::create_dir_all(&r).unwrap();
    let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&r).output().unwrap().status.success(), "git {args:?}");
    fs::write(r.join("lakefile.toml"), "name = \"synl\"\n").unwrap();
    fs::write(r.join("CMakeLists.txt"), "project(syncc)\n").unwrap();
    git(&["init", "-q", "-b", "main"]);
    for v in ["v1.2.0", "v1.2.5", "v1.9.0", "v2.0.0"] {
        fs::write(r.join("VERSION"), v).unwrap();
        git(&["add", "-A"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", v]);
        git(&["tag", v]);
    }
    let reg = fake_registry();
    let d = tmpdir("sync");
    let env = [("RUPM_NO_TELEMETRY", "1")];
    fs::write(d.join("lakefile.toml"), "name = \"app\"\n").unwrap();
    fs::write(d.join("CMakeLists.txt"), "# project() 之後會加上 include\ncmake_minimum_required(VERSION 3.16)\nproject(app C)\n").unwrap();
    fs::write(d.join("rupm.toml"), "[cpp]\nsyncc = \"^1.2\"\n\n[lean]\nsynl = \"~1.2\"\n").unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["sync", "--no-sync"], &env);
    assert!(ok && out.contains("新裝 2 個"), "{out}");
    let deps = fs::read_to_string(d.join("cmake/rupm-deps.cmake")).unwrap();
    assert!(deps.contains("# v1.9.0\n)"), "^1.2 → v1.9.0：{deps}");
    let lake = fs::read_to_string(d.join("lakefile.toml")).unwrap();
    assert!(lake.contains("rev = \"v1.2.5\""), "~1.2 → v1.2.5：{lake}");
    let cm = fs::read_to_string(d.join("CMakeLists.txt")).unwrap();
    assert!(cm.contains("project(app C)\ninclude(cmake/rupm-deps.cmake)"), "{cm}");
    // 再跑一次：都裝好了
    let (ok, out) = rupm_env(&d, &reg, &["sync", "--no-sync"], &env);
    assert!(ok && out.contains("新裝 0 個"), "{out}");
    // 產生的檔案不見了（例如沒有 commit）：照 rupm.lock 補回同一個版本
    fs::remove_file(d.join("cmake/rupm-deps.cmake")).unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["sync", "--no-sync"], &env);
    assert!(ok && fs::read_to_string(d.join("cmake/rupm-deps.cmake")).unwrap().contains("# v1.9.0"), "{out}");
    // 不認得的語言
    fs::write(d.join("rupm.toml"), "[cobol]\nx = \"1\"\n").unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["sync"], &env);
    assert!(!ok && out.contains("不支援的語言"), "{out}");
}

#[test]
#[cfg(unix)]
fn docker_in_rupm_toml() {
    use std::os::unix::fs::PermissionsExt;
    make_docker_repo();
    let reg = fake_registry();
    let d = tmpdir("docker-sync");
    // 假引擎：記錄收到的指令
    let log = d.join("engine.log");
    let engine = d.join("fake-engine.sh");
    fs::write(&engine, format!("#!/bin/sh\necho \"$@\" >> {}\nexit 0\n", log.display())).unwrap();
    fs::set_permissions(&engine, fs::Permissions::from_mode(0o755)).unwrap();
    let engine_s = engine.to_string_lossy().to_string();
    let env = [("RUPM_NO_TELEMETRY", "1"), ("RUPM_DOCKER_ENGINE", engine_s.as_str())];
    fs::write(d.join("rupm.toml"), "[docker]\ndb = \"*\"\n").unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["sync"], &env);
    assert!(ok && out.contains("新裝 1 個"), "{out}");
    assert!(d.join("db/compose.yaml").exists(), "{out}");
    assert!(fs::read_to_string(&log).unwrap().contains("--project-name db up -d --build"));
    let lock = fs::read_to_string(d.join("rupm.lock")).unwrap();
    assert!(lock.contains("eco = \"docker\"") && lock.contains("name = \"db\""), "{lock}");
    // 再 sync：已裝好，不重裝
    let (ok, out) = rupm_env(&d, &reg, &["sync"], &env);
    assert!(ok && out.contains("新裝 0 個"), "{out}");
    // frozen：照 lock 裝
    let (ok, out) = rupm_env(&d, &reg, &["sync", "--frozen"], &env);
    assert!(ok, "{out}");
    // 資料夾不見了：sync 照 lock 補回
    fs::remove_dir_all(d.join("db")).unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["sync"], &env);
    assert!(ok && d.join("db/compose.yaml").exists(), "{out}");
    // init：從 lock 產生 [docker] 段（含 source）
    fs::remove_file(d.join("rupm.toml")).unwrap();
    let (ok, out) = rupm_env(&d, &reg, &["init"], &env);
    assert!(ok, "{out}");
    let t = fs::read_to_string(d.join("rupm.toml")).unwrap();
    assert!(t.contains("[docker]") && t.contains("db ="), "{t}");
    // --app 覆蓋名稱：資料夾與 project name 跟著換
    let (ok, out) = rupm_env(&d, &reg, &["install", "docker:db", "--app", "mydb"], &env);
    assert!(ok && d.join("mydb/compose.yaml").exists(), "{out}");
    assert!(fs::read_to_string(&log).unwrap().contains("--project-name mydb up -d --build"));
    // remove --purge：down --volumes + 刪資料夾
    let (ok, out) = rupm_env(&d, &reg, &["remove", "docker:mydb", "--purge"], &env);
    assert!(ok && !d.join("mydb").exists(), "{out}");
    assert!(fs::read_to_string(&log).unwrap().contains("--project-name mydb down --volumes"));
    // 單一 image：pull + run -d --port，lock 記 source = image
    let (ok, out) = rupm_env(&d, &reg, &["install", "docker:image:nginx@1.27", "--port", "8080:80", "--volume", "webdata:/usr/share/nginx/html", "--env", "TZ=Asia/Taipei"], &env);
    assert!(ok, "{out}");
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.contains("pull nginx:1.27"), "{calls}");
    assert!(calls.contains("run -d --name nginx --restart unless-stopped -p 8080:80 -v webdata:/usr/share/nginx/html -e TZ=Asia/Taipei nginx:1.27"), "{calls}");
    let lock = fs::read_to_string(d.join("rupm.lock")).unwrap();
    assert!(lock.contains("source = \"image\"") && lock.contains("reference = \"nginx:1.27\""), "{lock}");
    assert!(lock.contains("ports = [\"8080:80\"]"), "port 對應要記進 lock：{lock}");
    assert!(lock.contains("volumes = [\"webdata:/usr/share/nginx/html\"]"), "volume 要記進 lock：{lock}");
    assert!(lock.contains("envs = [\"TZ=Asia/Taipei\"]"), "env 要記進 lock：{lock}");
    // pull / up 重建容器時沿用 lock 的 port（不能默默消失）
    let (ok, out) = rupm_env(&d, &reg, &["docker", "pull", "nginx"], &env);
    assert!(ok, "{out}");
    let (ok, out) = rupm_env(&d, &reg, &["docker", "up", "nginx"], &env);
    assert!(ok, "{out}");
    let calls = fs::read_to_string(&log).unwrap();
    assert_eq!(calls.matches("run -d --name nginx --restart unless-stopped -p 8080:80 -v webdata:/usr/share/nginx/html -e TZ=Asia/Taipei nginx:1.27").count(), 3, "install+pull+up 都要帶 -p：{calls}");
    // 生命週期走容器指令
    let (ok, out) = rupm_env(&d, &reg, &["docker", "ps", "nginx"], &env);
    assert!(ok, "{out}");
    assert!(fs::read_to_string(&log).unwrap().contains("ps -a --filter name=^/nginx$"));
    let (ok, out) = rupm_env(&d, &reg, &["remove", "docker:nginx", "--purge"], &env);
    assert!(ok, "{out}");
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.contains("rm -f -v nginx") && calls.contains("rmi nginx:1.27"), "{calls}");
}

#[test]
#[cfg(unix)]
fn setup_installs_from_descriptor() {
    use std::os::unix::fs::PermissionsExt;
    let d = tmpdir("setup");
    let _ = fs::remove_dir_all(&d);
    let home = d.join("home");
    let bin = d.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let brew = bin.join("brew");
    fs::write(&brew, "#!/bin/sh\nmkdir -p \"$HOME/.local/bin\"\nprintf '#!/bin/sh\\necho \"demo 2.0\"\\n' > \"$HOME/.local/bin/$2\"\nchmod +x \"$HOME/.local/bin/$2\"\n").unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    let langs = d.join("rupm/langs");
    fs::create_dir_all(&langs).unwrap();
    fs::write(
        langs.join("demo.toml"),
        r#"id = "demo"
label = "Demo"
kind = "adapter"
manifest = "demo.toml"
tool = "demo"

[install]
style = "command"
command = ["demo", "add"]

[setup]
docs = "https://example.com/demo"
brew = ["brew", "install", "demo"]
"#,
    )
    .unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_rupm"))
            .args(args)
            .current_dir(&d)
            .env("HOME", &home)
            .env("RUPM_HOME", d.join("rupm"))
            .env("PATH", format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", bin.display()))
            .env("RUPM_LANG", "en")
            .env_remove("ELAN_HOME")
            .output()
            .unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
    };
    // --dry-run 只列指令
    let (ok, out) = run(&["setup", "demo", "--dry-run"]);
    assert!(ok && out.contains("brew install demo"), "{out}");
    assert!(!home.join(".local/bin/demo").exists());
    // --yes 沒指定語言：直接報錯
    let (ok, _) = run(&["setup", "--yes"]);
    assert!(!ok);
    // 依描述檔的 [setup] 安裝，裝完再檢查一次
    let (ok, out) = run(&["setup", "demo", "--manager", "brew", "--yes"]);
    assert!(ok && out.contains("demo 2.0"), "{out}");
    assert!(home.join(".local/bin/demo").exists());
    // 已經裝好了，不會再跑
    let (ok, out) = run(&["setup", "demo", "--yes"]);
    assert!(ok && !out.contains("brew install demo"), "{out}");
}

/// 2.11：盡量用本機的 Lean toolchain（假的 ~/.elan，假的 elan / lake 只記下被呼叫的參數）
#[cfg(unix)]
#[test]
fn lean_local_toolchain() {
    use std::os::unix::fs::PermissionsExt;
    let reg = fake_registry();
    let d = tmpdir("leantc");
    let elan = d.join("elan-home");
    fs::create_dir_all(elan.join("toolchains/leanprover--lean4---v4.37.0")).unwrap();
    fs::write(elan.join("toolchains/leanprover--lean4---v4.36.lock"), "1").unwrap();
    let settings = elan.join("settings.toml");
    fs::write(&settings, "default_toolchain = \"leanprover/lean4:stable\"\n").unwrap();
    let bin = d.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = d.join("calls.log");
    for t in ["elan", "lake"] {
        let f = bin.join(t);
        fs::write(&f, format!("#!/bin/sh\necho \"{t} $*\" >> '{}'\n", log.display())).unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let elan_s = elan.to_string_lossy().to_string();
    let env = [("ELAN_HOME", elan_s.as_str()), ("PATH", path.as_str())];
    let calls = || fs::read_to_string(&log).unwrap_or_default();

    // rupm new lean：預設用本機的 v4.37.0（不連網查最新版）
    let (ok, out) = rupm_env(&d, &reg, &["new", "lean", "demo"], &env);
    assert!(ok && out.contains("用本機的 Lean v4.37.0"), "{out}");
    let p = d.join("demo");
    assert_eq!(fs::read_to_string(p.join("lean-toolchain")).unwrap(), "leanprover/lean4:v4.37.0\n");

    // 釘的版本本機沒有（.lock 不算裝好）：執行 lake 前提醒；不是終端機就照常繼續
    fs::write(p.join("lean-toolchain"), "leanprover/lean4:v4.36.0\n").unwrap();
    let (ok, out) = rupm_env(&p, &reg, &["install", "lean:leanai"], &env);
    assert!(ok, "{out}");
    assert!(out.contains("專案釘的 Lean v4.36.0 本機沒有") && out.contains("rupm lean use-local"), "{out}");
    assert!(calls().contains("lake update"), "{}", calls());

    // use-local：elan override set 本機的版本，lean-toolchain 不變
    let (ok, out) = rupm_env(&p, &reg, &["lean", "use-local"], &env);
    assert!(ok && out.contains("lean-toolchain 還是 v4.36.0"), "{out}");
    assert!(calls().contains("elan override set leanprover/lean4:v4.37.0"), "{}", calls());
    assert_eq!(fs::read_to_string(p.join("lean-toolchain")).unwrap(), "leanprover/lean4:v4.36.0\n");

    // 有 override 之後（假的 elan 不會寫 settings.toml，這裡代寫）就不再提醒
    let canon = p.canonicalize().unwrap();
    fs::write(&settings, format!("default_toolchain = \"leanprover/lean4:stable\"\n[overrides]\n\"{}\" = \"leanprover/lean4:v4.37.0\"\n", canon.display())).unwrap();
    let (ok, out) = rupm_env(&p, &reg, &["remove", "leanai"], &env);
    assert!(ok && !out.contains("本機沒有"), "{out}");

    // --write：改寫 lean-toolchain，並取消 override
    let (ok, out) = rupm_env(&p, &reg, &["lean", "use-local", "--write"], &env);
    assert!(ok && out.contains("從 v4.36.0 改成 v4.37.0"), "{out}");
    assert_eq!(fs::read_to_string(p.join("lean-toolchain")).unwrap(), "leanprover/lean4:v4.37.0\n");
    assert!(calls().contains("elan override unset"), "{}", calls());
    let (ok, out) = rupm_env(&p, &reg, &["lean", "use-local"], &env);
    assert!(ok && out.contains("不必改"), "{out}");

    // 不是 Lean 專案的根目錄
    let (ok, out) = rupm_env(&d, &reg, &["lean", "use-local"], &env);
    assert!(!ok && out.contains("這裡沒有 lean-toolchain"), "{out}");
}

/// 2.12：use-local 之後依賴跟著換成跟本機版本相容的（本機 v4.2.0，專案釘 v4.1.0，依賴 tc 從 v1.0.0 換成 v1.1.0）
#[cfg(unix)]
#[test]
fn lean_local_deps() {
    use std::os::unix::fs::PermissionsExt;
    make_tc_repo();
    let reg = fake_registry();
    let d = tmpdir("leandeps");
    let elan = d.join("elan-home");
    fs::create_dir_all(elan.join("toolchains/leanprover--lean4---v4.2.0")).unwrap();
    fs::write(elan.join("settings.toml"), "default_toolchain = \"leanprover/lean4:stable\"\n").unwrap();
    let bin = d.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = d.join("calls.log");
    for t in ["elan", "lake"] {
        let f = bin.join(t);
        fs::write(&f, format!("#!/bin/sh\necho \"{t} $*\" >> '{}'\n", log.display())).unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let elan_s = elan.to_string_lossy().to_string();
    let env = [("ELAN_HOME", elan_s.as_str()), ("PATH", path.as_str())];
    let p = d.join("proj");
    fs::create_dir_all(&p).unwrap();
    fs::write(p.join("lean-toolchain"), "leanprover/lean4:v4.1.0\n").unwrap();
    let lakefile = format!(
        "name = \"demo\"\n\n[[require]]\nname = \"tc\"\ngit = \"file://{}\"\nrev = \"v1.0.0\"\n\n[[require]]\nname = \"other\"\ngit = \"file:///nope\"\nrev = \"main\"\n",
        tc_repo().display()
    );
    fs::write(p.join("lakefile.toml"), &lakefile).unwrap();

    // 預設（override）：只列出建議，不改 lakefile
    let (ok, out) = rupm_env(&p, &reg, &["lean", "use-local"], &env);
    assert!(ok, "{out}");
    assert!(out.contains("tc：v1.0.0 → v1.1.0") && out.contains("other：跟著分支 main") && out.contains("rupm lean use-local --write"), "{out}");
    assert_eq!(fs::read_to_string(p.join("lakefile.toml")).unwrap(), lakefile);

    // 有 override 之後，rupm install 照本機的 v4.2.0 挑版本
    let canon = p.canonicalize().unwrap();
    fs::write(elan.join("settings.toml"), format!("default_toolchain = \"leanprover/lean4:stable\"\n[overrides]\n\"{}\" = \"leanprover/lean4:v4.2.0\"\n", canon.display())).unwrap();
    let q = d.join("proj2");
    fs::create_dir_all(&q).unwrap();
    fs::write(q.join("lean-toolchain"), "leanprover/lean4:v4.1.0\n").unwrap();
    fs::write(q.join("lakefile.toml"), "name = \"demo2\"\n").unwrap();
    let (ok, out) = rupm_env(&q, &reg, &["install", "lean:tc", "--no-sync"], &env);
    assert!(ok && fs::read_to_string(q.join("lakefile.toml")).unwrap().contains("rev = \"v1.0.0\""), "沒有 override 照檔案：{out}");
    fs::write(elan.join("settings.toml"), format!("default_toolchain = \"leanprover/lean4:stable\"\n[overrides]\n\"{}\" = \"leanprover/lean4:v4.2.0\"\n", q.canonicalize().unwrap().display())).unwrap();
    let (ok, out) = rupm_env(&q, &reg, &["update", "tc", "--no-sync"], &env);
    assert!(ok && fs::read_to_string(q.join("lakefile.toml")).unwrap().contains("rev = \"v1.1.0\""), "有 override 照本機版本：{out}");

    // --write：改 lean-toolchain 與依賴版本，接著 lake update tc
    let (ok, out) = rupm_env(&p, &reg, &["lean", "use-local", "--write"], &env);
    assert!(ok, "{out}");
    assert_eq!(fs::read_to_string(p.join("lean-toolchain")).unwrap(), "leanprover/lean4:v4.2.0\n");
    let t = fs::read_to_string(p.join("lakefile.toml")).unwrap();
    assert_eq!(t, lakefile.replace("rev = \"v1.0.0\"", "rev = \"v1.1.0\""));
    assert!(out.contains("已更新 lakefile.toml 的 1 個依賴版本"), "{out}");
    assert!(fs::read_to_string(&log).unwrap().contains("lake update tc"));
}

/// 2.13：rupm run（[scripts]、lean_exe、專案的執行檔資料夾、結束碼）與 rupm run hf:… 改成 rupm chat 的提醒
#[cfg(unix)]
#[test]
fn run_command() {
    use std::os::unix::fs::PermissionsExt;
    let reg = fake_registry();
    let d = tmpdir("run");
    let bin = d.join("fakebin");
    fs::create_dir_all(&bin).unwrap();
    let log = d.join("calls.log");
    let exe = |f: &PathBuf, body: &str| {
        fs::write(f, body).unwrap();
        fs::set_permissions(f, fs::Permissions::from_mode(0o755)).unwrap();
    };
    exe(&bin.join("lake"), &format!("#!/bin/sh\necho \"lake $*\" >> '{}'\n", log.display()));
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let env = [("PATH", path.as_str())];
    let p = d.join("proj");
    fs::create_dir_all(p.join(".lake/build/bin")).unwrap();
    fs::write(p.join("rupm.toml"), "[scripts]\nhello = \"echo hi\"\nfail = \"exit 3\"\n").unwrap();
    fs::write(p.join("lakefile.toml"), "name = \"demo\"\n\n[[lean_exe]]\nname = \"gpt\"\nroot = \"Main\"\n").unwrap();
    exe(&p.join(".lake/build/bin/mytool"), "#!/bin/sh\necho \"mytool $1\"\n");

    // 不帶名稱：列出可以執行的
    let (ok, out) = rupm_env(&p, &reg, &["run"], &env);
    assert!(ok && out.contains("hello") && out.contains("echo hi") && out.contains("gpt"), "{out}");
    // [scripts]：多的參數接在後面（保留空白）
    let (ok, out) = rupm_env(&p, &reg, &["run", "hello", "a b", "--flag"], &env);
    assert!(ok && out.contains("hi a b --flag"), "{out}");
    // 結束碼照程式的
    let st = Command::new(env!("CARGO_BIN_EXE_rupm")).args(["run", "--no-sync", "fail"]).current_dir(&p).env("RUPM_LANG", "zh-TW").env("PATH", &path)
        .env("RUPM_HOME", std::env::temp_dir().join(format!("rupm-test-home-{}", std::process::id()))).status().unwrap();
    assert_eq!(st.code(), Some(3));
    // lean_exe：lake exe（參數原樣，包括 --）
    let (ok, out) = rupm_env(&p, &reg, &["run", "gpt", "--steps", "5"], &env);
    assert!(ok, "{out}");
    assert!(fs::read_to_string(&log).unwrap().contains("lake exe gpt --steps 5"));
    // PATH 加上 .lake/build/bin
    let (ok, out) = rupm_env(&p, &reg, &["run", "mytool", "x"], &env);
    assert!(ok && out.contains("mytool x"), "{out}");
    // 找不到
    let (ok, out) = rupm_env(&p, &reg, &["run", "no-such-thing"], &env);
    assert!(!ok && out.contains("找不到 no-such-thing"), "{out}");
    // rupm 的選項只認名稱前面的；不認得的報錯
    let (ok, out) = rupm_env(&p, &reg, &["run", "--bogus", "hello"], &env);
    assert!(!ok && out.contains("不認得的選項 --bogus"), "{out}");
    // 跟模型對話改名：提醒，然後照 rupm chat 執行（用不合法的模型名稱，不會真的下載或執行模型）
    let (ok, out) = rupm_env(&p, &reg, &["run", "hf:"], &env);
    assert!(!ok && out.contains("改成 rupm chat") && out.contains("模型要寫成 hf:owner/name"), "{out}");
}

/// 2.14：rupm x（假的 cargo / npx：Rust 裝到快取後直接用、挑程式；npm 交給 npx；結束碼照程式的）
#[cfg(unix)]
#[test]
fn x_command() {
    use std::os::unix::fs::PermissionsExt;
    let reg = fake_registry();
    let d = tmpdir("x");
    let bin = d.join("fakebin");
    fs::create_dir_all(&bin).unwrap();
    let log = d.join("calls.log");
    let exe = |f: &PathBuf, body: &str| {
        fs::write(f, body).unwrap();
        fs::set_permissions(f, fs::Permissions::from_mode(0o755)).unwrap();
    };
    // 假的 cargo install --quiet --root <dir> <crate>：在 <dir>/bin 放兩個程式
    exe(&bin.join("cargo"), &format!(
        "#!/bin/sh\necho \"cargo $*\" >> '{}'\nroot=$4\nmkdir -p \"$root/bin\"\nfor p in tool helper; do printf '#!/bin/sh\\necho \"%s $*\"\\nexit 7\\n' $p > \"$root/bin/$p\"; chmod 755 \"$root/bin/$p\"; done\n",
        log.display()
    ));
    exe(&bin.join("npx"), &format!("#!/bin/sh\necho \"npx $*\" >> '{}'\n", log.display()));
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let env = [("PATH", path.as_str())];

    // 好幾個程式又沒有同名的：報錯並列出
    let (ok, out) = rupm_env(&d, &reg, &["x", "rust:mytools"], &env);
    assert!(!ok && out.contains("helper") && out.contains("tool"), "{out}");
    assert!(fs::read_to_string(&log).unwrap().contains("cargo install --quiet --root"), "{out}");
    // 程式名稱寫在套件後面；參數原樣交給程式；結束碼照程式的
    let (ok, out) = rupm_env(&d, &reg, &["x", "rust:mytools", "tool", "a", "--b"], &env);
    assert!(!ok && out.contains("tool a --b"), "{out}");
    // 第二次不再 cargo install（快取）
    assert_eq!(fs::read_to_string(&log).unwrap().matches("cargo install").count(), 1);
    // --bin 放在套件前面
    let (_, out) = rupm_env(&d, &reg, &["x", "--bin", "helper", "rust:mytools", "z"], &env);
    assert!(out.contains("helper z"), "{out}");
    // npm：npx --yes 套件@版本 參數；--bin 用 --package
    let (ok, out) = rupm_env(&d, &reg, &["x", "npm:cowsay@1.6.0", "hi"], &env);
    assert!(ok, "{out}");
    let (ok, out) = rupm_env(&d, &reg, &["x", "--bin", "cowthink", "npm:cowsay", "hm"], &env);
    assert!(ok, "{out}");
    let calls = fs::read_to_string(&log).unwrap();
    assert!(calls.contains("npx --yes cowsay@1.6.0 hi") && calls.contains("npx --yes --package cowsay cowthink hm"), "{calls}");
    // 不支援的
    let (ok, out) = rupm_env(&d, &reg, &["x", "cpp:fmt"], &env);
    assert!(!ok && out.contains("rupm x 支援"), "{out}");
    let (ok, out) = rupm_env(&d, &reg, &["x"], &env);
    assert!(!ok && out.contains("用法：rupm x"), "{out}");
}

/// 2.15：rupm init（從現有的 manifest 產生 rupm.toml）與 rupm sync --frozen（只照 rupm.lock，不一致就失敗）
#[test]
fn init_and_frozen() {
    let reg = fake_registry();
    let d = tmpdir("init");
    fs::write(d.join("package.json"), r#"{"dependencies":{"hono":"^4.6.0","@scope/x":"1.0.0"},"devDependencies":{"local":"file:../l"}}"#).unwrap();
    fs::write(d.join("requirements.txt"), "requests==2.31.0\n# 註解\nnumpy>=1.26\nrich\n").unwrap();
    fs::write(d.join("Cargo.toml"), "[package]\nname = \"a\"\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }\nmine = { path = \"../mine\" }\n").unwrap();
    // 沒有 rupm.toml 時 sync 會提示 rupm init
    let (ok, out) = rupm(&d, &reg, &["sync"]);
    assert!(!ok && out.contains("rupm init"), "{out}");
    let (ok, out) = rupm(&d, &reg, &["init"]);
    assert!(ok && out.contains("7 個依賴"), "{out}");
    let t = fs::read_to_string(d.join("rupm.toml")).unwrap();
    for want in ["hono = \"^4.6.0\"", "\"@scope/x\" = \"1.0.0\"", "local = \"*\"", "requests = \"==2.31.0\"", "numpy = \">=1.26\"", "rich = \"*\"", "serde = \"1\""] {
        assert!(t.contains(want), "{want}\n{t}");
    }
    assert!(!t.contains("mine"), "{t}");
    let (ok, out) = rupm(&d, &reg, &["init"]);
    assert!(!ok && out.contains("--force"), "{out}");

    // --frozen：沒有 rupm.lock 就失敗
    let (ok, out) = rupm(&d, &reg, &["sync", "--frozen"]);
    assert!(!ok && out.contains("需要 rupm.lock"), "{out}");
    // npm、pip、Rust 的依賴已經在 manifest 裡：lock 沒有也算數
    fs::write(d.join("rupm.lock"), "version = 1\n").unwrap();
    let (ok, out) = rupm(&d, &reg, &["sync", "--frozen", "--no-sync"]);
    assert!(ok, "{out}");
    // rupm.toml 多了 lock 沒有的 Lean 依賴：失敗，也不去安裝
    fs::write(d.join("rupm.toml"), format!("{t}\n[lean]\nbatteries = \"*\"\n")).unwrap();
    let (ok, out) = rupm(&d, &reg, &["sync", "--frozen", "--no-sync"]);
    assert!(!ok && out.contains("lean:batteries") && out.contains("不在 rupm.lock"), "{out}");
    assert!(!d.join("lakefile.toml").exists() && !d.join("lakefile.lean").exists());
}
