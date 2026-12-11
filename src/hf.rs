//! AI 模型（2.2）與資料集（2.5）：Hugging Face Hub；本機執行模型（2.5）：llama.cpp。
//!
//! 模型、資料集都不在 rupm 索引裡：版本直接問 Hugging Face（`/api/<models|datasets>/<id>/revision/<rev>` 的 sha），
//! 下載交給官方的 `hf download`（`pip install -U huggingface_hub`），token 與要申請的模型都由 hf 自己處理。
//! rupm.lock 記下 commit，`rupm install` 照它下載同一個版本；`--to` 改放進專案的資料夾。
//!
//! GGUF 模型（repo 裡有 .gguf 檔）只下載一個量化版本（預設 Q4_K_M，`--quant` 指定），檔名記在 rupm.lock 的 `file`。
//! `rupm serve` / `rupm run` 把那個檔案交給 llama.cpp 的 `llama-server`（OpenAI 相容的 API）或 `llama-cli`。

use crate::lock::{self, Locked};
use crate::net;
use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const HF: &str = "https://huggingface.co";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Model,
    Dataset,
}

impl Kind {
    pub fn of(eco: &str) -> Kind {
        if eco == "dataset" { Kind::Dataset } else { Kind::Model }
    }
    fn eco(self) -> &'static str {
        match self {
            Kind::Model => "hf",
            Kind::Dataset => "dataset",
        }
    }
    fn api(self) -> &'static str {
        match self {
            Kind::Model => "models",
            Kind::Dataset => "datasets",
        }
    }
    fn noun(self) -> &'static str {
        match self {
            Kind::Model => "模型",
            Kind::Dataset => "資料集",
        }
    }
    fn web(self, id: &str) -> String {
        match self {
            Kind::Model => format!("{HF}/{id}"),
            Kind::Dataset => format!("{HF}/datasets/{id}"),
        }
    }
}

/// 名稱：owner/name（少數舊模型沒有 owner）
pub fn valid_id(id: &str) -> bool {
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) && s != "." && s != "..";
    match id.split_once('/') {
        Some((a, b)) => ok(a) && ok(b),
        None => ok(id),
    }
}

/// https://huggingface.co/owner/name（或 /datasets/owner/name、後面的 /tree/main 之類）→ (Kind, id)
pub fn parse_url(s: &str) -> Option<(Kind, String)> {
    let rest = s.strip_prefix("https://huggingface.co/").or_else(|| s.strip_prefix("huggingface.co/")).or_else(|| s.strip_prefix("hf.co/"))?;
    let (kind, rest) = match rest.strip_prefix("datasets/") {
        Some(r) => (Kind::Dataset, r),
        None => (Kind::Model, rest),
    };
    let parts: Vec<&str> = rest.trim_end_matches('/').split('/').take(2).collect();
    let id = parts.join("/");
    valid_id(&id).then_some((kind, id))
}

/// 一個版本（分支、tag 或 commit）對應的 commit 與資料（含檔案清單與大小）
fn resolve(kind: Kind, id: &str, rev: &str) -> Result<(String, Value), String> {
    if !valid_id(id) {
        return Err(format!("{}名稱要寫成 owner/name（收到 {id}）", kind.noun()));
    }
    let m = net::get_json(&format!("{HF}/api/{}/{id}/revision/{}?blobs=true", kind.api(), net::enc(rev)))?
        .ok_or_else(|| format!("Hugging Face 上找不到{} {id}（或版本 {rev}）", kind.noun()))?;
    let sha = m["sha"].as_str().ok_or_else(|| format!("Hugging Face 沒有回傳 {id} 的 commit"))?.to_string();
    Ok((sha, m))
}

// ---------------------------------------------------------------- GGUF

#[derive(Debug, Clone, PartialEq)]
pub struct Gguf {
    pub file: String,
    pub quant: String,
    pub size: u64,
    pub parts: u32,
}

impl Gguf {
    /// hf download 要下載的：一般檔案用檔名，分割檔用 --include 的萬用字元
    fn pattern(&self) -> String {
        if self.parts > 1 {
            Regex::new(r"(?i-u)-00001-of-\d{5}\.gguf$").unwrap().replace(&self.file, "-*-of-*.gguf").to_string()
        } else {
            self.file.clone()
        }
    }
}

/// 預設的量化版本（跟網站 site/src/hf.js 的 QUANT_ORDER 一樣）
const QUANT_ORDER: [&str; 10] = ["Q4_K_M", "Q4_K_S", "Q4_0", "IQ4_XS", "IQ4_NL", "Q5_K_M", "Q6_K", "Q8_0", "BF16", "F16"];

/// repo 裡的 GGUF 檔：分割檔只列第一個（大小是全部加起來），不含視覺模型的 mmproj
pub fn gguf_files(siblings: &[Value]) -> Vec<Gguf> {
    let split = Regex::new(r"(?i-u)-(\d{5})-of-(\d{5})\.gguf$").unwrap();
    let quant = Regex::new(r"(?i-u)((?:UD-)?(?:IQ\d\w*|Q\d\w*|BF16|F16|F32|MXFP4\w*))$").unwrap();
    let names: Vec<(&str, u64)> = siblings.iter().filter_map(|s| Some((s["rfilename"].as_str()?, s["size"].as_u64().unwrap_or(0)))).collect();
    let mut out = vec![];
    for &(f, size) in &names {
        if !f.to_lowercase().ends_with(".gguf") || f.to_lowercase().contains("mmproj") {
            continue;
        }
        let (stem, size, parts) = match split.captures(f) {
            Some(c) if &c[1] != "00001" => continue,
            Some(c) => {
                let prefix = &f[..f.len() - c[0].len()];
                let total = names.iter().filter(|(n, _)| n.starts_with(&format!("{prefix}-")) && split.is_match(n)).map(|(_, s)| s).sum();
                (prefix.to_string(), total, c[2].parse().unwrap_or(1))
            }
            None => (f[..f.len() - 5].to_string(), size, 1),
        };
        let stem = stem.rsplit('/').next().unwrap_or(&stem).to_string();
        let q = quant.captures(&stem).map(|c| c[1].to_uppercase()).unwrap_or(stem);
        out.push(Gguf { file: f.to_string(), quant: q, size, parts });
    }
    out
}

/// 挑一個 GGUF 檔：want 是 --quant（例如 Q8_0）；沒指定就照 QUANT_ORDER，都沒有就用最小的
pub fn pick_gguf(files: &[Gguf], want: Option<&str>) -> Result<Gguf, String> {
    if let Some(w) = want {
        let w = w.to_uppercase();
        return files
            .iter()
            .find(|f| f.quant == w)
            .or_else(|| files.iter().find(|f| f.file.to_uppercase().contains(&w)))
            .cloned()
            .ok_or_else(|| format!("沒有 {w} 這個量化版本；可以用：{}", files.iter().map(|f| f.quant.as_str()).collect::<Vec<_>>().join("、")));
    }
    for q in QUANT_ORDER {
        if let Some(f) = files.iter().find(|f| f.quant == q) {
            return Ok(f.clone());
        }
    }
    files.iter().min_by_key(|f| f.size).cloned().ok_or_else(|| "沒有 GGUF 檔".to_string())
}

fn gb(n: u64) -> String {
    if n >= 1_000_000_000 { format!("{:.1} GB", n as f64 / 1e9) } else { format!("{} MB", n / 1_000_000) }
}

// ---------------------------------------------------------------- 下載

/// 用 hf download 下載某個 commit（gguf 有給就只下載那個檔案）；回傳下載到的路徑（gguf 是檔案，否則是資料夾）
fn download(kind: Kind, id: &str, commit: &str, gguf: Option<&Gguf>, dir: Option<&str>, sync: bool) -> Result<Option<PathBuf>, String> {
    let mut args: Vec<String> = vec!["download".into()];
    if kind == Kind::Dataset {
        args.extend(["--repo-type".into(), "dataset".into()]);
    }
    args.push(id.into());
    if let Some(g) = gguf {
        if g.parts > 1 {
            args.extend(["--include".into(), g.pattern()]);
        } else {
            args.push(g.file.clone());
        }
    }
    args.extend(["--revision".into(), commit.into()]);
    if let Some(d) = dir {
        args.extend(["--local-dir".into(), d.into()]);
    }
    if !sync {
        println!("--no-sync：請自己執行 hf {}", args.join(" "));
        return Ok(None);
    }
    // hf 把進度印在 stderr、最後在 stdout 印出下載到的路徑
    println!("\x1b[2m→ hf {}\x1b[0m", args.join(" "));
    let out = Command::new("hf").args(&args).stderr(Stdio::inherit()).output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "找不到 hf（Hugging Face 的 CLI），請先安裝：pip install -U huggingface_hub（或加 --no-sync 只記到 rupm.lock）".to_string()
        } else {
            format!("執行 hf 失敗：{e}")
        }
    })?;
    if !out.status.success() {
        return Err(format!(
            "hf 結束碼 {}。網路錯誤可以重試；Xet 下載卡住或連不上時，可以設 HF_HUB_DISABLE_XET=1 再試。要申請才能用的{}，先在 {} 申請，再用 hf auth login 登入",
            out.status.code().unwrap_or(-1),
            kind.noun(),
            kind.web(id)
        ));
    }
    let printed = String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("").trim().to_string();
    let mut path = PathBuf::from(printed);
    if let Some(g) = gguf {
        if path.is_dir() {
            path = path.join(&g.file);
        }
    }
    Ok(Some(path))
}

fn gated(m: &Value) -> bool {
    m["gated"].as_str().is_some() || m["gated"] == Value::Bool(true)
}

pub fn install(kind: Kind, id: &str, version: Option<&str>, to: Option<&str>, sync: bool, quant: Option<&str>) -> Result<(), String> {
    let rev = version.unwrap_or("main");
    let (sha, m) = resolve(kind, id, rev)?;
    if gated(&m) {
        println!("注意：{id} 要先在 {} 申請使用權限，並用 hf auth login 登入", kind.web(id));
    }
    let files = if kind == Kind::Model { gguf_files(m["siblings"].as_array().map(|a| a.as_slice()).unwrap_or(&[])) } else { vec![] };
    let gguf = if files.is_empty() {
        if quant.is_some() {
            return Err(format!("{id} 沒有 GGUF 檔，不能用 --quant"));
        }
        None
    } else {
        let g = pick_gguf(&files, quant)?;
        if files.len() > 1 {
            println!("GGUF：下載 {}（{}，{}）；其他版本用 --quant 指定：{}", g.file, g.quant, gb(g.size), files.iter().map(|f| f.quant.as_str()).collect::<Vec<_>>().join("、"));
        }
        Some(g)
    };
    let path = download(kind, id, &sha, gguf.as_ref(), to, sync)?;
    lock::record(Locked {
        eco: kind.eco().into(),
        name: id.to_string(),
        source: "huggingface".into(),
        rev: Some(rev.to_string()),
        commit: Some(sha.clone()),
        file: gguf.as_ref().map(|g| g.file.clone()),
        dir: to.map(String::from),
        ..Locked::default()
    })?;
    let at = to.map(|d| format!("資料夾 {d}")).unwrap_or_else(|| "Hugging Face 快取".into());
    let short = &sha[..12.min(sha.len())];
    let spec = format!("{}:{id}", kind.eco());
    if sync {
        println!("已下載 {spec} @ {rev}（{short}）到 {at}，記到 rupm.lock");
        if let Some(p) = &path {
            println!("  路徑：{}", p.display());
        }
    } else {
        println!("已把 {spec} @ {rev}（{short}）記到 rupm.lock（還沒下載）");
    }
    if gguf.is_some() {
        println!("  本機執行：rupm serve {spec}（OpenAI 相容的 API）或 rupm run {spec}（直接對話），需要 llama.cpp");
    } else if kind == Kind::Dataset {
        println!("  Python：from datasets import load_dataset; load_dataset(\"{id}\", revision=\"{sha}\")");
    } else if to.is_none() {
        println!("  Python：from huggingface_hub import snapshot_download; snapshot_download(\"{id}\", revision=\"{sha}\")");
    }
    Ok(())
}

fn locked_gguf(p: &Locked) -> Option<Gguf> {
    let file = p.file.clone()?;
    let parts = Regex::new(r"(?i-u)-00001-of-(\d{5})\.gguf$").unwrap().captures(&file).and_then(|c| c[1].parse().ok()).unwrap_or(1);
    Some(Gguf { file, quant: String::new(), size: 0, parts })
}

/// rupm install（不帶參數）：照 rupm.lock 下載；放在資料夾的、資料夾已存在就略過
pub fn restore(p: &Locked, sync: bool) -> Result<bool, String> {
    if p.dir.as_deref().is_some_and(|d| Path::new(d).exists()) {
        return Ok(false);
    }
    let commit = p.commit.as_deref().or(p.rev.as_deref()).unwrap_or("main");
    download(Kind::of(&p.eco), &p.name, commit, locked_gguf(p).as_ref(), p.dir.as_deref(), sync)?;
    Ok(true)
}

/// rupm update：下載新的 commit（GGUF 的檔名照舊；新版沒有那個檔案時重新挑）
pub fn upgrade(p: &mut Locked, commit: &str, sync: bool) -> Result<(), String> {
    let kind = Kind::of(&p.eco);
    let mut g = locked_gguf(p);
    if g.is_some() {
        let (_, m) = resolve(kind, &p.name, commit)?;
        let files = gguf_files(m["siblings"].as_array().map(|a| a.as_slice()).unwrap_or(&[]));
        if !files.iter().any(|f| Some(&f.file) == p.file.as_ref()) {
            let n = pick_gguf(&files, None)?;
            p.file = Some(n.file.clone());
            g = Some(n);
        }
    }
    download(kind, &p.name, commit, g.as_ref(), p.dir.as_deref(), sync)?;
    p.commit = Some(commit.to_string());
    Ok(())
}

pub fn remove(kind: Kind, id: &str) -> Result<(), String> {
    let dir = lock::Lock::load()?.and_then(|l| l.get(kind.eco(), id).and_then(|p| p.dir.clone()));
    lock::forget(kind.eco(), id)?;
    let spec = format!("{}:{id}", kind.eco());
    match dir {
        Some(d) => println!("已從 rupm.lock 移除 {spec}；檔案還在 {d}，不要的話自己刪掉"),
        None => println!("已從 rupm.lock 移除 {spec}；檔案還在 Hugging Face 快取，要清掉用 hf cache delete"),
    }
    Ok(())
}

/// 跟著分支（預設 main）的有沒有新的 commit；指定 commit 的不檢查
pub fn newer(p: &Locked) -> Option<crate::git::Resolved> {
    let rev = p.rev.as_deref().unwrap_or("main");
    if rev.len() == 40 && rev.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match resolve(Kind::of(&p.eco), &p.name, rev) {
        Ok((sha, _)) if Some(sha.as_str()) != p.commit.as_deref() => Some(crate::git::Resolved { label: rev.to_string(), commit: sha }),
        Ok(_) => None,
        Err(e) => {
            eprintln!("{}:{}：{e}", p.eco, p.name);
            None
        }
    }
}

// ---------------------------------------------------------------- 本機執行（llama.cpp）

/// serve / run 要用的 GGUF 檔：rupm.lock 裡有就照 lock 的 commit 與檔案；沒有就下載最新版（不寫 rupm.lock）。
/// 沒有 GGUF 檔的模型會改找 <名稱>-GGUF（同一個作者），再沒有就列出 Hugging Face 上的 GGUF 版本。
fn local_model(id: Option<&str>, quant: Option<&str>) -> Result<(String, PathBuf), String> {
    let lock = lock::Lock::load()?;
    let ggufs: Vec<&Locked> = lock.as_ref().map(|l| l.packages.iter().filter(|p| p.eco == "hf" && p.file.is_some()).collect()).unwrap_or_default();
    let id = match id {
        Some(i) => i.to_string(),
        None => match ggufs.as_slice() {
            [one] => one.name.clone(),
            [] => return Err("要指定模型，例如 rupm serve hf:Qwen/Qwen3-0.6B-GGUF（rupm.lock 裡沒有 GGUF 模型）".into()),
            many => return Err(format!("rupm.lock 有好幾個 GGUF 模型，請指定一個：{}", many.iter().map(|p| format!("hf:{}", p.name)).collect::<Vec<_>>().join("、"))),
        },
    };
    if quant.is_none() {
        if let Some(p) = ggufs.iter().find(|p| p.name.eq_ignore_ascii_case(&id)) {
            let commit = p.commit.as_deref().unwrap_or("main");
            let path = download(Kind::Model, &p.name, commit, locked_gguf(p).as_ref(), p.dir.as_deref(), true)?.ok_or("下載失敗")?;
            return Ok((p.name.clone(), path));
        }
    }
    let (mut sha, m) = resolve(Kind::Model, &id, "main")?;
    let mut id = id;
    let mut files = gguf_files(m["siblings"].as_array().map(|a| a.as_slice()).unwrap_or(&[]));
    if files.is_empty() {
        let alt = format!("{id}-GGUF");
        match resolve(Kind::Model, &alt, "main") {
            Ok((s, mm)) if !gguf_files(mm["siblings"].as_array().map(|a| a.as_slice()).unwrap_or(&[])).is_empty() => {
                println!("{id} 沒有 GGUF 檔，改用 {alt}");
                files = gguf_files(mm["siblings"].as_array().map(|a| a.as_slice()).unwrap_or(&[]));
                (id, sha) = (alt, s);
            }
            _ => {
                let short = id.rsplit('/').next().unwrap_or(&id);
                let hits = net::get_json(&format!("{HF}/api/models?search={}&filter=gguf&sort=downloads&direction=-1&limit=5", net::enc(short)))
                    .ok()
                    .flatten()
                    .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x["id"].as_str().map(|s| format!("hf:{s}"))).collect::<Vec<_>>()))
                    .unwrap_or_default();
                let tip = if hits.is_empty() { String::new() } else { format!("；Hugging Face 上的 GGUF 版本：{}", hits.join("、")) };
                return Err(format!("{id} 沒有 GGUF 檔，llama.cpp 不能直接用{tip}"));
            }
        }
    }
    let g = pick_gguf(&files, quant)?;
    println!("用 {id} 的 {}（{}，{}）；沒有記到 rupm.lock，要固定版本：rupm install hf:{id}", g.file, g.quant, gb(g.size));
    let path = download(Kind::Model, &id, &sha, Some(&g), None, true)?.ok_or("下載失敗")?;
    Ok((id, path))
}

/// llama.cpp 預設照模型上限開 context（Qwen3 是 40960，光 KV cache 就要好幾 GB，
/// 8 GB 的電腦會被拖垮），所以沒自己指定 -c / --ctx-size 時，rupm 帶 -c 4096
const DEFAULT_CTX: &str = "4096";

fn with_ctx(args: &mut Vec<String>, extra: &[String]) {
    let has = extra.iter().any(|a| a == "-c" || a == "--ctx-size" || a.starts_with("--ctx-size=") || (a.starts_with("-c") && a[2..].parse::<u64>().is_ok()));
    if !has {
        args.extend(["-c".into(), DEFAULT_CTX.into()]);
    }
    args.extend(extra.iter().cloned());
}

fn llama(prog: &str, args: &[String]) -> Result<(), String> {
    println!("\x1b[2m→ {prog} {}\x1b[0m", args.join(" "));
    let status = Command::new(prog).args(args).status().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("找不到 {prog}，請先安裝 llama.cpp：brew install llama.cpp（macOS、Linux），或從 https://github.com/ggml-org/llama.cpp/releases 下載")
        } else {
            format!("執行 {prog} 失敗：{e}")
        }
    })?;
    if status.success() { Ok(()) } else { Err(format!("{prog} 結束碼 {}", status.code().unwrap_or(-1))) }
}

/// rupm serve：llama-server，OpenAI 相容的 API
pub fn serve(id: Option<&str>, quant: Option<&str>, host: &str, port: &str, extra: &[String]) -> Result<(), String> {
    let (id, path) = local_model(id, quant)?;
    let base = format!("http://{host}:{port}/v1");
    println!("\n模型 {id}\nOpenAI 相容的 API：{base}（模型名稱 {id}）\n試試看：curl {base}/chat/completions -H 'Content-Type: application/json' -d '{{\"model\":\"{id}\",\"messages\":[{{\"role\":\"user\",\"content\":\"你好\"}}]}}'\n網頁介面：http://{host}:{port}/    Ctrl-C 停止\n");
    let mut args: Vec<String> = vec!["-m".into(), path.to_string_lossy().into(), "--host".into(), host.into(), "--port".into(), port.into(), "--alias".into(), id];
    with_ctx(&mut args, extra);
    llama("llama-server", &args)
}

/// rupm run：llama-cli 在終端機對話；有 prompt 就只回答一次
pub fn run(id: Option<&str>, quant: Option<&str>, prompt: Option<&str>, extra: &[String]) -> Result<(), String> {
    let (_, path) = local_model(id, quant)?;
    let mut args: Vec<String> = vec!["-m".into(), path.to_string_lossy().into()];
    if let Some(p) = prompt {
        args.extend(["-p".into(), p.into(), "-st".into()]);
    }
    with_ctx(&mut args, extra);
    llama("llama-cli", &args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ctx_default() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut a = vec![];
        with_ctx(&mut a, &v(&["-ngl", "99"]));
        assert_eq!(a, v(&["-c", "4096", "-ngl", "99"]));
        for e in [v(&["-c", "8192"]), v(&["--ctx-size", "8192"]), v(&["--ctx-size=8192"])] {
            let mut a = vec![];
            with_ctx(&mut a, &e);
            assert_eq!(a, e);
        }
    }

    #[test]
    fn ids() {
        assert!(valid_id("Qwen/Qwen3-0.6B"));
        assert!(valid_id("gpt2"));
        assert!(valid_id("sentence-transformers/all-MiniLM-L6-v2"));
        assert!(!valid_id("a/b/c"));
        assert!(!valid_id("../x"));
        assert!(!valid_id("a b/c"));
        assert!(!valid_id(""));
    }

    #[test]
    fn urls() {
        assert_eq!(parse_url("https://huggingface.co/HuggingFaceTB/SmolLM2-360M-Instruct"), Some((Kind::Model, "HuggingFaceTB/SmolLM2-360M-Instruct".into())));
        assert_eq!(parse_url("https://huggingface.co/Qwen/Qwen3-0.6B-GGUF/tree/main"), Some((Kind::Model, "Qwen/Qwen3-0.6B-GGUF".into())));
        assert_eq!(parse_url("https://huggingface.co/datasets/rajpurkar/squad"), Some((Kind::Dataset, "rajpurkar/squad".into())));
        assert_eq!(parse_url("https://github.com/a/b"), None);
    }

    #[test]
    fn gguf_pick() {
        let s = json!([
            {"rfilename": "README.md", "size": 10},
            {"rfilename": "Qwen3-0.6B-Q8_0.gguf", "size": 639},
            {"rfilename": "Qwen3-0.6B-Q4_K_M.gguf", "size": 397},
            {"rfilename": "Qwen3-0.6B-UD-Q4_K_XL.gguf", "size": 405},
            {"rfilename": "mmproj-F16.gguf", "size": 100},
            {"rfilename": "BF16/Big-BF16-00001-of-00002.gguf", "size": 600},
            {"rfilename": "BF16/Big-BF16-00002-of-00002.gguf", "size": 500},
        ]);
        let f = gguf_files(s.as_array().unwrap());
        let quants: Vec<&str> = f.iter().map(|g| g.quant.as_str()).collect();
        assert_eq!(quants, ["Q8_0", "Q4_K_M", "UD-Q4_K_XL", "BF16"], "不含 mmproj，分割檔只算一個");
        assert_eq!(pick_gguf(&f, None).unwrap().quant, "Q4_K_M");
        assert_eq!(pick_gguf(&f, Some("q8_0")).unwrap().file, "Qwen3-0.6B-Q8_0.gguf");
        let big = pick_gguf(&f, Some("BF16")).unwrap();
        assert_eq!((big.size, big.parts), (1100, 2));
        assert_eq!(big.pattern(), "BF16/Big-BF16-*-of-*.gguf");
        assert!(pick_gguf(&f, Some("Q3_K")).unwrap_err().contains("Q4_K_M"));
        // 只有一種：就用它
        let one = gguf_files(json!([{"rfilename": "smollm2-360m-instruct-q8_0.gguf", "size": 386}]).as_array().unwrap());
        assert_eq!(pick_gguf(&one, None).unwrap().quant, "Q8_0");
    }
}
