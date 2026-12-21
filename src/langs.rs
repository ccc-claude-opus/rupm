//! 語言描述檔（langs/*.toml）：加一種語言只要寫一個描述檔，不必改 Rust 程式。
//! 編譯時嵌入 langs/ 的檔案；執行時再讀 ~/.rupm/langs/*.toml（同一個 id 以使用者的為準）。
//!
//! 兩種語言：
//! - indexed：套件在 rupm 索引裡（GitHub 上的 repo），依 install.style 加進專案
//!   - toml：在 manifest 的某個 table 加一行（Veryl）
//!   - command：執行指令（Zig 的 zig fetch --save）
//!   - vendor：下載到資料夾、更新檔案清單（Verilog IP）
//! - adapter：轉接別的網站搜尋（網站那邊做），安裝執行指令（Go、Julia）
use crate::git;
use crate::lock::{self, Locked};
use crate::{read, write};
use regex::RegexBuilder;
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;
use std::sync::OnceLock;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/langs_embedded.rs"));
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Lang {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// indexed 或 adapter
    pub kind: String,
    /// 依賴寫在哪個檔案（也用來判斷目前目錄是哪種專案）
    pub manifest: String,
    #[serde(default)]
    pub tool: Option<String>,
    /// 網站的語言目錄用的類別：proof、systems、web、general、functional、science、hardware
    #[serde(default)]
    pub category: Option<String>,
    /// 領域：lib 軟體套件（預設）、app 應用、hw 硬體專案、ai AI 模型
    #[serde(default)]
    pub area: Option<String>,
    /// 收錄時用來確認的檔案（{folder} 是資料夾名稱）；marker_match 都要符合、marker_reject 都不能符合
    #[serde(default)]
    pub markers: Vec<String>,
    #[serde(default)]
    pub marker_match: Vec<String>,
    #[serde(default)]
    pub marker_reject: Vec<String>,
    /// 有這些檔案就不算這種語言（例如純前端應用有 package.json 就不算）
    #[serde(default)]
    pub exclude_markers: Vec<String>,
    /// 從套件的 manifest 讀出它自己的名稱（依賴要用這個名稱）
    #[serde(default)]
    pub name: Option<NamePattern>,
    #[serde(default)]
    pub install: Install,
    #[serde(default)]
    pub new: Option<New>,
    #[serde(default)]
    pub list: Option<List>,
    /// 安裝語言環境（rupm setup）的配方
    #[serde(default)]
    pub setup: Option<Setup>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Install {
    #[serde(default)]
    pub style: String,
    pub table: Option<String>,
    pub entry: Option<String>,
    pub entry_git: Option<String>,
    /// 有子資料夾時的依賴寫法（git 依賴不支援子資料夾的語言，如 veryl：抓進快取後用 {src} 本機路徑）
    pub entry_subdir: Option<String>,
    /// 版本從哪裡來：tag（預設）或 veryl-pub
    pub versions: Option<String>,
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub command: Vec<String>,
    #[serde(default)]
    pub command_latest: Vec<String>,
    /// 沒指定版本時 {version} 換成什麼（例如 Go 的 latest）
    pub latest: Option<String>,
    /// 移除的方式：zon（編輯 build.zig.zon）
    pub remove: Option<String>,
    #[serde(default)]
    pub remove_command: Vec<String>,
    pub dir: Option<String>,
    pub filelist: Option<String>,
    /// vendor：下載後把資料夾裡的 .zip 解壓（資料集壓縮包：上傳 zip、下載自動解開）
    #[serde(default)]
    pub unzip: bool,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub skip_dirs: Vec<String>,
    /// style = "app"：下載後在應用資料夾裡執行的指令（例如 npm install）
    #[serde(default)]
    pub setup: Vec<String>,
    /// style = "app"：下載後印出的提示（{dir} 資料夾、{open} 是 open 找到的第一個檔案）
    #[serde(default)]
    pub hints: Vec<String>,
    /// style = "app"：要開啟的檔案（*.xcworkspace 之類，依序找第一個）
    #[serde(default)]
    pub open: Vec<String>,
    /// style = "app"：應用資料夾裡有這個檔案才印出的提示（檔名 = 提示）
    #[serde(default)]
    pub hints_if: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct NamePattern {
    pub pattern: String,
}

/// 用描述檔的 [name] 從 manifest 內容讀出套件名稱
pub fn name_in(l: &Lang, manifest: &str) -> Option<String> {
    let p = l.name.as_ref()?;
    let re = RegexBuilder::new(&p.pattern).multi_line(true).build().ok()?;
    re.captures(manifest).and_then(|c| c.get(1)).map(|m| m.as_str().to_string())
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct New {
    pub command: Vec<String>,
    /// 先建立資料夾，在裡面執行
    #[serde(default)]
    pub in_dir: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct List {
    pub pattern: Option<String>,
    pub table: Option<String>,
}

/// 描述檔的 [setup]：rupm setup 用這個安裝語言環境。
/// check 省略時用 tool --version；指令都是完整的命令（例如 ["brew", "install", "go"]）。
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Setup {
    #[serde(default)]
    pub check: Vec<String>,
    /// 文件網址（沒有安裝指令時印這個）
    #[serde(default)]
    pub docs: String,
    #[serde(default)]
    pub brew: Vec<String>,
    #[serde(default)]
    pub apt: Vec<String>,
    #[serde(default)]
    pub dnf: Vec<String>,
    #[serde(default)]
    pub pacman: Vec<String>,
    #[serde(default)]
    pub winget: Vec<String>,
    /// 使用者級安裝（shell 指令，預設免 sudo）
    pub script: Option<String>,
    /// 更新已安裝的版本
    pub upgrade: Option<String>,
    /// script 需要 sudo
    #[serde(default)]
    pub sudo: bool,
}

pub fn parse(text: &str) -> Result<Lang, String> {
    let l: Lang = toml::from_str(text).map_err(|e| e.to_string())?;
    if l.id.is_empty() || !l.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) {
        return Err(format!("id 要是小寫英文與數字（收到 {:?}）", l.id));
    }
    if !matches!(l.kind.as_str(), "indexed" | "adapter") {
        return Err(format!("{}：kind 要是 indexed 或 adapter", l.id));
    }
    if !matches!(l.install.style.as_str(), "toml" | "command" | "vendor" | "app") {
        return Err(format!("{}：install.style 要是 toml、command、vendor 或 app", l.id));
    }
    Ok(l)
}

fn user_dir() -> Option<std::path::PathBuf> {
    let home = crate::publish::rupm_home()?;
    Some(home.join("langs"))
}

/// 所有語言（內建的加上 ~/.rupm/langs/ 的）
pub fn all() -> &'static [Lang] {
    static ALL: OnceLock<Vec<Lang>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<Lang> = vec![];
        let mut add = |file: &str, text: &str| match parse(text) {
            Ok(l) => {
                v.retain(|x| x.id != l.id);
                v.push(l);
            }
            Err(e) => esay!("rupm：語言描述檔 {file} 有錯：{e}"),
        };
        for (f, t) in embedded::EMBEDDED {
            add(f, t);
        }
        if let Some(d) = user_dir() {
            let mut files: Vec<_> = std::fs::read_dir(&d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect()).unwrap_or_default();
            files.sort();
            for f in files {
                if let Ok(t) = std::fs::read_to_string(&f) {
                    add(&f.display().to_string(), &t);
                }
            }
        }
        v
    })
}

/// 用 id 或別名找語言
pub fn get(id: &str) -> Option<&'static Lang> {
    let id = id.to_lowercase();
    all().iter().find(|l| l.id == id || l.aliases.iter().any(|a| *a == id))
}

pub fn ids() -> Vec<&'static str> {
    all().iter().map(|l| l.id.as_str()).collect()
}

/// 目前目錄是哪些描述檔語言的專案
pub fn detect(dir: &Path) -> Vec<&'static str> {
    all().iter().filter(|l| l.manifest_file(dir).is_some()).map(|l| l.id.as_str()).collect()
}

impl Lang {
    /// 領域，沒寫等於 lib
    pub fn area(&self) -> &str {
        self.area.as_deref().unwrap_or("lib")
    }

    /// dir 裡的 manifest 檔案；manifest 可以寫成 *.csproj（找第一個副檔名相符的檔案，依檔名排序）
    pub fn manifest_file(&self, dir: &Path) -> Option<std::path::PathBuf> {
        if self.manifest.is_empty() {
            return None;
        }
        if let Some(ext) = self.manifest.strip_prefix('*') {
            let mut found: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.to_string_lossy().ends_with(ext)).collect();
            found.sort();
            return found.into_iter().next();
        }
        let p = dir.join(&self.manifest);
        p.exists().then_some(p)
    }
}

/// 把 {key} 換成值（只換認得的，其他大括號原樣保留）
pub fn fill(t: &str, vars: &[(&str, &str)]) -> String {
    let mut s = t.to_string();
    for (k, v) in vars {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

fn run(cmd: &[String], dir: Option<&Path>) -> Result<(), String> {
    let (prog, args) = cmd.split_first().ok_or("描述檔的指令是空的")?;
    let args: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    crate::tool_in(dir, prog, &args)
}

// ---------------------------------------------------------------- toml 的 table（保留原本的排版）

fn key_of(line: &str) -> Option<String> {
    let l = line.trim();
    if l.starts_with('#') || l.starts_with('[') {
        return None;
    }
    let (k, _) = l.split_once('=')?;
    Some(k.trim().trim_matches('"').trim_matches('\'').to_string())
}

/// table 的範圍：(標題那一行, 結束的行)，沒有就 None
fn table_range(lines: &[&str], table: &str) -> Option<(usize, usize)> {
    let start = lines.iter().position(|l| l.trim() == format!("[{table}]"))?;
    let end = lines[start + 1..].iter().position(|l| l.trim_start().starts_with('[')).map(|i| start + 1 + i).unwrap_or(lines.len());
    Some((start, end))
}

fn toml_key(name: &str) -> String {
    if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { name.to_string() } else { format!("{name:?}") }
}

/// 在 [table] 裡設定 name = value；replace 為 false 時已經有就不動。回傳新的內容（沒變就 None）
pub fn toml_set(text: &str, table: &str, name: &str, value: &str, replace: bool) -> Option<String> {
    let mut lines: Vec<&str> = text.lines().collect();
    let line = format!("{} = {value}", toml_key(name));
    match table_range(&lines, table) {
        Some((start, end)) => {
            if let Some(i) = (start + 1..end).find(|&i| key_of(lines[i]).is_some_and(|k| k == name)) {
                if !replace || lines[i].trim() == line {
                    return None;
                }
                lines[i] = &line;
            } else {
                // 放在 table 最後一個非空行後面
                let mut at = end;
                while at > start + 1 && lines[at - 1].trim().is_empty() {
                    at -= 1;
                }
                lines.insert(at, &line);
            }
            Some(lines.join("\n") + "\n")
        }
        None => {
            let s = text.trim_end();
            Some(if s.is_empty() { format!("[{table}]\n{line}\n") } else { format!("{s}\n\n[{table}]\n{line}\n") })
        }
    }
}

pub fn toml_remove(text: &str, table: &str, name: &str) -> Option<String> {
    let mut lines: Vec<&str> = text.lines().collect();
    let (start, end) = table_range(&lines, table)?;
    let i = (start + 1..end).find(|&i| key_of(lines[i]).is_some_and(|k| k == name))?;
    lines.remove(i);
    Some(lines.join("\n") + "\n")
}

pub fn toml_keys(text: &str, table: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    table_range(&lines, table).map(|(s, e)| (s + 1..e).filter_map(|i| key_of(lines[i])).collect()).unwrap_or_default()
}

// ---------------------------------------------------------------- build.zig.zon

/// .dependencies 裡的名稱
pub fn zon_deps(text: &str) -> Vec<String> {
    let Some(at) = text.find(".dependencies") else { return vec![] };
    let re = RegexBuilder::new(r#"^\s*\.(@"[^"]+"|[A-Za-z_][\w]*)\s*=\s*\.\{"#).multi_line(true).build().unwrap();
    let body = zon_block(&text[at..]).unwrap_or("");
    re.captures_iter(body).map(|c| c[1].trim_start_matches("@\"").trim_end_matches('"').to_string()).collect()
}

/// 從 .{ 開始到對應的 } 的內容
fn zon_block(s: &str) -> Option<&str> {
    let open = s.find(".{")? + 2;
    let mut depth = 1;
    for (i, ch) in s[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[open..open + i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// 從 .dependencies 刪掉 .name = .{ ... },
pub fn zon_remove(text: &str, name: &str) -> Option<String> {
    let deps = text.find(".dependencies")?;
    let key = if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { format!(".{name}") } else { format!(".@\"{name}\"") };
    let rel = [format!("{key} "), format!("{key}=")].iter().filter_map(|k| text[deps..].find(k.as_str())).min()?;
    let start = deps + rel;
    let block = zon_block(&text[start..])?;
    let open = text[start..].find(".{")? + 2;
    let mut end = start + open + block.len() + 1; // 包含 }
    if text[end..].starts_with(',') {
        end += 1;
    }
    // 連同前面的縮排與後面的換行一起刪
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let start = if text[line_start..start].trim().is_empty() { line_start } else { start };
    if text[end..].starts_with('\n') {
        end += 1;
    }
    Some(format!("{}{}", &text[..start], &text[end..]))
}

// ---------------------------------------------------------------- Verilog 之類：下載到資料夾、更新檔案清單

fn hdl_files(root: &Path, exts: &[String], skip: &[String]) -> (Vec<String>, Vec<String>) {
    let mut files = vec![];
    let mut incdirs = vec![];
    fn walk(d: &Path, exts: &[String], skip: &[String], files: &mut Vec<String>, incdirs: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let n = e.file_name().to_string_lossy().to_lowercase();
            if p.is_dir() {
                if !n.starts_with('.') && !skip.iter().any(|s| *s == n) {
                    walk(&p, exts, skip, files, incdirs);
                }
            } else if let Some(ext) = p.extension().map(|x| x.to_string_lossy().to_lowercase()) {
                if !exts.contains(&ext) {
                    continue;
                }
                // 標頭檔（svh、vh）只加 +incdir+，不直接編譯
                if ext.ends_with('h') {
                    let dir = d.display().to_string();
                    if !incdirs.contains(&dir) {
                        incdirs.push(dir);
                    }
                } else {
                    files.push(p.display().to_string());
                }
            }
        }
    }
    walk(root, exts, skip, &mut files, &mut incdirs);
    (files, incdirs)
}

fn block_markers(name: &str) -> (String, String) {
    (format!("// >>> rupm {name}"), format!("// <<< rupm {name}"))
}

/// 檔案清單裡刪掉 name 的區塊
pub fn filelist_remove(text: &str, name: &str) -> Option<String> {
    let (b, e) = block_markers(name);
    let lines: Vec<&str> = text.lines().collect();
    let s = lines.iter().position(|l| l.strip_prefix(b.as_str()).is_some_and(|r| r.is_empty() || r.starts_with(' ')))?;
    let end = lines[s..].iter().position(|l| l.trim_end() == e).map(|i| s + i)?;
    let mut out: Vec<&str> = lines[..s].to_vec();
    out.extend(&lines[end + 1..]);
    Some(if out.is_empty() { String::new() } else { out.join("\n") + "\n" })
}

pub fn filelist_names(text: &str) -> Vec<String> {
    text.lines().filter_map(|l| l.strip_prefix("// >>> rupm ").and_then(|s| s.split_whitespace().next()).map(String::from)).collect()
}

// ---------------------------------------------------------------- 版本

/// Veryl.pub 的 releases：(版本, commit)，新的在前
pub fn veryl_pub(text: &str) -> Vec<(String, String)> {
    #[derive(Deserialize)]
    struct Pub {
        #[serde(default)]
        releases: Vec<Rel>,
    }
    #[derive(Deserialize)]
    struct Rel {
        version: String,
        revision: String,
    }
    let Ok(p) = toml::from_str::<Pub>(text) else { return vec![] };
    let mut v: Vec<(String, String)> = p.releases.into_iter().map(|r| (r.version, r.revision)).collect();
    v.sort_by(|a, b| git::version_key(&b.0).cmp(&git::version_key(&a.0)));
    v
}

/// 決定要裝哪個版本：(標籤, commit)
fn resolve(l: &Lang, git_url: &str, subdir: &str, want: Option<&str>) -> Result<(String, String), String> {
    let remote = git::ls_remote(git_url)?;
    if l.install.versions.as_deref() == Some("veryl-pub") {
        let head = remote.head_sha.clone().ok_or("找不到預設分支")?;
        let path = if subdir.is_empty() { "Veryl.pub".to_string() } else { format!("{subdir}/Veryl.pub") };
        let rels = crate::lean::file_at(git_url, &head, &path).map(|t| veryl_pub(&t)).unwrap_or_default();
        let fits = |v: &str| match want {
            None => true,
            Some(w) if git::is_req(w) => git::version_key(v).is_some_and(|(n, _)| git::satisfies(&n, w)),
            Some(w) => w.trim_start_matches('v') == v,
        };
        if let Some(r) = rels.iter().find(|(v, _)| fits(v)) {
            return Ok(r.clone());
        }
        if let Some(w) = want {
            // 不是版本範圍的（分支、tag 名）：直接用 git ref 解析
            if !git::is_req(w) {
                if let Some(r) = remote.resolve(Some(w), false) {
                    return Ok((r.label, r.commit));
                }
            }
            return Err(format!("{git_url} 的 Veryl.pub 沒有版本 {w}（有：{}）", rels.iter().map(|r| r.0.as_str()).collect::<Vec<_>>().join("、")));
        }
        // 還沒用 veryl publish 發佈：用最新的 tag
        let t = remote.resolve(None, true).filter(|r| git::version_key(&r.label).is_some());
        return t.map(|r| (r.label.trim_start_matches('v').to_string(), r.commit)).ok_or_else(|| format!("{git_url} 還沒有發佈任何版本（Veryl.pub 是空的，也沒有版本 tag）"));
    }
    let r = remote.resolve(want, want.is_none()).ok_or_else(|| format!("{git_url} 找不到 {}（可用 tag：{}）", want.unwrap_or("版本"), crate::project::recent_tags(&remote)))?;
    Ok((r.label, r.commit))
}

// ---------------------------------------------------------------- 安裝、移除、列出

/// 安裝。pkg：索引的資料（indexed）或 None（adapter）；pinned：rupm.lock 記錄的 (標籤, commit)，還原與升級時用
pub fn install(l: &Lang, name: &str, pkg: Option<&Value>, want: Option<&str>, sync: bool, pinned: Option<(&str, &str)>, replace: bool) -> Result<(), String> {
    let i = &l.install;
    let Some(pkg) = pkg else {
        // adapter：直接執行指令
        let cmd: Vec<String> = match want {
            None if !i.command_latest.is_empty() => i.command_latest.clone(),
            _ => i.command.clone(),
        };
        let version = want.map(String::from).or(i.latest.clone()).unwrap_or_default();
        let cmd: Vec<String> = cmd.iter().map(|c| fill(c, &[("name", name), ("version", &version)])).collect();
        if !sync {
            say!("--no-sync：請自己執行 {}", cmd.join(" "));
            return Ok(());
        }
        return run(&cmd, None);
    };
    let name = pkg["name"].as_str().unwrap_or(name).to_string();
    let inst = &pkg["install"];
    let repo = pkg["repo"].as_str().unwrap_or("");
    let git_url = inst["git"].as_str().map(String::from).unwrap_or_else(|| format!("https://github.com/{repo}"));
    let subdir = inst["subdir"].as_str().or(inst["subDir"].as_str()).or(pkg["path"].as_str()).unwrap_or("").to_string();
    let (label, commit) = match pinned {
        Some((l, c)) => (l.to_string(), c.to_string()),
        None => resolve(l, &git_url, &subdir, want)?,
    };
    let short = &commit[..12.min(commit.len())];
    // 依賴的名稱：套件 manifest 裡它自己的名稱；讀不到就用索引裡的名稱的最後一段（owner/repo 形式時用 repo）
    let own = (l.name.is_some() && !l.manifest.is_empty() && !l.manifest.contains('/'))
        .then(|| crate::lean::file_at(&git_url, &commit, &if subdir.is_empty() { l.manifest.clone() } else { format!("{subdir}/{}", l.manifest) }))
        .flatten()
        .and_then(|t| name_in(l, &t));
    let dep = own.unwrap_or_else(|| name.rsplit('/').next().unwrap_or(&name).to_string());
    let lock_dir: Option<String> = None;
    let vars = [("name", dep.as_str()), ("repo", repo), ("git", git_url.as_str()), ("version", label.as_str()), ("rev", label.as_str()), ("commit", commit.as_str()), ("subdir", subdir.as_str())];
    match i.style.as_str() {
        "toml" => {
            let table = i.table.as_deref().unwrap_or("dependencies");
            let on_github = !repo.is_empty() && git_url.starts_with("https://github.com/");
            let mut entry = if on_github { i.entry.as_deref() } else { i.entry_git.as_deref().or(i.entry.as_deref()) }.ok_or("描述檔缺少 install.entry")?;
            let mut vars: Vec<(&str, &str)> = vars.to_vec();
            let src_s: String;
            if !subdir.is_empty() {
                // 這個語言的 git 依賴多半不支援子資料夾（veryl 同 cargo、npm）：
                // 把子資料夾抓進 rupm 的快取，用本機路徑當依賴（rupm.lock 記下 git + commit，rupm install 會重新取得）
                match i.entry_subdir.as_deref() {
                    Some(es) => {
                        let home = crate::publish::rupm_home().ok_or("找不到 rupm 的資料夾（HOME 沒有設定）")?;
                        let owner_repo = git_url.trim_start_matches("https://github.com/").trim_end_matches(".git");
                        let src = home.join("cache").join("git").join(owner_repo.replace('/', "--")).join(format!("{short}-{}", subdir.replace('/', "__")));
                        if !src.is_dir() {
                            crate::app::fetch_dir(git_url.as_str(), commit.as_str(), subdir.as_str(), src.as_path())?;
                        }
                        src_s = src.to_string_lossy().to_string();
                        vars.push(("src", src_s.as_str()));
                        entry = es;
                    }
                    None => return Err(format!("{} 的 git 依賴不支援子資料夾（描述檔沒有 entry_subdir）", l.label)),
                }
            }
            let text = read(&l.manifest).ok_or_else(|| format!("目前目錄沒有 {}", l.manifest))?;
            match toml_set(&text, table, &dep, &fill(entry, &vars), replace) {
                Some(t) => {
                    write(&l.manifest, &t)?;
                    say!("已加到 {}：{dep} @ {label}（{short}）", l.manifest);
                }
                None => say!("{} 已經有 {dep}", l.manifest),
            }
            if sync && !i.after.is_empty() {
                run(&i.after, None)?;
            }
        }
        "command" => {
            if replace {
                remove_manifest(l, &dep, false)?;
            } else if list(l).contains(&dep) {
                say!("{} 已經有 {dep}", l.manifest);
                lock_it(l, &name, &git_url, &label, &commit, &subdir, None)?;
                return Ok(());
            }
            let cmd: Vec<String> = i.command.iter().map(|c| fill(c, &vars)).collect();
            if !sync {
                say!("--no-sync：請自己執行 {}", cmd.join(" "));
                return Ok(());
            }
            run(&cmd, None)?;
        }
        "app" => {
            // 應用：整個（子）資料夾下載到 ./<名稱>，不改任何專案檔；名稱用索引裡的名稱（owner/repo 形式時用最後一段）
            let short = name.rsplit('/').next().unwrap_or(&name).to_string();
            let dir = fill(i.dir.as_deref().unwrap_or("{name}"), &[("name", short.as_str())]);
            let dest = Path::new(&dir);
            if dest.exists() && !replace {
                say!("{dir} 已經存在，沒有重新下載");
            } else {
                if dest.exists() {
                    std::fs::remove_dir_all(dest).map_err(|e| format!("刪除 {dir} 失敗：{e}"))?;
                }
                crate::app::fetch_dir(&git_url, &commit, &subdir, dest)?;
                let _ = std::fs::remove_dir_all(dest.join(".git"));
                say!("已下載 {} {name} @ {label}（{short_commit}）到 {dir}", l.label, short_commit = &commit[..12.min(commit.len())]);
                if !i.setup.is_empty() {
                    let cmd: Vec<String> = i.setup.iter().map(|c| fill(c, &[("dir", dir.as_str())])).collect();
                    if sync {
                        run(&cmd, Some(dest))?;
                    } else {
                        say!("--no-sync：請自己執行 cd {dir} && {}", cmd.join(" "));
                    }
                }
            }
            let open = find_open(dest, &i.open).unwrap_or_else(|| dir.clone());
            let conditional = i.hints_if.iter().filter(|(f, _)| dest.join(f).exists()).map(|(_, h)| h);
            for h in i.hints.iter().chain(conditional) {
                say!("  {}", fill(h, &[("dir", dir.as_str()), ("open", open.as_str())]));
            }
        }
        "vendor" => {
            let dir = fill(i.dir.as_deref().unwrap_or("vendor/{name}"), &vars);
            let dest = Path::new(&dir);
            if dest.exists() {
                if !replace {
                    say!("{dir} 已經存在");
                    lock_it(l, &name, &git_url, &label, &commit, &subdir, None)?;
                    return Ok(());
                }
                std::fs::remove_dir_all(dest).map_err(|e| format!("刪除 {dir} 失敗：{e}"))?;
            }
            crate::app::fetch_dir(&git_url, &commit, &subdir, dest)?;
            let _ = std::fs::remove_dir_all(dest.join(".git"));
            if i.unzip {
                // 壓縮包（上傳 zip、下載自動解開）：解壓後移除 zip 本體
                let zips: Vec<std::path::PathBuf> = std::fs::read_dir(dest).map(|rd| {
                    rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "zip").unwrap_or(false)).collect()
                }).unwrap_or_default();
                for z in zips {
                    unzip_to(&z, dest)?;
                    let _ = std::fs::remove_file(&z);
                    say!("已解壓 {}", z.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                }
            }
            if let Some(fl) = &i.filelist {
                let (files, incdirs) = hdl_files(dest, &i.files, &i.skip_dirs);
                let (b, e) = block_markers(&dep);
                let mut block = format!("{b} @ {label} ({short})\n");
                for d in &incdirs {
                    block += &format!("+incdir+{d}\n");
                }
                for f in &files {
                    block += &format!("{f}\n");
                }
                block += &format!("{e}\n");
                let old = read(fl).unwrap_or_default();
                let old = filelist_remove(&old, &dep).unwrap_or(old);
                write(fl, &format!("{old}{block}"))?;
                say!("已下載 {dep} @ {label}（{short}）到 {dir}：{} 個 HDL 檔、{} 個 include 資料夾，列在 {fl}", files.len(), incdirs.len());
            } else {
                say!("已下載 {dep} @ {label}（{short}）到 {dir}");
            }
        }
        s => return Err(format!("不認得的 install.style {s}")),
    }
    lock_it(l, &name, &git_url, &label, &commit, &subdir, lock_dir.as_deref())
}

/// 解壓 zip：先用 unzip，沒有再用 python3 -m zipfile
fn unzip_to(zip: &Path, dest: &Path) -> Result<(), String> {
    let z = zip.to_string_lossy().to_string();
    let d = dest.to_string_lossy().to_string();
    let mut last = String::new();
    let py = crate::python();
    for cmd in [
        ("unzip", vec!["-o".to_string(), "-q".to_string(), z.clone(), "-d".to_string(), d.clone()]),
        (py.as_str(), vec!["-m".to_string(), "zipfile".to_string(), "-e".to_string(), z, d]),
    ] {
        match std::process::Command::new(cmd.0).args(&cmd.1).output() {
            Ok(o) if o.status.success() => return Ok(()),
            Ok(o) => last = String::from_utf8_lossy(&o.stderr).trim().to_string(),
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("解壓 {} 失敗：需要 unzip（或 python3）：{last}", zip.display()))
}

fn lock_it(l: &Lang, name: &str, git_url: &str, label: &str, commit: &str, subdir: &str, dir: Option<&str>) -> Result<(), String> {
    lock::record(Locked {
        eco: l.id.clone(),
        name: name.to_string(),
        // 有 dir 的（子資料夾 + 本機路徑安裝）記成 github，restore 時快取不見了會重新取得
        source: if dir.is_some() { "github".into() } else { "git".into() },
        git: Some(git_url.to_string()),
        rev: Some(label.to_string()),
        commit: Some(commit.to_string()),
        subdir: Some(subdir.to_string()).filter(|s| !s.is_empty()),
        dir: dir.map(String::from),
        ..Default::default()
    })
}

/// 專案裡這個依賴用的名稱：rupm.lock 有記錄就讀套件 manifest 裡的名稱
fn dep_name(l: &Lang, name: &str) -> String {
    let short = name.rsplit('/').next().unwrap_or(name).to_string();
    if list(l).contains(&short) {
        return short;
    }
    let lock = lock::Lock::load().ok().flatten();
    let own = lock.as_ref().and_then(|k| k.packages.iter().find(|p| p.eco == l.id && (p.name == name || p.name.rsplit('/').next() == Some(&short)))).and_then(|p| {
        let path = match p.subdir.as_deref() {
            Some(s) => format!("{s}/{}", l.manifest),
            None => l.manifest.clone(),
        };
        crate::lean::file_at(p.git.as_deref()?, p.commit.as_deref()?, &path).and_then(|t| name_in(l, &t))
    });
    own.unwrap_or(short)
}

/// 從 manifest（或資料夾、檔案清單）移除
pub fn remove_manifest(l: &Lang, name: &str, sync: bool) -> Result<(), String> {
    let i = &l.install;
    if i.style == "app" {
        // 應用資料夾裡可能有使用者的修改：不刪除，只從 rupm.lock 移除
        let short = name.rsplit('/').next().unwrap_or(name);
        let dir = fill(i.dir.as_deref().unwrap_or("{name}"), &[("name", short)]);
        if Path::new(&dir).exists() {
            say!("{dir} 資料夾保留（裡面可能有你的修改）；不需要的話請自己刪除");
        }
        return Ok(());
    }
    let dep = &dep_name(l, name);
    if !i.remove_command.is_empty() {
        let cmd: Vec<String> = i.remove_command.iter().map(|c| fill(c, &[("name", name)])).collect();
        return if sync { run(&cmd, None) } else { Ok(say!("--no-sync：請自己執行 {}", cmd.join(" "))) };
    }
    match (i.style.as_str(), i.remove.as_deref()) {
        (_, Some("zon")) => {
            let t = read(&l.manifest).ok_or_else(|| format!("目前目錄沒有 {}", l.manifest))?;
            match zon_remove(&t, dep) {
                Some(t) => {
                    write(&l.manifest, &t)?;
                    say!("已從 {} 移除 {dep}", l.manifest);
                }
                None => say!("{} 裡沒有 {dep}", l.manifest),
            }
        }
        ("toml", _) => {
            let t = read(&l.manifest).ok_or_else(|| format!("目前目錄沒有 {}", l.manifest))?;
            let t = toml_remove(&t, i.table.as_deref().unwrap_or("dependencies"), dep).ok_or_else(|| format!("{} 裡沒有 {dep}", l.manifest))?;
            write(&l.manifest, &t)?;
            say!("已從 {} 移除 {dep}", l.manifest);
            if sync && !i.after.is_empty() {
                run(&i.after, None)?;
            }
        }
        ("vendor", _) => {
            let dir = fill(i.dir.as_deref().unwrap_or("vendor/{name}"), &[("name", dep)]);
            let had = Path::new(&dir).exists();
            if had {
                std::fs::remove_dir_all(&dir).map_err(|e| format!("刪除 {dir} 失敗：{e}"))?;
            }
            if let Some(fl) = &i.filelist {
                if let Some(t) = read(fl).and_then(|t| filelist_remove(&t, dep)) {
                    write(fl, &t)?;
                }
            }
            if !had {
                return Err(format!("沒有 {dir}"));
            }
            say!("已刪除 {dir}");
        }
        _ => return Err(format!("{} 的描述檔沒有說怎麼移除套件", l.id)),
    }
    Ok(())
}

/// 目前專案的依賴
pub fn list(l: &Lang) -> Vec<String> {
    let Some(t) = l.manifest_file(Path::new(".")).and_then(|p| std::fs::read_to_string(p).ok()) else { return vec![] };
    if let Some(ls) = &l.list {
        if let Some(p) = &ls.pattern {
            let re = RegexBuilder::new(p).multi_line(true).build().map(|re| re.captures_iter(&t).map(|c| c.iter().skip(1).flatten().map(|m| m.as_str()).collect::<Vec<_>>().join(" ")).collect());
            return re.unwrap_or_default();
        }
        if let Some(tb) = &ls.table {
            return toml_keys(&t, tb);
        }
    }
    match (l.install.style.as_str(), l.install.remove.as_deref()) {
        (_, Some("zon")) => zon_deps(&t),
        ("toml", _) => toml_keys(&t, l.install.table.as_deref().unwrap_or("dependencies")),
        ("vendor", _) => {
            let dir = l.install.dir.as_deref().unwrap_or("vendor/{name}");
            filelist_names(&t).into_iter().filter(|n| Path::new(&fill(dir, &[("name", n)])).exists()).collect()
        }
        _ => vec![],
    }
}

/// dir 裡第一個符合 patterns（*.xcworkspace 之類）的檔案或資料夾，回傳含 dir 的路徑
fn find_open(dir: &Path, patterns: &[String]) -> Option<String> {
    let names: Vec<String> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    for p in patterns {
        let mut hits: Vec<&String> = names.iter().filter(|n| match p.strip_prefix('*') {
            Some(ext) => n.ends_with(ext),
            None => *n == p,
        }).collect();
        hits.sort();
        if let Some(n) = hits.first() {
            return Some(dir.join(n).to_string_lossy().to_string());
        }
    }
    None
}

/// 目前目錄（dir）像不像這種語言：有 markers 裡的檔案（{folder} 換成資料夾名稱），內容符合 marker_match、不符合 marker_reject
pub fn markers_match(l: &Lang, dir: &Path) -> bool {
    let folder = dir.canonicalize().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
    let ok = |text: &str| {
        let re = |p: &String| RegexBuilder::new(p).multi_line(true).build().map(|r| r.is_match(text)).unwrap_or(false);
        l.marker_match.iter().all(re) && !l.marker_reject.iter().any(re)
    };
    if l.exclude_markers.iter().any(|m| dir.join(fill(m, &[("folder", folder.as_str())])).exists()) {
        return false;
    }
    l.markers.iter().any(|m| std::fs::read_to_string(dir.join(fill(m, &[("folder", folder.as_str())]))).is_ok_and(|t| ok(&t)))
}

pub fn new_project(l: &Lang, name: &str) -> Result<(), String> {
    let n = l.new.as_ref().ok_or_else(|| format!("{} 的描述檔沒有 [new]", l.id))?;
    let cmd: Vec<String> = n.command.iter().map(|c| fill(c, &[("name", name)])).collect();
    if n.in_dir {
        std::fs::create_dir_all(name).map_err(|e| format!("建立 {name} 失敗：{e}"))?;
        let r = run(&cmd, Some(Path::new(name)));
        if r.is_err() {
            let _ = std::fs::remove_dir(name); // 只刪空目錄，不動已有檔案
        }
        r
    } else {
        run(&cmd, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_langs_parse() {
        let ids = ids();
        for id in ["veryl", "zig", "verilog", "go", "julia"] {
            assert!(ids.contains(&id), "{ids:?}");
        }
        assert_eq!(get("sv").unwrap().id, "verilog");
        assert_eq!(get("golang").unwrap().kind, "adapter");
        // 1.2 加的語言，每個都有類別
        for id in ["ruby", "php", "dart", "csharp", "gleam", "deno", "r"] {
            assert!(ids.contains(&id), "{id}");
        }
        assert_eq!(get("dotnet").unwrap().id, "csharp");
        assert_eq!(get("pub").unwrap().id, "dart");
        for l in all() {
            assert!(l.category.is_some(), "{} 沒有 category", l.id);
            assert!(["lib", "app", "hw", "ai", "data"].contains(&l.area()), "{} 的 area 不對", l.id);
        }
        // 2.0：硬體描述語言在 hw；沒寫 area 的等於 lib
        assert_eq!(get("verilog").unwrap().area(), "hw");
        assert_eq!(get("veryl").unwrap().area(), "hw");
        assert_eq!(get("zig").unwrap().area(), "lib");
        // 2.1：應用（style = "app"，沒有 manifest，不會被當成目前專案的語言）
        for id in ["arduino", "platformio"] {
            assert_eq!(get(id).unwrap().area(), "hw", "{id}");
        }
        for id in ["ios", "android", "react", "vue", "html", "flutter", "reactnative", "electron", "tauri"] {
            let l = get(id).unwrap();
            assert_eq!((l.area(), l.install.style.as_str(), l.manifest.as_str()), ("app", "app", ""), "{id}");
            assert!(!l.markers.is_empty() && (id == "tauri" || !l.marker_match.is_empty()), "{id}");
        }
        assert_eq!(get("xcode").unwrap().id, "ios");
        assert_eq!(get("flutter").unwrap().id, "flutter", "flutter 不再是 Dart 的別名");
        assert_eq!(get("rn").unwrap().id, "reactnative");
    }

    #[test]
    fn platformio_lib_deps() {
        let p = get("platformio").unwrap().list.as_ref().unwrap().pattern.clone().unwrap();
        let re = RegexBuilder::new(&p).multi_line(true).build().unwrap();
        let ini = "[env:uno]\nboard = uno\nbuild_flags =\n    -DFOO=1\nlib_deps =\n    adafruit/DHT sensor library@^1.4.6\n    fastled/FastLED @ 3.9.0\n    bblanchon/ArduinoJson\n";
        let got: Vec<String> = re.captures_iter(ini).map(|c| c.iter().skip(1).flatten().map(|m| m.as_str()).collect::<Vec<_>>().join(" ")).collect();
        assert_eq!(got, ["adafruit/DHT sensor library ^1.4.6", "fastled/FastLED 3.9.0", "bblanchon/ArduinoJson"]);
    }

    #[test]
    fn app_markers() {
        let base = std::env::temp_dir().join(format!("rupm-markers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        // iOS：{folder}.xcodeproj，SDKROOT = iphoneos；macOS 的不算
        let ios = base.join("Demo");
        std::fs::create_dir_all(ios.join("Demo.xcodeproj")).unwrap();
        std::fs::write(ios.join("Demo.xcodeproj/project.pbxproj"), "SDKROOT = iphoneos;").unwrap();
        assert!(markers_match(get("ios").unwrap(), &ios));
        std::fs::write(ios.join("Demo.xcodeproj/project.pbxproj"), "SDKROOT = macosx;").unwrap();
        assert!(!markers_match(get("ios").unwrap(), &ios));
        // React：react-dom 加建置工具；有 main / peerDependencies 的是函式庫
        let web = base.join("web");
        std::fs::create_dir_all(&web).unwrap();
        std::fs::write(web.join("package.json"), r#"{"private":true,"dependencies":{"react-dom":"19"},"devDependencies":{"vite":"6"}}"#).unwrap();
        assert!(markers_match(get("react").unwrap(), &web));
        std::fs::write(web.join("package.json"), r#"{"main":"index.js","peerDependencies":{"react-dom":"19"},"devDependencies":{"vite":"6"}}"#).unwrap();
        assert!(!markers_match(get("react").unwrap(), &web));
        // Android：app 模組有 applicationId
        let and = base.join("and");
        std::fs::create_dir_all(and.join("app")).unwrap();
        std::fs::write(and.join("app/build.gradle.kts"), "android { defaultConfig { applicationId = \"x.y\" } }").unwrap();
        assert!(markers_match(get("android").unwrap(), &and));
        // 純前端：index.html 有 script；加了 package.json 就不算
        let st = base.join("static");
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(st.join("index.html"), "<!DOCTYPE html><html><script src=\"app.js\"></script></html>").unwrap();
        assert!(markers_match(get("html").unwrap(), &st));
        std::fs::write(st.join("package.json"), "{}").unwrap();
        assert!(!markers_match(get("html").unwrap(), &st));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn manifest_glob_and_list_patterns() {
        let d = std::env::temp_dir().join(format!("rupm-langs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let cs = get("csharp").unwrap();
        assert!(cs.manifest_file(&d).is_none());
        std::fs::write(d.join("App.csproj"), "<Project>\n  <ItemGroup>\n    <PackageReference Include=\"Newtonsoft.Json\" Version=\"13.0.4\" />\n  </ItemGroup>\n</Project>\n").unwrap();
        assert_eq!(cs.manifest_file(&d).unwrap().file_name().unwrap(), "App.csproj");
        assert!(detect(&d).contains(&"csharp"));
        let _ = std::fs::remove_dir_all(&d);
        // [list] 的規則
        let caps = |id: &str, text: &str| -> Vec<String> {
            let re = RegexBuilder::new(get(id).unwrap().list.as_ref().unwrap().pattern.as_ref().unwrap()).multi_line(true).build().unwrap();
            re.captures_iter(text).map(|c| c.iter().skip(1).flatten().map(|m| m.as_str()).collect::<Vec<_>>().join(" ")).collect()
        };
        assert_eq!(caps("ruby", "source \"https://rubygems.org\"\ngem \"rails\", \"~> 8.0\"\ngem 'puma'\n"), ["rails ~> 8.0", "puma"]);
        assert_eq!(caps("csharp", "<PackageReference Include=\"Serilog\" Version=\"4.0.0\" />"), ["Serilog 4.0.0"]);
        assert_eq!(caps("php", "{\n  \"require\": {\n    \"monolog/monolog\": \"^3.0\"\n  }\n}"), ["monolog/monolog ^3.0"]);
        assert_eq!(caps("dart", "dependencies:\n  http: ^1.2.0\n  flutter:\n    sdk: flutter\n"), ["http ^1.2.0"]);
        assert_eq!(caps("deno", "{ \"imports\": { \"@std/path\": \"jsr:@std/path@^1.0.8\" } }"), ["@std/path ^1.0.8"]);
    }

    #[test]
    fn toml_table_edit() {
        let t = "[project]\nname = \"a\"\n\n[dependencies]\nx = { github = \"o/x\", version = \"0.1.0\" }\n\n[build]\nsources = [\"src\"]\n";
        let t2 = toml_set(t, "dependencies", "y", "{ github = \"o/y\", version = \"1.0.0\" }", false).unwrap();
        assert!(t2.contains("x = { github = \"o/x\", version = \"0.1.0\" }\ny = { github = \"o/y\", version = \"1.0.0\" }\n\n[build]"), "{t2}");
        assert!(toml_set(&t2, "dependencies", "y", "{}", false).is_none());
        let t3 = toml_set(&t2, "dependencies", "y", "{ version = \"2.0.0\" }", true).unwrap();
        assert!(t3.contains("y = { version = \"2.0.0\" }"));
        assert_eq!(toml_keys(&t3, "dependencies"), ["x", "y"]);
        let t4 = toml_remove(&t3, "dependencies", "x").unwrap();
        assert_eq!(toml_keys(&t4, "dependencies"), ["y"]);
        let t5 = toml_set("[project]\nname = \"a\"\n", "dependencies", "z", "1", false).unwrap();
        assert!(t5.ends_with("\n\n[dependencies]\nz = 1\n"), "{t5}");
    }

    #[test]
    fn zon_edit() {
        let t = ".{\n    .name = .demo,\n    .dependencies = .{\n        .zap = .{\n            .url = \"git+https://x/zap#abc\",\n            .hash = \"zap-1\",\n        },\n        .@\"known-folders\" = .{ .url = \"u\", .hash = \"h\" },\n    },\n    .paths = .{\"\"},\n}\n";
        assert_eq!(zon_deps(t), ["zap", "known-folders"]);
        let t2 = zon_remove(t, "zap").unwrap();
        assert_eq!(zon_deps(&t2), ["known-folders"]);
        assert!(t2.contains(".dependencies = .{\n        .@\"known-folders\""), "{t2}");
        let t3 = zon_remove(&t2, "known-folders").unwrap();
        assert!(zon_deps(&t3).is_empty() && t3.contains(".paths"), "{t3}");
    }

    #[test]
    fn pub_and_filelist() {
        let p = "# generated\n[[releases]]\nversion = \"0.1.0\"\nrevision = \"aaa\"\n\n[[releases]]\nversion = \"0.2.0\"\nrevision = \"bbb\"\n";
        assert_eq!(veryl_pub(p)[0], ("0.2.0".to_string(), "bbb".to_string()));
        let f = "// mine\nsrc/top.sv\n// >>> rupm uart2 @ v1 (abc)\n// <<< rupm uart2\n// >>> rupm uart @ v1 (abc)\nip/uart/rtl/uart.sv\n// <<< rupm uart\n// >>> rupm spi @ v2 (def)\n// <<< rupm spi\n";
        assert_eq!(filelist_names(f), ["uart2", "uart", "spi"]);
        assert_eq!(filelist_remove(f, "uart").unwrap(), "// mine\nsrc/top.sv\n// >>> rupm uart2 @ v1 (abc)\n// <<< rupm uart2\n// >>> rupm spi @ v2 (def)\n// <<< rupm spi\n");
        assert_eq!(fill("{ github = \"{repo}\" }", &[("repo", "o/r")]), "{ github = \"o/r\" }");
    }
}
