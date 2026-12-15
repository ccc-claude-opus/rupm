//! rupm setup：安裝語言環境（工具鏈、SDK）。
//!
//! 每個語言由幾個「元件」組成（Lean→elan、Rust→cargo、npm→node/npm…），
//! 每個元件知道怎麼檢查（--version）與各平台的安裝指令。內建的 8 種語言用下面的表；
//! 描述檔語言用 langs/*.toml 的 [setup]。
//!
//! 預設優先免 sudo 的使用者級安裝（官方 script）；要動系統套件才需要 --sudo。
//! 沒指定語言時：--dry-run 列出全部；終端機上列出全部再問要裝哪些；--yes 必須指定語言。
use crate::langs::Lang;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::Command;

/// 內建語言（依序顯示）
const ECOS: [&str; 8] = ["lean", "cpp", "rust", "npm", "pip", "app", "hf", "dataset"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Manager {
    Auto,
    Brew,
    Apt,
    Dnf,
    Pacman,
    Winget,
    Script,
}

impl Manager {
    fn parse(s: &str) -> Result<Self, String> {
        Ok(match s {
            "auto" => Self::Auto,
            "brew" => Self::Brew,
            "apt" | "apt-get" => Self::Apt,
            "dnf" => Self::Dnf,
            "pacman" => Self::Pacman,
            "winget" => Self::Winget,
            "script" => Self::Script,
            other => return Err(format!("--manager 只能是 auto、brew、apt、dnf、pacman、winget 或 script，收到 {other}")),
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Brew => "brew",
            Self::Apt => "apt",
            Self::Dnf => "dnf",
            Self::Pacman => "pacman",
            Self::Winget => "winget",
            Self::Script => "script",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Cmd {
    Argv(Vec<String>),
    Shell(String),
}

impl Cmd {
    fn argv(v: &[&str]) -> Option<Self> {
        (!v.is_empty()).then(|| Self::Argv(v.iter().map(|s| s.to_string()).collect()))
    }

    fn from_vec(v: &[String]) -> Option<Self> {
        (!v.is_empty()).then(|| Self::Argv(v.to_vec()))
    }

    fn text(&self) -> String {
        match self {
            Self::Argv(v) => v.join(" "),
            Self::Shell(s) => s.clone(),
        }
    }
}

/// 一個語言環境的元件（elan、cargo、node…）
#[derive(Debug, Clone)]
struct Part {
    eco: String,
    name: String,
    check: Vec<String>,
    docs: String,
    brew: Option<Cmd>,
    apt: Option<Cmd>,
    dnf: Option<Cmd>,
    pacman: Option<Cmd>,
    winget: Option<Cmd>,
    script: Option<Cmd>,
    upgrade: Option<Cmd>,
    /// script 需要 sudo（描述檔的 [setup] sudo）
    sudo: bool,
}

#[derive(Debug)]
struct Chosen {
    cmd: Cmd,
    sudo: bool,
    script: bool,
}

impl Part {
    fn choose(&self, m: Manager) -> Option<Chosen> {
        let pick = |c: Option<Cmd>, sudo: bool, script: bool| c.map(|cmd| Chosen { cmd, sudo, script });
        match m {
            Manager::Brew => pick(self.brew.clone(), false, false),
            Manager::Apt => pick(self.apt.clone(), true, false),
            Manager::Dnf => pick(self.dnf.clone(), true, false),
            Manager::Pacman => pick(self.pacman.clone(), true, false),
            Manager::Winget => pick(self.winget.clone(), false, false),
            Manager::Script => pick(self.script.clone(), self.sudo, true),
            Manager::Auto => {
                // 先試免 sudo 的官方 script（Windows 沒有）
                if !cfg!(windows) {
                    if let Some(c) = pick(self.script.clone(), self.sudo, true) {
                        return Some(c);
                    }
                }
                for mgr in [Manager::Brew, Manager::Apt, Manager::Dnf, Manager::Pacman, Manager::Winget] {
                    let found = match mgr {
                        Manager::Brew => have("brew"),
                        Manager::Apt => have("apt-get"),
                        Manager::Dnf => have("dnf"),
                        Manager::Pacman => have("pacman"),
                        Manager::Winget => have("winget"),
                        _ => false,
                    };
                    if found {
                        if let Some(c) = self.choose(mgr) {
                            return Some(c);
                        }
                    }
                }
                None
            }
        }
    }
}

struct Recipe {
    eco: &'static str,
    name: &'static str,
    check: &'static [&'static str],
    docs: &'static str,
    brew: &'static [&'static str],
    apt: &'static [&'static str],
    dnf: &'static [&'static str],
    pacman: &'static [&'static str],
    winget: &'static [&'static str],
    script: Option<&'static str>,
    upgrade: Option<&'static str>,
}

const RECIPES: &[Recipe] = &[
    Recipe {
        eco: "lean",
        name: "elan",
        check: &["elan", "--version"],
        docs: "https://lean-lang.org/install/",
        brew: &["brew", "install", "elan"],
        apt: &[],
        dnf: &[],
        pacman: &[],
        winget: &["winget", "install", "leanprover.elan"],
        script: Some("curl -sSf https://elan.lean-lang.org/elan-init.sh | sh -s -- -y"),
        upgrade: Some("elan self update"),
    },
    Recipe {
        eco: "cpp",
        name: "cmake",
        check: &["cmake", "--version"],
        docs: "https://cmake.org/download/",
        brew: &["brew", "install", "cmake"],
        apt: &["apt-get", "install", "-y", "cmake"],
        dnf: &["dnf", "install", "-y", "cmake"],
        pacman: &["pacman", "-S", "--noconfirm", "cmake"],
        winget: &["winget", "install", "Kitware.CMake"],
        script: None,
        upgrade: None,
    },
    Recipe {
        eco: "cpp",
        name: "conan",
        check: &["conan", "--version"],
        docs: "https://docs.conan.io/",
        brew: &["brew", "install", "conan"],
        apt: &[],
        dnf: &[],
        pacman: &[],
        winget: &["winget", "install", "Conan.Conan"],
        script: Some("python3 -m pip install --user conan"),
        upgrade: Some("python3 -m pip install --user -U conan"),
    },
    Recipe {
        eco: "cpp",
        name: "cc",
        check: &["cc", "--version"],
        docs: "https://gcc.gnu.org/install/",
        brew: &[],
        apt: &["apt-get", "install", "-y", "build-essential"],
        dnf: &["dnf", "install", "-y", "gcc", "gcc-c++", "make"],
        pacman: &["pacman", "-S", "--noconfirm", "gcc", "make"],
        winget: &["winget", "install", "Microsoft.VisualStudio.2022.BuildTools"],
        script: None,
        upgrade: None,
    },
    Recipe {
        eco: "rust",
        name: "cargo",
        check: &["cargo", "--version"],
        docs: "https://rustup.rs/",
        brew: &["brew", "install", "rust"],
        apt: &[],
        dnf: &[],
        pacman: &[],
        winget: &["winget", "install", "Rustlang.Rustup"],
        script: Some("curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y"),
        upgrade: Some("rustup update"),
    },
    Recipe {
        eco: "npm",
        name: "node",
        check: &["node", "--version"],
        docs: "https://nodejs.org/",
        brew: &["brew", "install", "node"],
        apt: &["apt-get", "install", "-y", "nodejs", "npm"],
        dnf: &["dnf", "install", "-y", "nodejs", "npm"],
        pacman: &["pacman", "-S", "--noconfirm", "nodejs", "npm"],
        winget: &["winget", "install", "OpenJS.NodeJS.LTS"],
        script: None,
        upgrade: None,
    },
    Recipe {
        eco: "npm",
        name: "npm",
        check: &["npm", "--version"],
        docs: "https://nodejs.org/",
        brew: &["brew", "install", "node"],
        apt: &["apt-get", "install", "-y", "nodejs", "npm"],
        dnf: &["dnf", "install", "-y", "nodejs", "npm"],
        pacman: &["pacman", "-S", "--noconfirm", "nodejs", "npm"],
        winget: &["winget", "install", "OpenJS.NodeJS.LTS"],
        script: None,
        upgrade: None,
    },
    Recipe {
        eco: "pip",
        name: "python3",
        check: &["python3", "--version"],
        docs: "https://www.python.org/downloads/",
        brew: &["brew", "install", "python"],
        apt: &["apt-get", "install", "-y", "python3", "python3-pip"],
        dnf: &["dnf", "install", "-y", "python3", "python3-pip"],
        pacman: &["pacman", "-S", "--noconfirm", "python", "python-pip"],
        winget: &["winget", "install", "Python.Python.3.12"],
        script: None,
        upgrade: None,
    },
    Recipe {
        eco: "pip",
        name: "pip",
        check: &["python3", "-m", "pip", "--version"],
        docs: "https://www.python.org/downloads/",
        brew: &["brew", "install", "python"],
        apt: &["apt-get", "install", "-y", "python3", "python3-pip"],
        dnf: &["dnf", "install", "-y", "python3", "python3-pip"],
        pacman: &["pacman", "-S", "--noconfirm", "python", "python-pip"],
        winget: &["winget", "install", "Python.Python.3.12"],
        script: None,
        upgrade: None,
    },
    Recipe {
        eco: "app",
        name: "node",
        check: &["node", "--version"],
        docs: "https://nodejs.org/",
        brew: &["brew", "install", "node"],
        apt: &["apt-get", "install", "-y", "nodejs", "npm"],
        dnf: &["dnf", "install", "-y", "nodejs", "npm"],
        pacman: &["pacman", "-S", "--noconfirm", "nodejs", "npm"],
        winget: &["winget", "install", "OpenJS.NodeJS.LTS"],
        script: None,
        upgrade: None,
    },
    Recipe {
        eco: "app",
        name: "rucloud",
        check: &["rucloud", "--version"],
        docs: "https://rucloud.cc/",
        brew: &[],
        apt: &[],
        dnf: &[],
        pacman: &[],
        winget: &[],
        script: Some("cargo install rucloud"),
        upgrade: Some("cargo install rucloud"),
    },
    Recipe {
        eco: "hf",
        name: "hf",
        check: &["hf", "--version"],
        docs: "https://huggingface.co/docs/huggingface_hub",
        brew: &[],
        apt: &[],
        dnf: &[],
        pacman: &[],
        winget: &[],
        script: Some("python3 -m pip install -U huggingface_hub"),
        upgrade: Some("python3 -m pip install -U huggingface_hub"),
    },
];

impl Part {
    fn from_recipe(r: &Recipe) -> Self {
        Self {
            eco: r.eco.to_string(),
            name: r.name.to_string(),
            check: r.check.iter().map(|s| s.to_string()).collect(),
            docs: r.docs.to_string(),
            brew: Cmd::argv(r.brew),
            apt: Cmd::argv(r.apt),
            dnf: Cmd::argv(r.dnf),
            pacman: Cmd::argv(r.pacman),
            winget: Cmd::argv(r.winget),
            script: r.script.map(|s| Cmd::Shell(s.to_string())),
            upgrade: r.upgrade.map(|s| Cmd::Shell(s.to_string())),
            sudo: false,
        }
    }
}

/// 描述檔語言的 [setup]
fn descriptor_parts(l: &Lang) -> Option<Part> {
    let s = l.setup.as_ref()?;
    let tool = l.tool.clone().unwrap_or_else(|| l.id.clone());
    let check = if s.check.is_empty() {
        if tool.is_empty() {
            return None;
        }
        vec![tool.clone(), "--version".into()]
    } else {
        s.check.clone()
    };
    Some(Part {
        eco: l.id.clone(),
        name: tool,
        check,
        docs: s.docs.clone(),
        brew: Cmd::from_vec(&s.brew),
        apt: Cmd::from_vec(&s.apt),
        dnf: Cmd::from_vec(&s.dnf),
        pacman: Cmd::from_vec(&s.pacman),
        winget: Cmd::from_vec(&s.winget),
        script: s.script.clone().map(Cmd::Shell),
        upgrade: s.upgrade.clone().map(Cmd::Shell),
        sudo: s.sudo,
    })
}

fn parts() -> Vec<Part> {
    let mut v: Vec<Part> = RECIPES.iter().map(Part::from_recipe).collect();
    // dataset 跟 hf 用同一個 CLI（hf）
    for r in RECIPES.iter().filter(|r| r.eco == "hf") {
        let mut p = Part::from_recipe(r);
        p.eco = "dataset".into();
        v.push(p);
    }
    for l in crate::langs::all() {
        if let Some(p) = descriptor_parts(l) {
            v.push(p);
        }
    }
    v
}

fn ecos(parts: &[Part]) -> Vec<String> {
    let mut v: Vec<String> = ECOS.iter().filter(|e| parts.iter().any(|p| p.eco == **e)).map(|e| e.to_string()).collect();
    for p in parts {
        if !v.contains(&p.eco) {
            v.push(p.eco.clone());
        }
    }
    v
}

struct Group<'a> {
    eco: String,
    parts: Vec<(&'a Part, Option<String>)>,
}

fn groups(parts: &[Part]) -> Vec<Group<'_>> {
    ecos(parts)
        .into_iter()
        .map(|eco| Group {
            parts: parts.iter().filter(|p| p.eco == eco).map(|p| (p, version_of(&p.check))).collect(),
            eco,
        })
        .collect()
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// 檢查與執行用的 PATH：加上 elan、cargo、pip --user 的安裝位置
fn search_path() -> std::ffi::OsString {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(h) = home() {
        for d in [".elan/bin", ".cargo/bin", ".local/bin"] {
            let p = h.join(d);
            if !dirs.contains(&p) {
                dirs.push(p);
            }
        }
    }
    std::env::join_paths(dirs).unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default())
}

fn have(prog: &str) -> bool {
    std::env::split_paths(&search_path()).any(|d| {
        let p = d.join(prog);
        p.is_file() || (cfg!(windows) && d.join(format!("{prog}.exe")).is_file())
    })
}

fn version_of(check: &[String]) -> Option<String> {
    let (prog, args) = check.split_first()?;
    let out = Command::new(prog).args(args).env("PATH", search_path()).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    Some(text.lines().next().unwrap_or("").trim().to_string())
}

fn shq(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn run(cmd: &Cmd, sudo: bool) -> Result<(), String> {
    let interactive = std::io::stdin().is_terminal();
    let mut c = match cmd {
        Cmd::Argv(v) => {
            let mut c = if sudo { Command::new("sudo") } else { Command::new(&v[0]) };
            if sudo {
                if !interactive {
                    c.arg("-n");
                }
                c.args(v);
            } else {
                c.args(&v[1..]);
            }
            c
        }
        Cmd::Shell(s) => {
            #[cfg(windows)]
            let c = {
                let _ = sudo;
                let mut c = Command::new("cmd");
                c.args(["/C", s]);
                c
            };
            #[cfg(not(windows))]
            let c = {
                let mut c = Command::new("sh");
                if sudo {
                    c.args(["-c", &format!("sudo{} sh -c {}", if interactive { "" } else { " -n" }, shq(s))]);
                } else {
                    c.args(["-c", s]);
                }
                c
            };
            c
        }
    };
    let status = c.env("PATH", search_path()).status().map_err(|e| format!("執行失敗：{e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("結束碼 {}", status.code().unwrap_or(-1)))
    }
}

/// 版本字串去掉開頭的程式名稱（node v22 → v22）
fn version_text(name: &str, v: &str) -> String {
    if !name.is_ascii() {
        return v.to_string();
    }
    let prefix = format!("{} ", name.to_lowercase());
    if v.to_lowercase().starts_with(&prefix) { v[name.len() + 1..].to_string() } else { v.to_string() }
}

fn print_group(g: &Group, manager: Manager) {
    println!("\x1b[1m{}\x1b[0m", g.eco);
    for (p, ver) in &g.parts {
        match ver {
            Some(v) => println!("  ✓ {:<8} {}", p.name, version_text(&p.name, v)),
            None => match p.choose(manager) {
                Some(c) => {
                    let tag = if c.sudo { "（需要 sudo）" } else if c.script { "（免 sudo 的 script）" } else { "" };
                    say!("  ✗ {:<8} 缺 → {}{tag}", p.name, c.cmd.text());
                }
                None => say!("  ✗ {:<8} 缺 → 請看 {}", p.name, p.docs),
            },
        }
    }
}

/// 用編號選語言：回傳選到的 eco；None＝取消
fn ask_selection(available: &[(String, usize)]) -> Result<Option<Vec<String>>, String> {
    use std::io::BufRead;
    for (i, (eco, n)) in available.iter().enumerate() {
        say!("  [{i}] {eco}（{n} 個）", i = i + 1);
    }
    sayp!("要安裝哪些？（輸入編號，逗號分隔；a=全部；直接 Enter 取消）：");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
    let line = line.trim();
    if line.is_empty() {
        return Ok(None);
    }
    if matches!(line.to_lowercase().as_str(), "a" | "all" | "全部") {
        return Ok(Some(available.iter().map(|(e, _)| e.clone()).collect()));
    }
    let mut picked = vec![];
    for part in line.split([',', '，', ' ']).filter(|s| !s.is_empty()) {
        let i: usize = part.parse().map_err(|_| format!("不認得這個編號：{part}"))?;
        match available.get(i.wrapping_sub(1)).filter(|_| i >= 1) {
            Some((eco, _)) => picked.push(eco.clone()),
            None => return Err(format!("沒有第 {i} 項")),
        }
    }
    Ok(Some(picked))
}

struct Action<'a> {
    part: &'a Part,
    cmd: Cmd,
    sudo: bool,
    /// 從網路下載並執行的 script（要額外確認）
    download: bool,
}

/// 選到的語言裡要執行的安裝／更新，以及不能做的（需要 sudo、沒有安裝方式）
fn actions<'a>(groups: &[Group<'a>], selected: &[String], manager: Manager, upgrade: bool, allow_sudo: bool) -> (Vec<Action<'a>>, Vec<String>) {
    let mut todo = vec![];
    let mut notes = vec![];
    for g in groups.iter().filter(|g| selected.iter().any(|e| *e == g.eco)) {
        for (p, ver) in &g.parts {
            if ver.is_some() {
                if upgrade {
                    if let Some(u) = &p.upgrade {
                        todo.push(Action { part: *p, cmd: u.clone(), sudo: false, download: false });
                    }
                }
                continue;
            }
            match p.choose(manager) {
                Some(c) if c.sudo && !allow_sudo => notes.push(format!("{}：要用 sudo 才能裝（{}；加 --sudo 代跑）", p.name, c.cmd.text())),
                Some(c) => todo.push(Action { part: *p, cmd: c.cmd, sudo: c.sudo, download: c.script }),
                None if manager == Manager::Auto => notes.push(format!("{}：找不到適合這個系統的安裝方式，請看 {}", p.name, p.docs)),
                None => notes.push(format!("{}：沒有 {} 的安裝方式，請看 {}", p.name, manager.name(), p.docs)),
            }
        }
    }
    (todo, notes)
}

fn confirm(question: &str) -> Result<bool, String> {
    use std::io::BufRead;
    sayp!("{question}");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
    Ok(matches!(line.trim().to_lowercase().as_str(), "y" | "yes" | "是"))
}

/// rupm setup [語言...] [--dry-run] [--yes] [--upgrade] [--sudo] [--manager ...]
pub fn setup(which: &[String], dry: bool, yes: bool, upgrade: bool, allow_sudo: bool, manager: Option<&str>) -> Result<(), String> {
    let manager = Manager::parse(manager.unwrap_or("auto"))?;
    if which.is_empty() && yes {
        return Err("--yes 要指定要安裝哪些語言（例如 rupm setup lean rust --yes）".into());
    }
    let parts = parts();
    let groups = groups(&parts);
    let mut all = false;
    let mut requested: Vec<String> = vec![];
    for w in which {
        if matches!(w.as_str(), "all" | "全部") {
            all = true;
            continue;
        }
        let eco = crate::check_eco(w)?;
        if !requested.contains(&eco) {
            requested.push(eco);
        }
    }
    say!("\x1b[1m語言環境\x1b[0m：檢查工具鏈與 SDK（先列出，確認後才安裝）");

    let selected: Vec<String> = if which.is_empty() {
        for g in &groups {
            print_group(g, manager);
        }
        let available: Vec<(String, usize)> = groups
            .iter()
            .filter_map(|g| {
                let n = g.parts.iter().filter(|(p, v)| v.is_none() || (upgrade && v.is_some() && p.upgrade.is_some())).count();
                (n > 0).then(|| (g.eco.clone(), n))
            })
            .collect();
        if available.is_empty() {
            say!("都已經裝好了");
            return Ok(());
        }
        if dry {
            say!("以上只是列出（--dry-run）；要安裝請指定語言（例如 rupm setup lean）或在終端機確認");
            return Ok(());
        }
        if !std::io::stdin().is_terminal() {
            say!("要安裝請指定語言（例如 rupm setup lean rust）或加 --yes（非互動環境不會詢問）");
            return Ok(());
        }
        match ask_selection(&available)? {
            Some(v) => v,
            None => {
                say!("沒有安裝任何東西");
                return Ok(());
            }
        }
    } else {
        if all {
            requested = groups.iter().map(|g| g.eco.clone()).collect();
        }
        let mut unknown = vec![];
        for eco in &requested {
            match groups.iter().find(|g| g.eco == *eco) {
                Some(g) => print_group(g, manager),
                None => unknown.push(eco.clone()),
            }
        }
        for eco in unknown {
            esay!("{eco} 沒有安裝方式（描述檔沒有 [setup]），請看它的文件");
        }
        requested.retain(|e| groups.iter().any(|g| g.eco == *e));
        if requested.is_empty() {
            say!("沒有可以安裝的項目");
            return Ok(());
        }
        requested
    };

    let (todo, notes) = actions(&groups, &selected, manager, upgrade, allow_sudo);
    for n in &notes {
        say!("{n}");
    }
    if todo.is_empty() {
        if dry {
            say!("以上只是列出（--dry-run）；要安裝請在終端機確認或加 --yes");
        } else if notes.is_empty() {
            say!("都已經裝好了");
        }
        return Ok(());
    }
    if dry {
        for a in &todo {
            println!("\x1b[2m→ {}\x1b[0m", if a.sudo { format!("sudo {}", a.cmd.text()) } else { a.cmd.text() });
        }
        say!("以上只是列出（--dry-run）；要安裝請在終端機確認或加 --yes");
        return Ok(());
    }
    if !yes {
        if !std::io::stdin().is_terminal() {
            say!("要安裝請加 --yes（非互動環境不會詢問）");
            return Ok(());
        }
        if !confirm(&format!("要執行以上 {} 個安裝指令嗎？[y/N] ", todo.len()))? {
            say!("沒有安裝任何東西");
            return Ok(());
        }
    }

    let mut ok = 0usize;
    let mut fail = 0usize;
    let mut skipped = notes.len();
    for a in &todo {
        if a.download {
            let src = if a.part.docs.is_empty() { String::new() } else { format!("（{}）", a.part.docs) };
            say!("\x1b[2m注意：這是從網路下載並執行的指令，請確認來源{src}\x1b[0m");
            if !yes {
                if !confirm(&format!("確定要執行 {} 嗎？[y/N] ", a.part.name))? {
                    skipped += 1;
                    continue;
                }
            }
        }
        let display = if a.sudo { format!("sudo {}", a.cmd.text()) } else { a.cmd.text() };
        println!("\x1b[2m→ {display}\x1b[0m");
        match run(&a.cmd, a.sudo) {
            Ok(()) => {
                match version_of(&a.part.check) {
                    Some(v) => println!("  ✓ {} {}", a.part.name, version_text(&a.part.name, &v)),
                    None => say!("  · {} 已執行，但目前還找不到（可能要重開終端機或補 PATH）", a.part.name),
                }
                ok += 1;
            }
            Err(e) => {
                esay!("✗ {}：{}", a.part.name, crate::i18n::tr(&e));
                fail += 1;
            }
        }
    }
    say!("已安裝 {ok} 個、跳過 {skipped} 個、失敗 {fail} 個");
    if ok > 0 {
        say!("\x1b[2mPATH：新裝的工具在 ~/.elan/bin、~/.cargo/bin、~/.local/bin；重開終端機或把這些加進 PATH 才會生效\x1b[0m");
    }
    if fail > 0 {
        return Err(format!("{fail} 個語言環境沒有裝好"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managers() {
        assert_eq!(Manager::parse("brew").unwrap(), Manager::Brew);
        assert_eq!(Manager::parse("apt-get").unwrap(), Manager::Apt);
        assert_eq!(Manager::parse("auto").unwrap(), Manager::Auto);
        assert!(Manager::parse("choco").is_err());
    }

    #[test]
    fn auto_prefers_script() {
        if cfg!(windows) {
            return;
        }
        let r = RECIPES.iter().find(|r| r.eco == "lean").unwrap();
        let p = Part::from_recipe(r);
        let c = p.choose(Manager::Auto).unwrap();
        assert!(matches!(c.cmd, Cmd::Shell(_)));
        assert!(!c.sudo);
        let c = p.choose(Manager::Brew).unwrap();
        assert_eq!(c.cmd.text(), "brew install elan");
    }

    #[test]
    fn descriptor_setup() {
        let l = crate::langs::parse(
            r#"
id = "demo"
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
script = "curl https://example.com/demo.sh | sh"
"#,
        )
        .unwrap();
        let p = descriptor_parts(&l).unwrap();
        assert_eq!(p.check, vec!["demo", "--version"]);
        assert_eq!(p.choose(Manager::Brew).unwrap().cmd.text(), "brew install demo");
        let c = p.choose(Manager::Script).unwrap();
        assert!(c.script);
        assert!(!c.sudo);
    }

    #[test]
    fn recipes_have_check() {
        for r in RECIPES {
            assert!(!r.check.is_empty(), "{} 沒有 check", r.name);
            assert!(!r.docs.is_empty(), "{} 沒有 docs", r.name);
        }
    }
}
