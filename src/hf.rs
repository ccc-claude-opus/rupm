//! AI 模型（2.2）：Hugging Face Hub。
//!
//! 模型不在 rupm 索引裡：版本直接問 Hugging Face（`/api/models/<id>/revision/<rev>` 的 sha），
//! 下載交給官方的 `hf download`（`pip install -U huggingface_hub`），token 與要申請的模型都由 hf 自己處理。
//! rupm.lock 記下 commit，`rupm install` 照它下載同一個版本；`--to` 改放進專案的資料夾。

use crate::lock::{self, Locked};
use crate::net;
use serde_json::Value;
use std::path::Path;

const HF: &str = "https://huggingface.co";

/// 模型名稱：owner/name（少數舊模型沒有 owner）
pub fn valid_id(id: &str) -> bool {
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) && s != "." && s != "..";
    match id.split_once('/') {
        Some((a, b)) => ok(a) && ok(b),
        None => ok(id),
    }
}

/// 一個版本（分支、tag 或 commit）對應的 commit 與模型資料
fn resolve(id: &str, rev: &str) -> Result<(String, Value), String> {
    if !valid_id(id) {
        return Err(format!("模型名稱要寫成 owner/name（收到 {id}）"));
    }
    let m = net::get_json(&format!("{HF}/api/models/{id}/revision/{}", net::enc(rev)))?
        .ok_or_else(|| format!("Hugging Face 上找不到模型 {id}（或版本 {rev}）"))?;
    let sha = m["sha"].as_str().ok_or_else(|| format!("Hugging Face 沒有回傳 {id} 的 commit"))?.to_string();
    Ok((sha, m))
}

/// 用 hf download 下載某個 commit；dir 有給就放進那個資料夾，否則放 Hugging Face 的共用快取
pub fn download(id: &str, commit: &str, dir: Option<&str>, sync: bool) -> Result<(), String> {
    let mut args = vec!["download", id, "--revision", commit];
    if let Some(d) = dir {
        args.extend(["--local-dir", d]);
    }
    if !sync {
        println!("--no-sync：請自己執行 hf {}", args.join(" "));
        return Ok(());
    }
    crate::tool("hf", &args).map_err(|e| {
        if e.starts_with("找不到") {
            "找不到 hf（Hugging Face 的 CLI），請先安裝：pip install -U huggingface_hub（或加 --no-sync 只記到 rupm.lock）".to_string()
        } else {
            format!("{e}（要申請才能用的模型，先在 {HF}/{id} 申請，再用 hf auth login 登入）")
        }
    })
}

pub fn install(id: &str, version: Option<&str>, to: Option<&str>, sync: bool) -> Result<(), String> {
    let rev = version.unwrap_or("main");
    let (sha, m) = resolve(id, rev)?;
    if m["gated"].as_str().is_some() || m["gated"] == Value::Bool(true) {
        println!("注意：{id} 要先在 {HF}/{id} 申請使用權限，並用 hf auth login 登入");
    }
    download(id, &sha, to, sync)?;
    lock::record(Locked {
        eco: "hf".into(),
        name: id.to_string(),
        source: "huggingface".into(),
        rev: Some(rev.to_string()),
        commit: Some(sha.clone()),
        dir: to.map(String::from),
        ..Locked::default()
    })?;
    let at = to.map(|d| format!("資料夾 {d}")).unwrap_or_else(|| "Hugging Face 快取".into());
    let short = &sha[..12.min(sha.len())];
    if sync {
        println!("已下載 hf:{id} @ {rev}（{short}）到 {at}，記到 rupm.lock");
    } else {
        println!("已把 hf:{id} @ {rev}（{short}）記到 rupm.lock（還沒下載）");
    }
    if to.is_none() {
        println!("  Python：from huggingface_hub import snapshot_download; snapshot_download(\"{id}\", revision=\"{sha}\")");
    }
    Ok(())
}

/// rupm install（不帶參數）：照 rupm.lock 下載；放在資料夾的、資料夾已存在就略過
pub fn restore(p: &Locked, sync: bool) -> Result<bool, String> {
    if p.dir.as_deref().is_some_and(|d| Path::new(d).exists()) {
        return Ok(false);
    }
    let commit = p.commit.as_deref().or(p.rev.as_deref()).unwrap_or("main");
    download(&p.name, commit, p.dir.as_deref(), sync)?;
    Ok(true)
}

pub fn remove(id: &str) -> Result<(), String> {
    let dir = lock::Lock::load()?.and_then(|l| l.get("hf", id).and_then(|p| p.dir.clone()));
    lock::forget("hf", id)?;
    match dir {
        Some(d) => println!("已從 rupm.lock 移除 hf:{id}；模型檔還在 {d}，不要的話自己刪掉"),
        None => println!("已從 rupm.lock 移除 hf:{id}；模型檔還在 Hugging Face 快取，要清掉用 hf cache delete"),
    }
    Ok(())
}

/// 跟著分支（預設 main）的模型有沒有新的 commit；指定 commit 的不檢查
pub fn newer(p: &Locked) -> Option<crate::git::Resolved> {
    let rev = p.rev.as_deref().unwrap_or("main");
    if rev.len() == 40 && rev.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match resolve(&p.name, rev) {
        Ok((sha, _)) if Some(sha.as_str()) != p.commit.as_deref() => Some(crate::git::Resolved { label: rev.to_string(), commit: sha }),
        Ok(_) => None,
        Err(e) => {
            eprintln!("hf:{}：{e}", p.name);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
