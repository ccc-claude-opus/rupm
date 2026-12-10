//! 用 git ls-remote 解析版本：tag / 分支 → commit SHA，以及「最新的穩定版 tag」。
use std::process::Command;

#[derive(Debug, Default, Clone)]
pub struct Remote {
    /// 預設分支（HEAD 指向的分支）
    pub head: Option<String>,
    pub head_sha: Option<String>,
    /// (tag, commit)；annotated tag 取它指向的 commit
    pub tags: Vec<(String, String)>,
    pub branches: Vec<(String, String)>,
}

pub fn is_sha(s: &str) -> bool {
    s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// 解析 `git ls-remote --symref <url> HEAD refs/heads/* refs/tags/*` 的輸出
pub fn parse_ls_remote(text: &str) -> Remote {
    let mut r = Remote::default();
    let mut peeled: Vec<(String, String)> = vec![];
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("ref: ") {
            if let Some((target, "HEAD")) = rest.split_once('\t') {
                r.head = target.strip_prefix("refs/heads/").map(String::from);
            }
            continue;
        }
        let Some((sha, name)) = line.split_once('\t') else { continue };
        if name == "HEAD" {
            r.head_sha = Some(sha.to_string());
        } else if let Some(t) = name.strip_prefix("refs/tags/") {
            match t.strip_suffix("^{}") {
                Some(t) => peeled.push((t.to_string(), sha.to_string())),
                None => r.tags.push((t.to_string(), sha.to_string())),
            }
        } else if let Some(b) = name.strip_prefix("refs/heads/") {
            r.branches.push((b.to_string(), sha.to_string()));
        }
    }
    for (t, sha) in peeled {
        if let Some(e) = r.tags.iter_mut().find(|(n, _)| *n == t) {
            e.1 = sha;
        }
    }
    r
}

pub fn ls_remote(url: &str) -> Result<Remote, String> {
    let out = Command::new("git")
        .args(["ls-remote", "--symref", url, "HEAD", "refs/heads/*", "refs/tags/*"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("無法執行 git：{e}（請先安裝 git：https://git-scm.com/downloads）"))?;
    if !out.status.success() {
        return Err(format!("git ls-remote {url} 失敗：{}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(parse_ls_remote(&String::from_utf8_lossy(&out.stdout)))
}

/// 版本號：v1.2.3、1.2、release-1.2.3、lean-4.1.0 → [1,2,3]；有 rc / alpha / beta / pre / nightly 的是預覽版
pub fn version_key(tag: &str) -> Option<(Vec<u64>, bool)> {
    let start = tag.find(|c: char| c.is_ascii_digit())?;
    let prefix = &tag[..start];
    if !prefix.is_empty() && !prefix.trim_end_matches(['-', '_', '.', '/']).chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let rest = &tag[start..];
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    let nums: Vec<u64> = rest[..end].split('.').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap_or(0)).collect();
    if nums.is_empty() || nums[0] >= 1000 {
        return None; // 2024-01-01、20240101 這類日期不當版本
    }
    let lower = tag.to_ascii_lowercase();
    let pre = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .flat_map(|w| [w, w.trim_start_matches(|c: char| c.is_ascii_digit())])
        .any(|w| ["rc", "alpha", "beta", "pre", "nightly", "dev", "snapshot"].iter().any(|p| w.starts_with(p)));
    Some((nums, pre))
}

/// 最新的穩定版 tag（沒有穩定版就取最新的預覽版）
pub fn latest_tag(tags: &[(String, String)]) -> Option<(String, String)> {
    let mut best: Option<(&(String, String), (Vec<u64>, bool))> = None;
    for t in tags {
        let Some(k) = version_key(&t.0) else { continue };
        let better = match &best {
            None => true,
            Some((_, bk)) => (!k.1, &k.0) > (!bk.1, &bk.0),
        };
        if better {
            best = Some((t, k));
        }
    }
    best.map(|(t, _)| t.clone())
}

/// 是不是版本範圍（rupm.toml 的寫法）：*、^1.2、~1.2、>=1.2、<2、=1.2.3、1.x、1.*
pub fn is_req(w: &str) -> bool {
    w == "*" || w.starts_with(['^', '~', '>', '<', '=']) || w.ends_with(".x") || w.ends_with(".*")
}

fn req_nums(s: &str) -> Vec<u64> {
    s.trim_start_matches(['v', 'V']).split('.').take_while(|p| !matches!(*p, "x" | "*" | "")).map(|p| p.parse().unwrap_or(0)).collect()
}

fn cmp_nums(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    for i in 0..a.len().max(b.len()) {
        let o = a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0));
        if o.is_ne() {
            return o;
        }
    }
    std::cmp::Ordering::Equal
}

/// 版本號 v 符不符合範圍 req（只看數字；以空白或逗號分隔的多個條件要同時符合）
pub fn satisfies(v: &[u64], req: &str) -> bool {
    use std::cmp::Ordering::*;
    req.split([',', ' ']).filter(|r| !r.is_empty()).all(|r| {
        if r == "*" {
            return true;
        }
        let (op, rest) = match r {
            _ if r.starts_with(">=") || r.starts_with("<=") => r.split_at(2),
            _ if r.starts_with(['^', '~', '>', '<', '=']) => r.split_at(1),
            _ => ("=", r),
        };
        let n = req_nums(rest);
        if n.is_empty() {
            return true;
        }
        let prefix_eq = |k: usize| v.len() >= k && v[..k] == n[..k];
        match op {
            ">=" => cmp_nums(v, &n) != Less,
            "<=" => cmp_nums(v, &n) != Greater,
            ">" => cmp_nums(v, &n) == Greater,
            "<" => cmp_nums(v, &n) == Less,
            // ^1.2 → >=1.2 且主版本相同（主版本是 0 時次版本也要相同）
            "^" => cmp_nums(v, &n) != Less && if n[0] == 0 && n.len() > 1 { prefix_eq(2) } else { prefix_eq(1) },
            // ~1.2 → >=1.2 且主、次版本相同（~1 → 主版本相同）
            "~" => cmp_nums(v, &n) != Less && prefix_eq(n.len().min(2)),
            // =1.2、1.x、1.2.*：前面的數字相同
            _ => prefix_eq(n.len()),
        }
    })
}

/// 解析出的版本：label 是寫進 manifest 的名稱（tag 或分支），commit 是它的 SHA
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub label: String,
    pub commit: String,
}

impl Remote {
    /// want：使用者指定的 tag / 分支 / SHA；None 表示「最新的穩定版 tag，沒有 tag 就用預設分支」。
    /// prefer_tag：want 是索引給的（不是使用者指定的）：是預設分支或找不到時改用最新的 tag
    pub fn resolve(&self, want: Option<&str>, prefer_tag: bool) -> Option<Resolved> {
        let r = |l: &str, c: &str| Some(Resolved { label: l.to_string(), commit: c.to_string() });
        if let Some(w) = want.filter(|w| is_req(w)) {
            // 版本範圍：符合的穩定版 tag 裡最新的
            let mut best: Option<(&(String, String), Vec<u64>)> = None;
            for t in &self.tags {
                let Some((nums, pre)) = version_key(&t.0) else { continue };
                if pre || !satisfies(&nums, w) {
                    continue;
                }
                if best.as_ref().is_none_or(|(_, b)| cmp_nums(&nums, b).is_gt()) {
                    best = Some((t, nums));
                }
            }
            return best.and_then(|(t, _)| r(&t.0, &t.1));
        }
        if let Some(w) = want {
            if is_sha(w) {
                return r(w, w);
            }
            if let Some((t, c)) = self.tags.iter().find(|(t, _)| t == w) {
                return r(t, c);
            }
            let is_default = self.head.as_deref() == Some(w);
            if !(prefer_tag && is_default) {
                if let Some((b, c)) = self.branches.iter().find(|(b, _)| b == w) {
                    return r(b, c);
                }
            }
            // 使用者指定的版本找不到就是找不到；索引給的（prefer_tag）找不到時改用最新 tag 或預設分支
            if !prefer_tag {
                return None;
            }
        }
        if let Some((t, c)) = latest_tag(&self.tags) {
            return r(&t, &c);
        }
        match (&self.head, &self.head_sha) {
            (Some(h), Some(c)) => r(h, c),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirements() {
        let ok = |v: &[u64], r: &str| satisfies(v, r);
        assert!(ok(&[1, 7, 19], "^1.7") && !ok(&[2, 0, 0], "^1.7") && !ok(&[1, 6, 0], "^1.7"));
        assert!(ok(&[0, 4, 1], "^0.4") && !ok(&[0, 5, 0], "^0.4"));
        assert!(ok(&[1, 2, 9], "~1.2") && !ok(&[1, 3, 0], "~1.2"));
        assert!(ok(&[3, 0], ">=2, <4") && !ok(&[4, 0], ">=2 <4"));
        assert!(ok(&[11, 0, 2], "11.x") && ok(&[11, 0, 2], "=11.0") && !ok(&[11, 1], "=11.0") && ok(&[5], "*"));
        assert!(is_req("^1") && is_req("*") && is_req("2.x") && !is_req("v1.2.0") && !is_req("main"));
        let remote = parse_ls_remote("a\tHEAD\nb\trefs/tags/v1.6.0\nc\trefs/tags/v1.7.19\nd\trefs/tags/v2.0.0\ne\trefs/tags/v1.8.0-rc1\n");
        assert_eq!(remote.resolve(Some("^1.7"), false).unwrap().label, "v1.7.19");
        assert_eq!(remote.resolve(Some("*"), false).unwrap().label, "v2.0.0");
        assert!(remote.resolve(Some("^3"), false).is_none());
    }

    const LS: &str = "ref: refs/heads/main\tHEAD\n\
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\tHEAD\n\
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\trefs/heads/main\n\
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\trefs/heads/dev\n\
1111111111111111111111111111111111111111\trefs/tags/v1.2.0\n\
2222222222222222222222222222222222222222\trefs/tags/v1.10.0\n\
3333333333333333333333333333333333333333\trefs/tags/v1.10.0^{}\n\
4444444444444444444444444444444444444444\trefs/tags/v2.0.0-rc1\n\
5555555555555555555555555555555555555555\trefs/tags/nightly-2024-01-01\n";

    #[test]
    fn parse_and_resolve() {
        let r = parse_ls_remote(LS);
        assert_eq!(r.head.as_deref(), Some("main"));
        // annotated tag 取指向的 commit
        assert_eq!(r.tags.iter().find(|t| t.0 == "v1.10.0").unwrap().1, "3".repeat(40));
        // 最新穩定版：v1.10.0（不是字典序的 v1.2.0，也不是 rc）
        assert_eq!(latest_tag(&r.tags).unwrap().0, "v1.10.0");
        assert_eq!(r.resolve(None, true).unwrap().label, "v1.10.0");
        // 索引給預設分支：prefer_tag 時改用 tag，否則用分支
        assert_eq!(r.resolve(Some("main"), true).unwrap().label, "v1.10.0");
        assert_eq!(r.resolve(Some("main"), false).unwrap(), Resolved { label: "main".into(), commit: "a".repeat(40) });
        assert_eq!(r.resolve(Some("dev"), true).unwrap().commit, "b".repeat(40));
        assert_eq!(r.resolve(Some("v1.2.0"), true).unwrap().commit, "1".repeat(40));
        assert!(r.resolve(Some("nope"), false).is_none());
        assert_eq!(r.resolve(Some("nope"), true).unwrap().label, "v1.10.0");
        let only_branch = parse_ls_remote("ref: refs/heads/master\tHEAD\ncccccccccccccccccccccccccccccccccccccccc\tHEAD\n");
        assert_eq!(only_branch.resolve(Some("main"), true).unwrap().label, "master");
    }

    #[test]
    fn versions() {
        assert_eq!(version_key("v1.2.3"), Some((vec![1, 2, 3], false)));
        assert_eq!(version_key("release-2.0"), Some((vec![2, 0], false)));
        assert_eq!(version_key("v4.15.0-rc1"), Some((vec![4, 15, 0], true)));
        assert_eq!(version_key("20240101"), None);
        assert_eq!(version_key("nightly-2024-01-01"), None);
        assert_eq!(version_key("express-1.0"), Some((vec![1, 0], false)));
        assert_eq!(version_key("1.0.0beta2").map(|k| k.1), Some(true));
    }
}
