//! Lean 的版本相容性：依專案的 lean-toolchain 挑相容的套件版本，並檢查共同依賴（mathlib、batteries…）的版本。
//!
//! Lean 的 .olean 跟 toolchain 綁在一起，依賴通常要跟專案用同一個 toolchain 才編得過。規則：
//! - 跟專案 toolchain 完全相同：相容
//! - 比專案舊：可能相容（原始碼多半能用新版編譯，但不保證），提醒
//! - 比專案新：不相容（可能用到專案的 toolchain 還沒有的功能）
use crate::git::{self, Remote, Resolved};
use serde_json::Value;
use std::cmp::Ordering;
use std::process::Command;

/// 每次安裝最多查幾個版本的 lean-toolchain（每個一次 HTTP 請求）
const MAX_PROBES: usize = 24;

/// 專案的 lean-toolchain，例如 leanprover/lean4:v4.20.0
pub fn project_toolchain() -> Option<String> {
    crate::read("lean-toolchain").map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// 實際會用的 toolchain：這個資料夾設了 elan override（rupm lean use-local）就是它，否則是 lean-toolchain。
/// 挑依賴版本、檢查相容都看這個，換成本機版本之後裝的依賴才會跟著相容。
pub fn effective_toolchain() -> Option<String> {
    let file = project_toolchain()?;
    crate::leantc::elan_home().and_then(|e| crate::leantc::override_for(&e, std::path::Path::new("."))).or(Some(file))
}

/// toolchain 的版本：leanprover/lean4:v4.20.0 → ([4,20,0], 正式版)；nightly 等回傳 None
pub fn tc_version(tc: &str) -> Option<(Vec<u64>, bool)> {
    let v = tc.rsplit(':').next().unwrap_or(tc).trim();
    let v = v.strip_prefix('v')?;
    let (nums, rest) = match v.split_once('-') {
        Some((a, b)) => (a, Some(b)),
        None => (v, None),
    };
    let nums: Vec<u64> = nums.split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    Some((nums, rest.is_none()))
}

/// 短的寫法：leanprover/lean4:v4.20.0 → v4.20.0
pub fn tc_short(tc: &str) -> &str {
    tc.rsplit(':').next().unwrap_or(tc).trim()
}

/// a 跟 b（專案）比：Equal 相容、Less 比專案舊、Greater 比專案新；看不懂的 None
pub fn tc_cmp(a: &str, project: &str) -> Option<Ordering> {
    if tc_short(a) == tc_short(project) {
        return Some(Ordering::Equal);
    }
    let (x, xs) = tc_version(a)?;
    let (y, ys) = tc_version(project)?;
    // 同一個版本號的 rc 比正式版舊
    Some(x.cmp(&y).then(xs.cmp(&ys)))
}

/// 讀 git 位址某個版本的檔案：GitHub 用 raw.githubusercontent.com，file:// 用 git show（測試用）
pub fn file_at(url: &str, rev: &str, path: &str) -> Option<String> {
    if let Some(dir) = url.strip_prefix("file://") {
        let out = Command::new("git").args(["-C", dir, "show", &format!("{rev}:{path}")]).output().ok()?;
        return out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string());
    }
    let repo = url.strip_prefix("https://github.com/")?.trim_end_matches('/').trim_end_matches(".git");
    crate::net::get_text(&format!("https://raw.githubusercontent.com/{repo}/{rev}/{path}"))
}

/// 某個版本的 lean-toolchain（子資料夾的套件先看子資料夾，再看 repo 根目錄）
pub fn toolchain_at(url: &str, rev: &str, subdir: Option<&str>) -> Option<String> {
    let sub = subdir.filter(|s| !s.is_empty()).and_then(|s| file_at(url, rev, &format!("{s}/lean-toolchain")));
    sub.or_else(|| file_at(url, rev, "lean-toolchain")).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub version: Resolved,
    pub toolchain: Option<String>,
}

/// 挑選的結果
#[derive(Debug)]
pub enum Pick {
    /// toolchain 完全相同
    Exact(Candidate),
    /// 沒有完全相同的，取 toolchain 比專案舊的最新版
    Older(Candidate),
    /// 全都比專案新（或讀不到 toolchain）：newest 是最新的版本
    None { newest: Option<Candidate> },
}

/// 候選版本：穩定版 tag 由新到舊，最後加上預設分支
pub fn candidates(remote: &Remote) -> Vec<Resolved> {
    let mut tags: Vec<_> = remote.tags.iter().filter_map(|(t, c)| git::version_key(t).map(|k| (k, t.clone(), c.clone()))).collect();
    tags.sort_by(|a, b| (!a.0.1, &a.0.0).cmp(&(!b.0.1, &b.0.0)).reverse());
    let mut v: Vec<Resolved> = tags.into_iter().map(|(_, t, c)| Resolved { label: t, commit: c }).collect();
    if let (Some(h), Some(c)) = (&remote.head, &remote.head_sha) {
        v.push(Resolved { label: h.clone(), commit: c.clone() });
    }
    v
}

/// 依專案的 toolchain 挑版本。Lean 生態常用 toolchain 當 tag（mathlib 的 v4.20.0），先直接看同名的 tag。
pub fn pick(url: &str, remote: &Remote, subdir: Option<&str>, project: &str) -> Pick {
    let all = candidates(remote);
    let mut order: Vec<&Resolved> = vec![];
    if let Some(same) = all.iter().find(|r| r.label == tc_short(project)) {
        order.push(same);
    }
    order.extend(all.iter().filter(|r| r.label != tc_short(project)));
    let mut newest: Option<Candidate> = None;
    let mut older: Option<Candidate> = None;
    for r in order.into_iter().take(MAX_PROBES) {
        let tc = toolchain_at(url, &r.commit, subdir);
        let c = Candidate { version: r.clone(), toolchain: tc.clone() };
        if newest.is_none() && r.label != tc_short(project) {
            newest = Some(c.clone());
        }
        match tc.as_deref().and_then(|t| tc_cmp(t, project)) {
            Some(Ordering::Equal) => return Pick::Exact(c),
            Some(Ordering::Less) if older.is_none() => older = Some(c),
            _ => {}
        }
    }
    match older {
        Some(c) => Pick::Older(c),
        None => Pick::None { newest },
    }
}

/// lake-manifest.json 的 (套件, commit)
pub fn manifest_packages(text: &str) -> Vec<(String, String)> {
    let Ok(m) = serde_json::from_str::<Value>(text) else { return vec![] };
    m["packages"]
        .as_array()
        .map(|a| a.iter().filter_map(|p| Some((p["name"].as_str()?.to_string(), p["rev"].as_str()?.to_string()))).collect())
        .unwrap_or_default()
}

/// 新依賴需要的共同依賴（mathlib、batteries…）跟專案現在用的版本不同的：(名稱, 專案的, 依賴要的)
pub fn shared_conflicts(dep_manifest: &str, project_manifest: &str) -> Vec<(String, String, String)> {
    let mine = manifest_packages(project_manifest);
    manifest_packages(dep_manifest)
        .into_iter()
        .filter_map(|(n, rev)| {
            let (_, have) = mine.iter().find(|(m, _)| m.eq_ignore_ascii_case(&n))?;
            (*have != rev).then(|| (n, have.clone(), rev))
        })
        .collect()
}

/// 安裝前的檢查：專案已經有的共同依賴，版本跟新依賴要的不同時提醒（lake 會用專案的版本）
pub fn warn_shared(url: &str, rev: &str, subdir: Option<&str>) {
    let Some(project) = crate::read("lake-manifest.json") else { return };
    let path = subdir.filter(|s| !s.is_empty()).map(|s| format!("{s}/lake-manifest.json")).unwrap_or_else(|| "lake-manifest.json".into());
    let Some(dep) = file_at(url, rev, &path) else { return };
    for (n, have, want) in shared_conflicts(&dep, &project) {
        esay!(
            "注意：{n} 版本不一致：專案用 {}，這個套件是用 {} 開發的；lake 會用專案的版本，編不過時請把兩邊對齊",
            &have[..12.min(have.len())],
            &want[..12.min(want.len())]
        );
    }
}

/// 最新的 Lean 正式版 toolchain（rupm new lean 用）
pub fn latest_toolchain() -> Option<String> {
    let r = git::ls_remote("https://github.com/leanprover/lean4").ok()?;
    let best = r.tags.iter().filter_map(|(t, _)| tc_version(t).filter(|(_, stable)| *stable).map(|(v, _)| (v, t.clone()))).max()?;
    Some(format!("leanprover/lean4:{}", best.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolchains() {
        assert_eq!(tc_version("leanprover/lean4:v4.20.0"), Some((vec![4, 20, 0], true)));
        assert_eq!(tc_version("leanprover/lean4:v4.21.0-rc3"), Some((vec![4, 21, 0], false)));
        assert_eq!(tc_version("leanprover/lean4:nightly-2024-01-01"), None);
        assert_eq!(tc_short("leanprover/lean4:v4.9.0"), "v4.9.0");
        let p = "leanprover/lean4:v4.20.0";
        assert_eq!(tc_cmp("leanprover/lean4:v4.20.0", p), Some(Ordering::Equal));
        assert_eq!(tc_cmp("v4.20.0", p), Some(Ordering::Equal));
        assert_eq!(tc_cmp("leanprover/lean4:v4.9.0", p), Some(Ordering::Less));
        assert_eq!(tc_cmp("leanprover/lean4:v4.20.0-rc1", p), Some(Ordering::Less));
        assert_eq!(tc_cmp("leanprover/lean4:v4.21.0", p), Some(Ordering::Greater));
        assert_eq!(tc_cmp("leanprover/lean4:nightly-2024-01-01", p), None);
    }

    #[test]
    fn shared() {
        let dep = r#"{"packages":[{"name":"mathlib","rev":"aaa"},{"name":"batteries","rev":"bbb"},{"name":"plausible","rev":"ccc"}]}"#;
        let mine = r#"{"packages":[{"name":"mathlib","rev":"aaa"},{"name":"batteries","rev":"xxx"}]}"#;
        assert_eq!(shared_conflicts(dep, mine), vec![("batteries".to_string(), "xxx".to_string(), "bbb".to_string())]);
    }
}
