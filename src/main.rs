//! rupm：Lean（lake）與 C/C++（conan / CMake FetchContent）的套件管理器；
//! Rust、npm、pip 已有完整的套件管理器，rupm 直接轉接 cargo / npm / pip。
#[macro_use]
mod i18n;
mod app;
mod audit;
mod clean;
mod docker;
mod langs;
mod sync;
mod template;
mod ghpkg;
mod git;
mod hf;
mod lean;
mod leanbin;
mod leanlib;
mod leantc;
mod runcmd;
mod xcmd;
mod lock;
mod manifest;
mod net;
mod project;
mod publish;
mod setup;

use manifest::*;
use serde_json::Value;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::{env, fs};

const ECOS: [&str; 8] = ["lean", "cpp", "rust", "npm", "pip", "app", "hf", "dataset"];

const HELP: &str = "rupm — 軟體套件、應用、硬體專案與 AI 模型的管理器（Lean、C/C++、Zig；Cloudflare、React、iOS 等應用；Verilog、Veryl；Hugging Face 模型；Rust、npm、pip、Go、Ruby 等轉接各自的工具）

用法：
  rupm search <關鍵字> [-e 語言] [-n 筆數] [--in name|desc] [--area app|hw|ai|all] [--task 任務]
                                            搜尋（預設搜軟體套件的全部語言，每種 10 筆；--in name 只搜名稱、desc 只搜說明；
                                            --area app 應用、hw 硬體專案、ai AI 模型、all 全部領域；
                                            --task 只看某個任務的 AI 模型，例如 text-generation、text-to-image；
                                            -e rust / npm / pip 時也列出 GitHub 上還沒發佈的，--published 只看已發佈、--unpublished 只看未發佈）
  rupm info <套件>                          套件的詳細資料與安裝方式
  rupm install <套件>[@版本]... [--no-sync] 安裝（寫進專案的 manifest 與 rupm.lock，再呼叫 lake / conan / cargo / npm / pip）
  rupm install                              照 rupm.lock 安裝（clone 專案後用這個，版本跟 lock 一樣）
  rupm install lean:<套件> --bin [名稱]      把 Lean 套件的執行檔（lean_exe）建置後裝到 ~/.local/bin（--to <資料夾> 換位置；
                                            名稱可逗號分隔多個或重複 --bin，不寫就裝全部）
  rupm remove lean:<套件> --bin              移除 --bin 裝的執行檔
  rupm install lean:<套件> --lib [模組]      建置後註冊到全域註冊表，任何目錄可 import（--force 覆蓋同名模組）
  rupm remove lean:<套件> --lib              解除全域註冊
  rupm list --lib                           列出全域註冊的 Lean 模組
  rupm lean-path <模組...> [--all]           輸出模組的 LEAN_PATH（給 leanbook 等工具呼叫）
  rupm lean-register <路徑> [模組...]        註冊本機 Lake 專案到全域註冊表（不經 GitHub）
  rupm remove <套件>... [--no-sync]         移除
  rupm list                                 列出目前專案的依賴與已安裝的應用
  rupm outdated                             列出有新版的依賴
  rupm serve [hf:模型] [--port 8080] [--quant Q4_K_M] [-- llama-server 的參數]
                                            用 llama.cpp 在本機提供 OpenAI 相容的 API（http://127.0.0.1:8080/v1）
  rupm chat [hf:模型] [提示詞] [-- llama-cli 的參數]  在終端機和模型對話；有提示詞就只回答一次（以前叫 rupm run hf:…）
  rupm update [套件...]                     升級（全部或指定的套件），並更新 rupm.lock
  rupm run <名稱或檔案> [參數...]           在專案的環境裡執行：rupm.toml 的 [scripts]、lean_exe（lake exe）、
                                            package.json 的 scripts、檔案（.lean、.py、.js…）或指令；
                                            rupm.toml 改過會先 rupm sync（--no-sync 不要，放在名稱前面）；不帶名稱就列出可以執行的
  rupm x <語言:套件>[@版本] [程式] [參數...]  不安裝、直接執行套件裡的程式（像 uvx、npx）：lean 建置到快取（建過就直接用）、
                                            npm 用 npx、pip 用 uvx（沒有就用快取的 venv）、rust 用 cargo install 到快取；
                                            套件有多個程式時寫程式名稱或 --bin <程式>（放在套件前面）
  rupm tree                                 依賴樹（rupm.lock 與 lake 的間接依賴）
  rupm doctor                               檢查需要的工具（lake、cmake、conan、npm、rucloud…）有沒有裝
  rupm clean [語言...] [--dry-run] [--yes]  清快取：沒在用的 Lean toolchain、elan 下載暫存、cargo / npm / pip 的快取、
                                            rupm 的原始碼與下載快取（先列出要刪什麼、問過才刪；不指定語言就問要清哪幾種；
                                            --dry-run 只列、--yes 不問）
  rupm setup [語言...] [--dry-run] [--yes] [--upgrade] [--sudo] [--manager auto|brew|apt|dnf|pacman|winget|script]
                                            安裝語言環境（elan、rustup、node、python、cmake、conan…）；不指定語言就問要裝哪些；
                                            預設用免 sudo 的官方 script，--sudo 才代跑需要 root 的系統安裝；
                                            --dry-run 只列、--yes 不問、--upgrade 已裝的也更新
  rupm new lean <名稱> [--toolchain v4.x.0]  建立 Lean 專案：預設用本機已經裝的版本（--toolchain latest 用網路上最新的正式版）
  rupm lean use-local [--write | --unset]   專案釘的 Lean 版本本機沒有時，改用本機的版本，不再下載，並檢查依賴有沒有相容的版本
                                            （預設用 elan override，只在這台電腦生效、只列出依賴的建議；
                                            --write 改寫 lean-toolchain 與 lakefile 的依賴版本；--unset 還原）
  rupm new lean-c <名稱>                    範本：Lean 呼叫 C（FFI），C 函式庫用 rupm 裝（見 rupm.toml）
  rupm new <語言> <名稱>                    描述檔語言的新專案（veryl new、zig init、go mod init…）
  rupm sync                                 依 rupm.toml 安裝各語言的依賴（有 rupm.lock 就照 lock 的版本）
  rupm sync --frozen                        給 CI：只照 rupm.lock 裝，不解析新版本；rupm.toml 有、lock 沒有，或跟 lock 不一致就失敗
  rupm init [--force]                       從目前資料夾的 lakefile、Cargo.toml、package.json、requirements.txt、rupm.lock 等產生 rupm.toml
  rupm langs                                列出支援的語言（描述檔加的 Veryl、Zig、Verilog、Go、Julia…）
  rupm audit                                用 OSV.dev 檢查依賴的已知漏洞（Cargo.lock、package-lock.json、
                                            requirements.txt、rupm.lock）；有漏洞時結束碼不是 0

Lean 版本相容：專案有 lean-toolchain 時，只裝 toolchain 相同的版本（沒有就用比專案舊的最新版並提醒，
      全都比專案新就說明要換哪個 toolchain）；也會提醒 mathlib、batteries 等共同依賴的版本不一致。
      執行 lake 前，專案釘的版本本機沒有（會下載 1～2 GB）時先提醒。
版本：Lean、C/C++ 預設裝最新的穩定版 tag（沒有 tag 就用預設分支），寫進 manifest 的同時把 commit 記在 rupm.lock；
      C/C++ 的 FetchContent 直接用 commit（GIT_TAG <SHA>），之後上游改了也不影響。
      lean:batteries@v4.15.0、cpp:fmt@11.0.2、app:friendbook@main、rust:serde@1.0、pip:requests@2.32.3

收錄自己的專案（專案留在 GitHub，rupm 只登記位置）：
  rupm login [--token <GitHub token>]       登入（預設用 gh auth token，沒有 gh 就貼 personal access token）
  rupm logout / rupm whoami
  rupm publish [lean|cpp|app] [--name 名稱 | --github] [--path 子資料夾] [--branch 分支] [--repo owner/repo]
                                            在 repo（或它的子資料夾）裡執行：收錄目前的專案；
                                            名稱重複時換 --name，或 --github 用 owner/repo[/路徑] 當名稱
  rupm unpublish <語言:名稱>                 移除自己收錄的套件

Cloudflare 應用（Cloudflare Workers / rucloud）：
  rupm search blog --area app               搜尋應用（-e app 只搜 Cloudflare 應用）
  rupm install veryl:<套件>                 加到 Veryl.toml 的 [dependencies]，再 veryl update
  rupm install zig:<套件>                   zig fetch --save（寫進 build.zig.zon）
  rupm install verilog:<IP>                 下載到 ip/<名稱>，HDL 檔案列進 ip/rupm.f（模擬、合成用 -f ip/rupm.f）
  rupm install arduino:ArduinoJson         arduino-cli lib install；pio:owner/名稱 用 pio pkg install（platformio.ini）
  rupm install go:github.com/gin-gonic/gin  go get；julia:<套件> 用 Pkg.add
  rupm install app:friendbook               下載應用資料夾，npm install / build，再 rucloud deploy
  rupm install https://github.com/ccc-claude-opus/rucloud/tree/main/apps/friendbook
  rupm remove app:friendbook                rucloud delete（--purge 連資料一起刪）
  rupm install docker:<名稱>                下載 Docker Compose 專案，compose up -d --build（docker:owner/repo[/子資料夾] 也可）
  rupm install docker:image:<image>[@tag]   拉單一 image 並啟動容器（--app 名稱、--port 8080:80 可重複）
  rupm docker up|down|ps|logs|restart|pull|exec|inspect [名稱]
                                            管理 compose 專案（不給名稱就用目前目錄）
  rupm remove docker:<名稱>                 compose down（--purge 連 volume 與資料夾一起刪）
  rupm update app:friendbook                下載新版、重新部署（D1、KV、R2 的資料保留）
  rupm search markdown -e npm --unpublished  GitHub 上還沒發佈到 npm 的套件；rupm install npm:owner/repo 直接從 GitHub 安裝
  rupm search qwen --area ai                搜尋 Hugging Face 的模型（--task text-generation 只看文字生成）
  rupm install hf:Qwen/Qwen3-0.6B           hf download 到 Hugging Face 快取，rupm.lock 記下 commit
                                            （--to models/qwen 改放進專案的資料夾；@分支或 commit 指定版本）
  rupm update hf:Qwen/Qwen3-0.6B            分支有新的 commit 就重新下載
  rupm install hf:Qwen/Qwen3-0.6B-GGUF      GGUF 模型只下載一個量化版本（預設 Q4_K_M，--quant Q8_0 指定）
  rupm serve hf:Qwen/Qwen3-0.6B-GGUF        llama-server（需要 llama.cpp：brew install llama.cpp）；沒有 GGUF 的模型自動找 <名稱>-GGUF
  rupm chat hf:Qwen/Qwen3-0.6B-GGUF 你好    llama-cli
  rupm install dataset:rajpurkar/squad      Hugging Face 資料集（hf download --repo-type dataset）
  rupm install https://huggingface.co/Qwen/Qwen3-0.6B-GGUF   也可以直接貼 Hugging Face 的網址
    安裝時自動準備資源：schema.sql 轉成 D1 migrations；.dev.vars.example 列出的 secrets 逐一詢問
    （或用環境變數 RUPM_SECRET_<名稱>）
    --to <資料夾>      下載到哪裡（預設 ./<名稱>）
    --app <名稱>       部署用的應用名稱（預設用套件名稱）
    --admin <網址>     rucloud 管理埠（預設 http://127.0.0.1:8799；也可用環境變數 RUCLOUD_ADMIN，
                       token 用 RUCLOUD_ADMIN_TOKEN）
    --wrangler         改用 npx wrangler deploy 部署到 Cloudflare
    --no-sync          只下載，不建置也不部署

<套件> 的寫法：
  lean:mathlib  cpp:fmt  rust:serde  npm:react  pip:requests   指定語言
  mathlib                                                      依目前目錄的專案判斷語言
  github:owner/repo 或 https://github.com/owner/repo            不在索引裡的 GitHub 套件（Lean / C/C++）
  app:owner/repo/子資料夾 或 https://github.com/o/r/tree/分支/子資料夾   不在索引裡的 Cloudflare 應用
  hf:owner/模型                                                Hugging Face 的模型

語言：lean（lakefile.toml / lakefile.lean）、cpp（conanfile.txt 或 cmake/rupm-deps.cmake）、
      rust（cargo add）、npm（npm install）、pip（pip install，有 requirements.txt 會一併寫入）、
      app（Cloudflare Workers / rucloud 應用）、hf（Hugging Face 模型，需要 hf：pip install -U huggingface_hub）

--no-sync    只改 manifest，不執行 lake update / conan install
環境變數 RUPM_REGISTRY：rupm 索引網站（預設 https://rupm.rucloud.cc）
環境變數 RUPM_LANG：訊息的語言（zh-TW、zh-CN、en；沒設就看 LC_ALL、LANG，中文以外的用英文）
安裝 Lean / C/C++ / 應用成功後，rupm 會告訴索引網站「哪個套件被安裝了一次」（只有語言與名稱，用來算安裝次數）；
設 RUPM_NO_TELEMETRY=1 或 DO_NOT_TRACK=1 就不送
";

fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + usize::from(a[i - 1] != b[j - 1])));
        }
        prev = cur;
    }
    prev[b.len()]
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // 錯誤訊息翻譯過再印（中文用全形冒號）
            eprintln!("rupm{}{}", i18n::colon(), i18n::tr(&e));
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    // 全域旗標寫在指令前也可以：rupm --no-sync install rust:itoa → 移到指令後
    const GLOBAL: &[&str] = &["--no-sync", "--frozen", "--force", "--dry-run", "--yes", "--purge", "--wrangler"];
    if args.len() > 1 && GLOBAL.contains(&args[0].as_str()) && !args[1].starts_with('-') {
        let mut a = vec![args[1].clone(), args[0].clone()];
        a.extend_from_slice(&args[2..]);
        return run(&a);
    }
    let Some(cmd) = args.first() else {
        print!("{}", i18n::help(HELP));
        return Ok(());
    };
    // rupm run：在專案的環境裡執行，名稱後面的參數原樣交給程式（不經過 rupm 的選項解析）。
    // 跟模型對話改名 rupm chat；rupm run hf:… 還是可以用，提醒改用 rupm chat
    if cmd == "run" {
        let rest = &args[1..];
        if rest.iter().find(|a| !a.starts_with('-')).is_some_and(|m| m.starts_with("hf:") || hf::parse_url(m).is_some()) {
            esay!("提醒：跟模型對話改成 rupm chat（rupm run 改成執行專案的指令）");
            let mut a = args.to_vec();
            a[0] = "chat".into();
            return run(&a);
        }
        let code = runcmd::run(rest)?;
        if code != 0 {
            std::process::exit(code);
        }
        return Ok(());
    }
    // rupm x：不安裝、直接執行套件裡的程式（像 uvx）；套件後面的參數原樣交給程式
    if cmd == "x" {
        let code = xcmd::x(&args[1..])?;
        if code != 0 {
            std::process::exit(code);
        }
        return Ok(());
    }
    // `--` 之後的參數原樣交給 llama.cpp（rupm serve / rupm chat）
    let (rest, extra): (&[String], &[String]) = match args[1..].iter().position(|a| a == "--") {
        Some(i) => (&args[1..1 + i], &args[2 + i..]),
        None => (&args[1..], &[]),
    };
    let flag = |f: &str| rest.iter().any(|a| a == f);
    let multi = |rest: &[String], name: &str| -> Vec<String> {
        rest.iter()
            .enumerate()
            .filter(|(_, a)| a.as_str() == name)
            .filter_map(|(i, _)| rest.get(i + 1).cloned())
            .collect()
    };
    let opt = |short: &str, long: &str| {
        rest.iter().position(|a| a == short || a == long).and_then(|i| rest.get(i + 1)).cloned()
    };
    // --bin 後面接的如果不是套件寫法（不含 :、不是 -- 開頭），就是只裝這些 lean_exe（可逗號分隔、可重複 --bin）
    let mut exes: Vec<String> = vec![];
    let mut consumed = vec![false; rest.len()];
    let mut lib_modules: Vec<String> = vec![];
    for (i, a) in rest.iter().enumerate() {
        if a == "--lib" {
            if let Some(v) = rest.get(i + 1) {
                if !v.starts_with('-') && !v.contains(':') {
                    lib_modules.extend(v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
                    consumed[i + 1] = true;
                }
            }
        }
        if a == "--bin" {
            if let Some(v) = rest.get(i + 1) {
                if !v.starts_with('-') && !v.contains(':') {
                    exes.extend(v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
                    consumed[i + 1] = true;
                }
            }
        }
    }
    let positional: Vec<&String> = {
        let mut v = vec![];
        let mut skip = false;
        for (i, a) in rest.iter().enumerate() {
            if consumed[i] {
                skip = false;
            } else if skip {
                skip = false;
            } else if matches!(a.as_str(), "-e" | "--eco" | "-n" | "--limit" | "--to" | "--app" | "--admin" | "--name" | "--path" | "--branch" | "--repo" | "--token" | "--toolchain" | "--in" | "--area" | "--task" | "--quant" | "--port" | "--volume" | "--env" | "--host" | "--manager") {
                skip = true;
            } else if !a.starts_with("--") {
                v.push(a);
            }
        }
        v
    };
    let sync = !flag("--no-sync");
    let opts = app::AppOpts {
        sync,
        to: opt("--to", "--to"),
        app: opt("--app", "--app"),
        admin: opt("--admin", "--admin"),
        wrangler: flag("--wrangler"),
        purge: flag("--purge"),
        quant: opt("--quant", "--quant"),
        bin: flag("--bin"),
        exe: exes,
        lib: flag("--lib"),
        lib_modules,
        force: flag("--force"),
        ports: multi(&rest, "--port"),
        volumes: multi(&rest, "--volume"),
        envs: multi(&rest, "--env"),
    };
    if rest.iter().any(|a| a == "--help" || a == "-h") && !matches!(cmd.as_str(), "-h" | "--help" | "help") {
        let help = i18n::help(HELP);
        let lines: Vec<&str> = help.lines().filter(|l| l.contains(&format!("rupm {cmd}"))).collect();
        if lines.is_empty() {
            print!("{help}");
        } else {
            for l in lines {
                say!("{l}");
            }
            say!("\n完整用法：rupm --help");
        }
        return Ok(());
    }
    match cmd.as_str() {
        "-h" | "--help" | "help" => {
            print!("{}", i18n::help(HELP));
            Ok(())
        }
        "-V" | "--version" | "version" => {
            say!("rupm {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "search" | "s" => {
            if positional.is_empty() {
                return Err("用法：rupm search <關鍵字> [-e 語言]".into());
            }
            let q = positional.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
            let limit = match opt("-n", "--limit") {
                Some(n) => n.parse::<usize>().ok().filter(|v| *v > 0).ok_or_else(|| format!("-n 要是正整數，收到 {n}"))?,
                None => 10,
            };
            let scope = opt("--in", "--in").unwrap_or_else(|| "all".into());
            if !matches!(scope.as_str(), "all" | "name" | "desc") {
                return Err(format!("--in 只能是 all（名稱與說明）、name（只搜名稱）或 desc（只搜說明），收到 {scope}"));
            }
            let task = opt("--task", "--task").unwrap_or_default();
            // --task 只對 AI 模型有意義：沒指定領域就搜 AI 模型
            let area = opt("--area", "--area").unwrap_or_else(|| if task.is_empty() { "lib".into() } else { "ai".into() });
            if area != "all" && !AREAS.iter().any(|(a, _)| *a == area) {
                return Err(format!("--area 只能是 all、lib（軟體套件）、app（應用）、hw（硬體專案）或 ai（AI 模型），收到 {area}"));
            }
            let ecos: Vec<String> = match opt("-e", "--eco") {
                Some(e) if e != "all" => vec![check_eco(&e)?],
                // 全部：一個領域（--area，預設 lib）裡內建的加上索引裡的描述檔語言
                // （轉接的 Go、Julia 用 -e 指定，避免每次都用到 GitHub 搜尋的額度）
                _ => all_ecos()
                    .into_iter()
                    .filter(|e| ECOS.contains(e) || indexed_eco(e) || eco_area(e) != "lib")
                    .filter(|e| area == "all" || eco_area(e) == area)
                    .map(String::from)
                    .collect(),
            };
            if ecos.is_empty() {
                say!("這個領域還沒有可以搜尋的來源");
                return Ok(());
            }
            // 2.6：Rust、npm、Python 的來源。指定 -e 時預設 all（加上 GitHub 上還沒發佈的），全部語言一起搜時只搜官方 registry
            let src = if flag("--unpublished") {
                "unpublished"
            } else if flag("--published") || opt("-e", "--eco").is_none_or(|e| e == "all") {
                "published"
            } else {
                "all"
            };
            cmd_search(&q, &ecos, limit, &scope, &task, src)
        }
        "info" | "show" => {
            let p = positional.first().ok_or("用法：rupm info <套件>")?;
            cmd_info(&parse_spec(p)?)
        }
        "install" | "add" | "i" => {
            if positional.is_empty() {
                return project::restore(&opts);
            }
            for p in &positional {
                let spec = parse_spec(p)?;
                cmd_install(&spec, &opts)?;
                if indexed_eco(&spec.eco) {
                    let name = spec.app.as_ref().map(|a| a.path.rsplit('/').next().unwrap_or("").to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| spec.name.clone());
                    net::report_install(&spec.eco, &name);
                }
            }
            Ok(())
        }
        "remove" | "rm" | "uninstall" => {
            if positional.is_empty() {
                return Err("用法：rupm remove <語言:套件>... [--bin|--lib]（旗標放在套件後面，例如 rupm remove lean:leanbook --lib）".into());
            }
            for p in &positional {
                cmd_remove(&parse_spec(p)?, &opts)?;
            }
            Ok(())
        }
        "list" | "ls" => if flag("--lib") { leanlib::list() } else { cmd_list() },
        "lean-path" => leanlib::lean_path(&positional.iter().map(|s| s.to_string()).collect::<Vec<_>>(), flag("--all")),
        "lean-register" => {
            let dir = positional.first().ok_or("用法：rupm lean-register <本機 Lake 專案路徑> [模組...] [--force]")?;
            let mods: Vec<String> = positional[1..].iter().flat_map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty())).collect();
            leanlib::register_local(dir, &mods, flag("--force"), flag("--no-build"))
        }
        "outdated" => project::outdated(),
        "serve" => {
            let model = positional.first().map(|m| model_id(m)).transpose()?;
            let host = opt("--host", "--host").unwrap_or_else(|| "127.0.0.1".into());
            let port = opt("--port", "--port").unwrap_or_else(|| "8080".into());
            hf::serve(model.as_deref(), opt("--quant", "--quant").as_deref(), &host, &port, extra)
        }
        "chat" => {
            let model = positional.first().map(|m| model_id(m)).transpose()?;
            let prompt = (positional.len() > 1).then(|| positional[1..].iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" "));
            hf::run(model.as_deref(), opt("--quant", "--quant").as_deref(), prompt.as_deref(), extra)
        }
        "update" | "up" | "upgrade" => project::update(&positional.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &opts),
        "tree" => project::tree(),
        "lean" => match positional.as_slice() {
            [s] if s.as_str() == "use-local" => leantc::use_local(flag("--write"), flag("--unset"), !flag("--no-sync")),
            _ => Err("用法：rupm lean use-local [--write | --unset]".into()),
        },
        "doctor" => project::doctor(),
        "docker" | "compose" => match positional.as_slice() {
            [action, rest @ ..] => docker::lifecycle(action, rest.first().map(|s| s.as_str()), &rest.iter().skip(1).map(|s| s.to_string()).collect::<Vec<_>>()),
            _ => Err("用法：rupm docker up|down|ps|logs|restart|pull|exec|inspect [名稱]".into()),
        },
        "clean" | "gc" => clean::clean(&positional.iter().map(|s| s.to_string()).collect::<Vec<_>>(), flag("--dry-run"), flag("--yes")),
        "setup" | "env" => setup::setup(
            &positional.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            flag("--dry-run"),
            flag("--yes"),
            flag("--upgrade"),
            flag("--sudo"),
            opt("--manager", "--manager").as_deref(),
        ),
        "audit" => audit::audit(),
        "sync" => crate::sync::sync(&opts, flag("--frozen")),
        "init" => crate::sync::init(flag("--force")),
        "langs" | "languages" => {
            // 依領域分組：內建的語言在前，描述檔（langs/*.toml，也讀 ~/.rupm/langs/）在後
            let all = langs::all();
            for (area, label) in AREAS {
                say!("\x1b[1m{}\x1b[0m（{area}）", i18n::tr(label));
                let builtin: Vec<&str> = ECOS.iter().copied().filter(|e| eco_area(e) == area).collect();
                if !builtin.is_empty() {
                    say!("  內建：{}", builtin.join("、"));
                }
                let mut n = builtin.len();
                for l in all.iter().filter(|l| l.area() == area) {
                    n += 1;
                    let kind = i18n::tr(if l.kind == "indexed" { "rupm 索引" } else { "轉接" });
                    let alias = if l.aliases.is_empty() { String::new() } else { i18n::tr(&format!("（別名 {}）", l.aliases.join("、"))) };
                    let cat = l.category.as_deref().unwrap_or("-");
                    say!("  {:<8} {:<24} {cat:<10} {kind:<8} {:<16} {}{alias}", l.id, l.label, l.manifest, l.tool.as_deref().unwrap_or("-"));
                }
                if n == 0 {
                    say!("  （即將推出）");
                }
            }
            Ok(())
        }
        "new" => match positional.as_slice() {
            [kind, name] if template::get(kind).is_some() => template::create(template::get(kind).unwrap(), name, opt("--toolchain", "--toolchain")),
            [eco, name] => match langs::get(&check_eco(eco)?) {
                Some(l) => langs::new_project(l, name),
                None => project::new_project(&check_eco(eco)?, name, opt("--toolchain", "--toolchain")),
            },
            _ => Err("用法：rupm new lean <名稱> [--toolchain v4.x.0]、rupm new lean-c <名稱>、rupm new <語言> <名稱>".into()),
        },
        "login" => publish::login(opt("--token", "--token")),
        "logout" => publish::logout(),
        "whoami" => publish::whoami(),
        "publish" => publish::publish(&publish::PublishOpts {
            eco: positional.first().map(|e| check_eco(e)).transpose()?,
            name: opt("--name", "--name"),
            github: flag("--github"),
            path: opt("--path", "--path"),
            branch: opt("--branch", "--branch"),
            repo: opt("--repo", "--repo"),
        }),
        "unpublish" => {
            let p = positional.first().ok_or("用法：rupm unpublish <語言:名稱>")?;
            let (e, n) = p.split_once(':').ok_or("要寫成 語言:名稱，例如 rupm unpublish lean:mylib")?;
            publish::unpublish(&check_eco(e)?, n)
        }
        other => {
            const CMDS: &[&str] = &["search", "info", "install", "remove", "list", "outdated", "update", "run", "x", "tree", "doctor", "clean", "setup", "new", "sync", "init", "langs", "audit", "docker", "serve", "chat", "publish", "login", "whoami"];
            let near = CMDS.iter().min_by_key(|c| edit_distance(other, c)).filter(|c| edit_distance(other, c) <= 2);
            match near {
                Some(c) => Err(format!("不認識的指令 {other}，你是不是指 rupm {c}？（rupm --help 看用法）")),
                None => Err(format!("不認識的指令 {other}（rupm --help 看用法）")),
            }
        }
    }
}

pub(crate) fn check_eco(e: &str) -> Result<String, String> {
    let e = match e {
        "c" | "c++" | "cxx" | "conan" => "cpp",
        "lake" => "lean",
        "cargo" | "crates" => "rust",
        "node" | "js" => "npm",
        "python" | "py" | "pypi" => "pip",
        "apps" | "worker" | "workers" | "cloudflare" | "cf" | "rucloud" | "wrangler" => "app",
        "huggingface" | "hugging-face" => "hf",
        "model" | "models" | "weights" | "ai" => "model",
        "datasets" | "hf-dataset" => "dataset",
        e => e,
    };
    if ECOS.contains(&e) {
        return Ok(e.to_string());
    }
    match langs::get(e) {
        Some(l) => Ok(l.id.clone()),
        None => Err(format!("不支援的語言 {e}（可用：{}）", all_ecos().join("、"))),
    }
}

/// 所有語言：內建的加上描述檔（langs/*.toml）的
/// 領域（2.0）：lib 軟體套件、app 應用、hw 硬體專案、ai AI 模型、data 資料集
pub(crate) const AREAS: [(&str, &str); 5] = [("lib", "軟體套件"), ("app", "應用"), ("hw", "硬體專案"), ("ai", "AI 模型"), ("data", "資料集")];

/// 語言屬於哪個領域
pub(crate) fn eco_area(eco: &str) -> &'static str {
    match eco {
        "app" => "app",
        "hf" | "dataset" => "ai",
        e => match langs::get(e).map(|l| l.area().to_string()).as_deref() {
            Some("app") => "app",
            Some("hw") => "hw",
            Some("ai") => "ai",
            Some("data") => "data",
            _ => "lib",
        },
    }
}

pub(crate) fn all_ecos() -> Vec<&'static str> {
    ECOS.iter().copied().chain(langs::ids()).collect()
}

/// 套件在 rupm 索引裡的語言（安裝次數、rupm.lock 都記錄）
pub(crate) fn indexed_eco(eco: &str) -> bool {
    matches!(eco, "lean" | "cpp" | "app") || langs::get(eco).is_some_and(|l| l.kind == "indexed")
}

// ---------------------------------------------------------------- 套件寫法

#[derive(Debug)]
pub(crate) struct Spec {
    pub eco: String,
    pub name: String,
    /// github:owner/repo 的 owner/repo
    pub github: Option<String>,
    /// Cloudflare 應用在 GitHub 上的位置（app:owner/repo/路徑 或網址）
    pub app: Option<app::Source>,
    /// 名稱後面的 @版本（tag、分支、commit、版本號或版本範圍）
    pub version: Option<String>,
}

/// 依目前目錄的檔案判斷是哪一種專案
pub(crate) fn detect_ecos(dir: &Path) -> Vec<&'static str> {
    let has = |f: &str| dir.join(f).exists();
    let mut v = vec![];
    if has("lakefile.toml") || has("lakefile.lean") {
        v.push("lean");
    }
    if has("conanfile.txt") || has("conanfile.py") || has("CMakeLists.txt") {
        v.push("cpp");
    }
    if has("Cargo.toml") {
        v.push("rust");
    }
    if has("package.json") {
        v.push("npm");
    }
    if has("requirements.txt") || has("pyproject.toml") || has("setup.py") {
        v.push("pip");
    }
    v.extend(langs::detect(dir));
    v
}

fn guess_eco(what: &str, allowed: &[&str]) -> Result<String, String> {
    let found: Vec<&str> = detect_ecos(Path::new(".")).into_iter().filter(|e| allowed.contains(e)).collect();
    match found.as_slice() {
        [one] => Ok(one.to_string()),
        [] => Err(format!("看不出目前目錄是哪種專案，請加上語言前綴，例如 lean:{what} 或 cpp:{what}")),
        many => Err(format!("目前目錄同時有 {} 的專案，請加上語言前綴，例如 {}:{what}", many.join("、"), many[0])),
    }
}

pub(crate) fn parse_spec(s: &str) -> Result<Spec, String> {
    // 名稱@版本（網址裡不會有 @）
    if let Some((n, v)) = s.rsplit_once('@').filter(|(n, v)| !n.is_empty() && !v.is_empty() && !v.contains('/')) {
        let mut spec = parse_spec_name(n)?;
        spec.version = Some(v.to_string());
        return Ok(spec);
    }
    parse_spec_name(s)
}

/// rupm serve / run 的模型：hf:owner/name、owner/name 或 Hugging Face 的網址
fn model_id(s: &str) -> Result<String, String> {
    if let Some((k, id)) = hf::parse_url(s) {
        return if k == hf::Kind::Model { Ok(id) } else { Err(format!("{s} 是資料集，不是模型")) };
    }
    let id = s.strip_prefix("hf:").unwrap_or(s);
    if hf::valid_id(id) { Ok(id.to_string()) } else { Err(format!("模型要寫成 hf:owner/name（收到 {s}）")) }
}

fn parse_spec_name(s: &str) -> Result<Spec, String> {
    // Hugging Face 的網址：模型或資料集
    if let Some((k, id)) = hf::parse_url(s) {
        let eco = if k == hf::Kind::Model { "hf" } else { "dataset" };
        return Ok(Spec { eco: eco.into(), name: id, github: None, app: None, version: None });
    }
    // docker:owner/repo/路徑 是 GitHub 上的 compose 專案（docker:<名稱> 是索引裡的）
    if let Some(n) = s.strip_prefix("docker:").or_else(|| s.strip_prefix("compose:"))
        && n.contains('/')
        && let Some(src) = app::parse_source(n)
    {
        return Ok(Spec { eco: "docker".into(), name: n.to_string(), github: None, app: Some(src), version: None });
    }
    // GitHub 上的子資料夾（…/tree/分支/路徑 或 github:owner/repo/路徑）一定是 Cloudflare 應用
    let is_url = s.starts_with("https://github.com/") || s.starts_with("github.com/") || s.starts_with("github:");
    if let Some(src) = s.strip_prefix("app:").map(|n| (n, true)).or(Some((s, is_url))).filter(|(_, ok)| *ok).and_then(|(n, _)| app::parse_source(n)) {
        if s.starts_with("app:") || !src.path.is_empty() || src.branch.is_some() {
            return Ok(Spec { eco: "app".into(), name: s.strip_prefix("app:").unwrap_or(s).to_string(), github: None, app: Some(src), version: None });
        }
    }
    let gh = s
        .strip_prefix("github:")
        .or_else(|| s.strip_prefix("https://github.com/"))
        .or_else(|| s.strip_prefix("github.com/"));
    if let Some(full) = gh {
        let full = full.trim_end_matches('/').trim_end_matches(".git");
        if full.split('/').count() != 2 {
            return Err(format!("GitHub 套件要寫成 github:owner/repo（收到 {s}）"));
        }
        let allowed: Vec<&str> = all_ecos().into_iter().filter(|e| *e != "app" && indexed_eco(e)).collect();
        let eco = guess_eco(full, &allowed)?;
        return Ok(Spec { eco, name: full.to_string(), github: Some(full.to_string()), app: None, version: None });
    }
    if let Some((e, n)) = s.split_once(':') {
        if let Ok(eco) = check_eco(e) {
            return Ok(Spec { eco, name: n.to_string(), github: None, app: None, version: None });
        }
    }
    Ok(Spec { eco: guess_eco(s, &all_ecos())?, name: s.to_string(), github: None, app: None, version: None })
}

// ---------------------------------------------------------------- 指令

fn human(n: u64) -> String {
    match n {
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 1_000 => format!("{:.1}k", n as f64 / 1e3),
        n => n.to_string(),
    }
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() > n { s.chars().take(n - 1).collect::<String>() + "…" } else { s.to_string() }
}

fn cmd_search(q: &str, ecos: &[String], limit: usize, scope: &str, task: &str, src: &str) -> Result<(), String> {
    // 各語言平行查
    let handles: Vec<_> = ecos
        .iter()
        .map(|e| {
            let (e, q, scope, task, src) = (e.clone(), q.to_string(), scope.to_string(), task.to_string(), src.to_string());
            std::thread::spawn(move || (e.clone(), net::search(&e, &q, limit, &scope, &task, &src)))
        })
        .collect();
    let mut total = 0;
    let mut errors = 0;
    for h in handles {
        let (eco, res) = h.join().map_err(|_| "搜尋執行緒失敗")?;
        match res {
            Err(e) => {
                errors += 1;
                esay!("[{eco}] 錯誤：{e}");
            }
            Ok(hits) if hits.is_empty() => {}
            Ok(hits) => {
                say!("\x1b[1m{eco}\x1b[0m（{} 筆）", hits.len());
                for h in hits {
                    total += 1;
                    let pop = match (h.stars, h.downloads) {
                        // AI 模型：下載數比按讚數有意義
                        (_, Some(d)) if h.eco == "hf" || h.eco == "dataset" => format!("↓{}", human(d)),
                        (Some(s), _) => format!("★{}", human(s)),
                        (_, Some(d)) => format!("↓{}", human(d)),
                        _ => String::new(),
                    };
                    let ver = if h.version.is_empty() || h.eco == "hf" || h.eco == "dataset" { String::new() } else { format!(" {}", h.version) };
                    // 2.6：GitHub 上還沒發佈的
                    let tag = if h.unpublished { i18n::tr("\x1b[33m[未發佈]\x1b[0m ") } else { String::new() };
                    say!("  {:<32} {:>7}  {tag}{}", format!("{}:{}{ver}", h.eco, h.name), pop, cut(&h.description, 60));
                }
            }
        }
    }
    if total == 0 {
        say!("找不到符合「{q}」的套件");
    }
    if errors > 0 && (total == 0 || !task.is_empty() || ecos.len() == 1) {
        return Err(format!("{errors} 個來源搜尋失敗（見上面的錯誤）"));
    }
    Ok(())
}

pub(crate) fn fetch_pkg(spec: &Spec) -> Result<Value, String> {
    if spec.eco == "docker"
        && let Some(src) = &spec.app
    {
        let mut v = app_pkg(src)?;
        v["eco"] = Value::String("docker".into());
        return Ok(v);
    }
    if let Some(src) = &spec.app {
        return app_pkg(src);
    }
    if let Some(full) = &spec.github {
        return github_pkg(&spec.eco, full);
    }
    net::info(&spec.eco, &spec.name)?.ok_or_else(|| {
        let hint = match spec.eco.as_str() {
            "lean" => "；不在 rupm 索引裡的 Lean 套件可以用 lean:owner/name（Reservoir）或 github:owner/repo",
            "cpp" => "；不在 rupm 索引裡的 C/C++ 套件可以用 github:owner/repo",
            "app" => "；不在 rupm 索引裡的應用可以用 app:owner/repo/子資料夾 或 GitHub 網址",
            "docker" => "；不在 rupm 索引裡的 compose 專案可以用 docker:owner/repo/子資料夾",
            _ => "",
        };
        format!("找不到套件 {}:{}{hint}", spec.eco, spec.name)
    })
}

/// Cloudflare 應用：先查索引（owner/repo/子資料夾），沒有的話直接用 GitHub 的位置
fn app_pkg(src: &app::Source) -> Result<Value, String> {
    let key = if src.path.is_empty() { src.repo.clone() } else { format!("{}/{}", src.repo, src.path) };
    if let Ok(Some(v)) = net::info("app", &key) {
        let same_branch = src.branch.as_deref().is_none_or(|b| v["install"]["branch"].as_str() == Some(b));
        if same_branch && v["install"]["path"].as_str().unwrap_or("") == src.path {
            return Ok(v);
        }
    }
    let gh = net::github_repo(&src.repo);
    let branch = src.branch.clone().or_else(|| gh.as_ref().and_then(|r| r["default_branch"].as_str()).map(String::from)).unwrap_or_else(|| "main".into());
    let desc = gh.as_ref().and_then(|r| r["description"].as_str()).unwrap_or("");
    Ok(app::record(src, &branch, desc))
}

/// 不在索引裡的 GitHub repo → 跟索引一樣格式的記錄
fn github_pkg(eco: &str, full: &str) -> Result<Value, String> {
    // 先看索引裡有沒有（用 owner/repo 查）
    if let Ok(Some(mut v)) = net::info(eco, full) {
        // 明確寫 github: 就用 GitHub 上的原始碼（C/C++ 不走 ConanCenter，改用 CMake FetchContent）
        if eco == "cpp" && v["install"]["git"].is_string() {
            v["install"]["conan"] = Value::Null;
        }
        return Ok(v);
    }
    let repo = net::github_repo(full);
    let branch = repo.as_ref().and_then(|r| r["default_branch"].as_str()).unwrap_or("main").to_string();
    let git = format!("https://github.com/{full}");
    let short = full.split('/').nth(1).unwrap_or(full).to_string();
    let desc = repo.as_ref().and_then(|r| r["description"].as_str()).unwrap_or("").to_string();
    if langs::get(eco).is_some() {
        return Ok(serde_json::json!({"eco": eco, "name": short.to_lowercase(), "repo": full, "description": desc, "install": {"git": git, "branch": branch}}));
    }
    Ok(if eco == "lean" {
        let name = net::lake_name_from_github(full, &branch)
            .ok_or_else(|| format!("{full} 沒有 lakefile.toml / lakefile.lean，不是 Lean 套件"))?;
        serde_json::json!({"eco": "lean", "name": name, "repo": full, "description": desc, "reservoir": false,
            "install": {"lake": name, "git": git, "rev": branch}})
    } else {
        serde_json::json!({"eco": "cpp", "name": short.to_lowercase(), "repo": full, "description": desc, "conan": false,
            "install": {"conan": null, "git": git, "tag": branch, "cmake": true}})
    })
}

fn cmd_info(spec: &Spec) -> Result<(), String> {
    let p = fetch_pkg(spec)?;
    let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
    say!("\x1b[1m{}:{}\x1b[0m {}", spec.eco, s("name"), if spec.eco == "hf" || spec.eco == "dataset" { String::new() } else { s("version") });
    if !s("description").is_empty() {
        say!("{}", s("description"));
    }
    let row = |k: &str, v: String| {
        if !v.is_empty() {
            // 欄位名稱與值分開翻（整行對不到樣板）
            println!("  {}{}{}", i18n::tr(k), i18n::colon(), i18n::tr(&v));
        }
    };
    if spec.eco == "hf" {
        row("任務", s("task"));
        row("函式庫", s("library"));
        row("參數量", p["params"].as_u64().map(human).unwrap_or_default());
        row("全部檔案大小", p["size"].as_u64().map(|n| if n >= 1_000_000_000 { format!("{:.1} GB", n as f64 / 1e9) } else { format!("{:.1} MB", n as f64 / 1e6) }).unwrap_or_default());
        if let Some(files) = p["gguf_files"].as_array() {
            let q: Vec<String> = files.iter().filter_map(|f| f["quant"].as_str().map(String::from)).collect();
            row("GGUF", format!("{}（預設 {}；rupm serve / rupm chat 用 llama.cpp 在本機執行）", q.join("、"), s("gguf_default")));
        }
    }
    if spec.eco == "dataset" {
        let list = |k: &str| p[k].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("、")).unwrap_or_default();
        row("任務", list("tasks"));
        row("資料筆數", s("rows"));
        row("格式", [list("modalities"), list("formats")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("、"));
        row("大小", p["size"].as_u64().map(|n| if n >= 1_000_000_000 { format!("{:.1} GB", n as f64 / 1e9) } else { format!("{:.1} MB", n as f64 / 1e6) }).unwrap_or_default());
    }
    if (spec.eco == "hf" || spec.eco == "dataset") && (p["gated"].as_str().is_some() || p["gated"] == Value::Bool(true)) {
        row("需要申請", format!("是：先在 {} 申請，再 hf auth login", s("url")));
    }
    row(if spec.eco == "hf" || spec.eco == "dataset" { "按讚" } else { "星數" }, p["stars"].as_u64().map(human).unwrap_or_default());
    row("下載數", p["downloads"].as_u64().map(human).unwrap_or_default());
    row("授權", s("license"));
    row("GitHub", if !s("source").is_empty() { s("source") } else if s("repo").is_empty() { String::new() } else { format!("https://github.com/{}", s("repo")) });
    let bindings: Vec<&str> = p["bindings"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    row("用到", bindings.join("、"));
    row("首頁", s("homepage"));
    row("網址", s("url"));
    if spec.eco == "lean" && p["reservoir"] == Value::Bool(false) {
        say!("  （Reservoir 沒有收錄，用 GitHub 的 git 位址）");
    }
    if !s("snippet").is_empty() {
        let manual = if spec.eco == "app" { "或手動下載部署".to_string() } else if spec.eco == "hf" || spec.eco == "dataset" { "或直接用 hf 下載".to_string() } else if s("manifest").is_empty() { "或手動安裝".to_string() } else { format!("或手動加到 {}", s("manifest")) };
        let snippet = s("snippet").replace("{name}", &s("name"));
        say!("\n安裝：rupm install {}:{}\n{manual}：\n{}", spec.eco, s("name"), indent(&snippet));
    }
    Ok(())
}

fn indent(s: &str) -> String {
    s.lines().map(|l| format!("    {l}")).collect::<Vec<_>>().join("\n")
}

pub(crate) fn read(path: &str) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub(crate) fn write(path: &str, text: &str) -> Result<(), String> {
    if let Some(dir) = Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|e| format!("建立 {} 失敗：{e}", dir.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("寫入 {path} 失敗：{e}"))
}

/// 執行外部工具（lake、conan、cargo、npm、pip）
pub(crate) fn tool(prog: &str, args: &[&str]) -> Result<(), String> {
    tool_in(None, prog, args)
}

/// 在指定資料夾執行外部工具
pub(crate) fn tool_in(dir: Option<&Path>, prog: &str, args: &[&str]) -> Result<(), String> {
    if prog == "lake" {
        // 專案釘的 Lean 版本本機沒有：lake 會先下載它，先提醒（終端機上會問要不要繼續）
        leantc::check_before_lake(dir.unwrap_or(Path::new(".")))?;
    }
    let at = dir.map(|d| format!("（在 {}）", d.display())).unwrap_or_default();
    say!("\x1b[2m→ {prog} {}{at}\x1b[0m", args.join(" "));
    let mut cmd = Command::new(prog);
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    let status = cmd.args(args).status().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("找不到 {prog}，請先安裝它（或加 --no-sync 只改 manifest）")
        } else {
            format!("執行 {prog} 失敗：{e}")
        }
    })?;
    if status.success() { Ok(()) } else { Err(format!("{prog} 結束碼 {}", status.code().unwrap_or(-1))) }
}

pub(crate) fn python() -> String {
    if let Ok(p) = env::var("RUPM_PYTHON") {
        return p;
    }
    if let Ok(v) = env::var("VIRTUAL_ENV") {
        let p = format!("{v}/bin/python");
        if Path::new(&p).exists() {
            return p;
        }
    }
    if Path::new(".venv/bin/python").exists() {
        return ".venv/bin/python".into();
    }
    "python3".into()
}

/// pip 安裝用的 python：沒有 venv 時自動建 .venv（PEP 668 環境系統 pip 會被擋）
fn pip_python() -> Result<String, String> {
    let py = python();
    if py != "python3" {
        return Ok(py);
    }
    say!("沒有 venv，建立 .venv（之後用 .venv/bin/python）");
    tool("python3", &["-m", "venv", ".venv"])?;
    Ok(".venv/bin/python".into())
}

pub(crate) fn cmd_install(spec: &Spec, opts: &app::AppOpts) -> Result<(), String> {
    let sync = opts.sync;
    if opts.bin && spec.eco != "lean" && spec.eco != "rust" {
        return Err(format!("--bin 只適用於 Lean / Rust 套件，{}:{} 不是", spec.eco, spec.name));
    }
    if opts.lib && spec.eco != "lean" {
        return Err(format!("--lib 只適用於 Lean 套件，{}:{} 不是", spec.eco, spec.name));
    }
    // 2.6：rust:、npm:、pip: 後面是 owner/repo → GitHub 上還沒發佈的套件
    if ghpkg::is_github_name(&spec.eco, &spec.name) {
        if opts.bin {
            return ghpkg::install_bin(&spec.eco, &spec.name, spec.version.as_deref(), opts.to.as_deref());
        }
        return ghpkg::install(&spec.eco, &spec.name, spec.version.as_deref(), sync, &python());
    }
    match spec.eco.as_str() {
        "app" => app::install(&fetch_pkg(spec)?, opts, spec.version.as_deref(), None),
        "docker" if spec.name.starts_with("image:") => docker::install_image(&spec.name["image:".len()..], spec.version.as_deref(), opts),
        "docker" => docker::install(&fetch_pkg(spec)?, opts, spec.version.as_deref(), None),
        "hf" | "dataset" => hf::install(hf::Kind::of(&spec.eco), &spec.name, spec.version.as_deref(), opts.to.as_deref(), sync, opts.quant.as_deref()),
        "rust" if opts.bin => {
            let mut args = vec!["install".to_string(), spec.name.clone(), "--force".into()];
            if let Some(v) = spec.version.as_deref() {
                args.push("--version".into()); args.push(v.into());
            }
            if let Some(to) = opts.to.as_deref() {
                args.push("--root".into()); args.push(to.into());
            }
            let a: Vec<&str> = args.iter().map(String::as_str).collect();
            tool("cargo", &a)
        }
        "rust" => {
            if !Path::new("Cargo.toml").exists() {
                return Err("目前目錄沒有 Cargo.toml（先 cargo init 建 Rust 專案，或 rupm new rust <名稱>）".into());
            }
            tool("cargo", &["add", &with_version(&spec.name, spec.version.as_deref(), "@")])?;
            lock::record(lock::Locked { eco: "rust".into(), name: spec.name.clone(), source: "crates.io".into(), rev: spec.version.clone(), ..Default::default() })
        }
        "npm" => {
            if !Path::new("package.json").exists() {
                say!("目前目錄沒有 package.json，先 npm init -y");
                tool("npm", &["init", "-y"])?;
            }
            tool("npm", &["install", &with_version(&spec.name, spec.version.as_deref(), "@")])?;
            lock::record(lock::Locked { eco: "npm".into(), name: spec.name.clone(), source: "npm".into(), rev: spec.version.clone(), ..Default::default() })
        }
        "pip" => {
            if sync {
                tool(&pip_python()?, &["-m", "pip", "install", &pip_spec(&spec.name, spec.version.as_deref())])?;
            }
            let t = read("requirements.txt").unwrap_or_default();
            let pinned = spec.version.as_deref().map(|v| format!("{}=={}", spec.name, v.trim_start_matches('='))).unwrap_or_else(|| spec.name.clone());
            if let Some(t) = requirements_add(&t, &pinned) {
                write("requirements.txt", &t)?;
                say!("已加到 requirements.txt：{}", spec.name);
            }
            lock::record(lock::Locked { eco: "pip".into(), name: spec.name.clone(), source: "pypi".into(), rev: spec.version.clone(), ..Default::default() })
        }
        "lean" if opts.bin => leanbin::install(&fetch_pkg(spec)?, spec.version.as_deref(), opts.to.as_deref(), &opts.exe),
        "lean" if opts.lib => leanlib::install(&fetch_pkg(spec)?, spec.version.as_deref(), &opts.lib_modules, opts.force),
        "lean" => project::install_lean(&fetch_pkg(spec)?, sync, spec.version.as_deref()),
        "cpp" => project::install_cpp(&fetch_pkg(spec)?, sync, spec.version.as_deref()),
        other => {
            let l = langs::get(other).ok_or_else(|| format!("不支援的語言 {other}"))?;
            let pkg = if l.kind == "indexed" { Some(fetch_pkg(spec)?) } else { None };
            langs::install(l, &spec.name, pkg.as_ref(), spec.version.as_deref(), sync, None, false)
        }
    }
}

/// pip 的版本寫法：1.2 → ==1.2；^1.2、~1.2 → ~=1.2；>=、<、== 原樣
fn pip_spec(name: &str, v: Option<&str>) -> String {
    match v {
        None => name.to_string(),
        Some(v) if v.starts_with('^') || v.starts_with("~=") => format!("{name}~={}", v.trim_start_matches(['^', '~', '='])),
        Some(v) if v.starts_with('~') => format!("{name}~={}.0", v.trim_start_matches('~')),
        Some(v) if v.starts_with(['>', '<', '=', '!']) => format!("{name}{v}"),
        Some(v) => format!("{name}=={v}"),
    }
}

fn with_version(name: &str, v: Option<&str>, sep: &str) -> String {
    v.map(|v| format!("{name}{sep}{v}")).unwrap_or_else(|| name.to_string())
}

fn cmd_remove(spec: &Spec, opts: &app::AppOpts) -> Result<(), String> {
    if spec.eco == "hf" || spec.eco == "dataset" {
        return hf::remove(hf::Kind::of(&spec.eco), &spec.name);
    }
    if spec.eco == "lean" && opts.bin {
        return leanbin::remove(&spec.name);
    }
    if spec.eco == "rust" && opts.bin {
        let name = spec.name.trim_end_matches('/').rsplit('/').next().unwrap_or(&spec.name);
        let mut args = vec!["uninstall", name];
        if let Some(to) = opts.to.as_deref() {
            args.push("--root");
            args.push(to);
        }
        return tool("cargo", &args);
    }
    if spec.eco == "lean" && opts.lib {
        return leanlib::remove(&spec.name);
    }
    cmd_remove_manifest(spec, opts)?;
    if indexed_eco(&spec.eco) || matches!(spec.eco.as_str(), "rust" | "npm" | "pip") {
        let name = spec.github.as_deref().or(spec.app.as_ref().map(|_| spec.name.as_str())).map(|f| f.trim_end_matches('/').rsplit('/').next().unwrap_or(f)).unwrap_or(&spec.name);
        lock::forget(&spec.eco, name)?;
    }
    Ok(())
}

fn cmd_remove_manifest(spec: &Spec, opts: &app::AppOpts) -> Result<(), String> {
    let sync = opts.sync;
    // 2.6：從 GitHub 裝的（owner/repo）用套件名稱移除
    if ghpkg::is_github_name(&spec.eco, &spec.name) {
        let pkg = ghpkg::package_name(&spec.eco, &spec.name);
        return cmd_remove_manifest(&Spec { eco: spec.eco.clone(), name: pkg, github: None, app: None, version: None }, opts);
    }
    let name = spec.github.as_deref().or(spec.app.as_ref().map(|_| spec.name.as_str())).map(|f| f.trim_end_matches('/').rsplit('/').next().unwrap_or(f)).unwrap_or(&spec.name);
    match spec.eco.as_str() {
        "app" => app::remove(&name.to_lowercase(), opts),
        "docker" => docker::remove(&name.to_lowercase(), opts),
        "rust" => {
            let Some(t) = read("Cargo.toml") else {
                return Err("目前目錄沒有 Cargo.toml（先 cargo init 建 Rust 專案，或 rupm new rust <名稱>）".into());
            };
            if cargo_list(&t).iter().any(|d| d == name || d.replace('-', "_") == name.replace('-', "_")) {
                tool("cargo", &["remove", name])
            } else {
                Ok(say!("Cargo.toml 裡沒有 {name}，無需移除"))
            }
        }
        "npm" => {
            let present = read("package.json").is_some_and(|t| package_json_list(&t).iter().any(|d| d == name));
            if present {
                tool("npm", &["uninstall", name])
            } else {
                Ok(say!("package.json 裡沒有 {name}，無需移除"))
            }
        }
        "pip" => {
            if sync {
                let py = python();
                if py == "python3" {
                    say!("沒有 venv，略過 pip uninstall（只移除 requirements.txt 記錄）");
                } else {
                    tool(&py, &["-m", "pip", "uninstall", "-y", name])?;
                }
            }
            if let Some(t) = read("requirements.txt").and_then(|t| requirements_remove(&t, name)) {
                write("requirements.txt", &t)?;
                say!("已從 requirements.txt 移除 {name}");
            }
            Ok(())
        }
        "lean" => {
            let edited = if let Some(t) = read("lakefile.toml") {
                lakefile_toml_remove(&t, name).map(|t| ("lakefile.toml", t))
            } else {
                read("lakefile.lean").and_then(|t| lakefile_lean_remove(&t, name)).map(|t| ("lakefile.lean", t))
            };
            let (file, t) = edited.ok_or_else(|| format!("lakefile 裡沒有 {name}"))?;
            write(file, &t)?;
            say!("已從 {file} 移除 {name}");
            if sync { tool("lake", &["update"]) } else { Ok(()) }
        }
        "cpp" => {
            if let Some(t) = read("conanfile.txt").and_then(|t| conanfile_remove(&t, name)) {
                write("conanfile.txt", &t)?;
                say!("已從 conanfile.txt 移除 {name}");
                return Ok(());
            }
            if let Some(t) = read(DEPS_CMAKE).and_then(|t| deps_cmake_remove(&t, name)) {
                write(DEPS_CMAKE, &t)?;
                say!("已從 {DEPS_CMAKE} 移除 {name}");
                return Ok(());
            }
            Err(format!("conanfile.txt 與 {DEPS_CMAKE} 裡都沒有 {name}"))
        }
        other => langs::remove_manifest(langs::get(other).ok_or_else(|| format!("不支援的語言 {other}"))?, &spec.name, sync),
    }
}

fn cmd_list() -> Result<(), String> {
    let sources: [(&str, &str, fn(&str) -> Vec<String>); 7] = [
        ("lean", "lakefile.toml", lakefile_toml_list),
        ("lean", "lakefile.lean", lakefile_lean_list),
        ("cpp", "conanfile.txt", conanfile_list),
        ("cpp", DEPS_CMAKE, deps_cmake_list),
        ("rust", "Cargo.toml", cargo_list),
        ("npm", "package.json", package_json_list),
        ("pip", "requirements.txt", requirements_list),
    ];
    let mut any = false;
    for (eco, file, f) in sources {
        if let Some(t) = read(file) {
            any = true;
            let deps = f(&t);
            say!("\x1b[1m{eco}\x1b[0m（{file}，{} 個）", deps.len());
            for d in deps {
                say!("  {d}");
            }
        }
    }
    for l in langs::all() {
        if let Some(file) = l.manifest_file(std::path::Path::new(".")) {
            any = true;
            let deps = langs::list(l);
            say!("\x1b[1m{}\x1b[0m（{}，{} 個）", l.id, file.file_name().unwrap_or_default().to_string_lossy(), deps.len());
            for d in deps {
                say!("  {d}");
            }
        }
    }
    if let Some(l) = lock::Lock::load()? {
        for (eco, noun) in [("hf", "Hugging Face 模型"), ("dataset", "Hugging Face 資料集")] {
            let models: Vec<_> = l.packages.iter().filter(|p| p.eco == eco).collect();
            if models.is_empty() {
                continue;
            }
            any = true;
            say!("\x1b[1m{eco}\x1b[0m（rupm.lock，{} 個 {noun}）", models.len());
            for p in models {
                let c = p.commit.as_deref().map(|c| &c[..12.min(c.len())]).unwrap_or("?");
                let file = p.file.as_deref().map(|f| format!("  {f}")).unwrap_or_default();
                say!("  {} @ {}（{c}）{file}  {}", p.name, p.rev.as_deref().unwrap_or("main"), p.dir.as_deref().map(|d| format!("資料夾 {d}")).unwrap_or_else(|| "Hugging Face 快取".into()));
            }
        }
        let apps: Vec<_> = l.packages.iter().filter(|p| p.eco == "app").collect();
        if !apps.is_empty() {
            any = true;
            say!("\x1b[1mapp\x1b[0m（rupm.lock，{} 個；有沒有新版：rupm outdated）", apps.len());
            for p in apps {
                let c = p.commit.as_deref().map(|c| &c[..12.min(c.len())]).unwrap_or("?");
                say!("  {} @ {}（{c}）  資料夾 {}  部署名稱 {}", p.name, p.rev.as_deref().unwrap_or("?"), p.dir.as_deref().unwrap_or(&p.name), p.app.as_deref().unwrap_or(&p.name));
            }
        }
        // Lean 的執行檔（rupm install lean:<套件> --bin）
        let bins: Vec<_> = l.packages.iter().filter(|p| p.eco == "lean" && p.bins.is_some()).collect();
        if !bins.is_empty() {
            any = true;
            say!("\x1b[1mlean\x1b[0m（rupm.lock，{} 個 --bin 裝的執行檔）", bins.len());
            for p in bins {
                let c = p.commit.as_deref().map(|c| &c[..12.min(c.len())]).unwrap_or("?");
                say!("  {} @ {}（{c}）  {}  {}", p.name, p.rev.as_deref().unwrap_or("?"), p.dir.as_deref().unwrap_or("?"), p.bins.clone().unwrap_or_default().join("、"));
            }
        }
        // Docker Compose 專案
        let dockers: Vec<_> = l.packages.iter().filter(|p| p.eco == "docker").collect();
        if !dockers.is_empty() {
            any = true;
            say!("\x1b[1mdocker\x1b[0m（rupm.lock，{} 個）", dockers.len());
            for p in dockers {
                let c = p.commit.as_deref().map(|c| &c[..12.min(c.len())]).unwrap_or("?");
                let dir = p.dir.clone().unwrap_or_else(|| p.name.clone());
                say!("  {} @ {}（{c}）  資料夾 {dir} {}", p.name, p.rev.as_deref().unwrap_or("?"), docker::status(&p.name, std::path::Path::new(&dir)));
            }
        }
        // 描述檔的應用（iOS、Android、React…）：下載到資料夾，記在 rupm.lock
        for lang in langs::all().iter().filter(|x| x.install.style == "app" && x.id != "docker") {
            let apps: Vec<_> = l.packages.iter().filter(|p| p.eco == lang.id).collect();
            if apps.is_empty() {
                continue;
            }
            any = true;
            say!("\x1b[1m{}\x1b[0m（rupm.lock，{} 個）", lang.id, apps.len());
            for p in apps {
                let c = p.commit.as_deref().map(|c| &c[..12.min(c.len())]).unwrap_or("?");
                let short = p.name.rsplit('/').next().unwrap_or(&p.name);
                let dir = langs::fill(lang.install.dir.as_deref().unwrap_or("{name}"), &[("name", short)]);
                let gone = if std::path::Path::new(&dir).exists() { "" } else { "（資料夾不在了）" };
                say!("  {} @ {}（{c}）  資料夾 {dir}{gone}", p.name, p.rev.as_deref().unwrap_or("?"));
            }
        }
    }
    if !any {
        if Path::new("rupm.lock").exists() || Path::new(crate::sync::FILE).exists() {
            say!("目前沒有已安裝的套件（rupm install <語言:套件> 安裝）");
        } else {
            say!("目前目錄沒有認得的 manifest（lakefile、conanfile.txt、Cargo.toml、package.json、requirements.txt）");
        }
    }
    Ok(())
}
