//! 網路：rupm 索引（Lean、C/C++）與各語言的官方 registry（crates.io、npm、PyPI）。
use serde_json::Value;

pub const DEFAULT_REGISTRY: &str = "https://rupm.rucloud.cc";
const UA: &str = concat!("rupm/", env!("CARGO_PKG_VERSION"), " (https://rupm.rucloud.cc)");

/// 共用 agent：用系統憑證庫驗證（企業 proxy / 自簽 CA 環境才連得上）
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .into()
}

pub fn registry() -> String {
    std::env::var("RUPM_REGISTRY").unwrap_or_else(|_| DEFAULT_REGISTRY.to_string()).trim_end_matches('/').to_string()
}

/// GET 一個 JSON；404 回傳 Ok(None)。
pub fn get_json(url: &str) -> Result<Option<Value>, String> {
    let agent = agent();
    let mut res = agent
        .get(url)
        .header("User-Agent", UA)
        .header("Accept", "application/json")
        .call()
        .map_err(|e| format!("連不上 {url}：{e}（請檢查網路；用自己的 rupm 網站時設定 RUPM_REGISTRY）"))?;
    let status = res.status().as_u16();
    if status == 404 {
        return Ok(None);
    }
    let body = res.body_mut().read_to_string().map_err(|e| format!("讀取 {url} 失敗：{e}"))?;
    if status >= 400 {
        return Err(format!("{url} 回應 {status}：{}", body.chars().take(200).collect::<String>()));
    }
    serde_json::from_str(&body).map(Some).map_err(|e| format!("{url} 不是 JSON：{e}"))
}

pub fn get_text(url: &str) -> Option<String> {
    let mut res = agent().get(url).header("User-Agent", UA).call().ok()?;
    res.body_mut().read_to_string().ok()
}

pub fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// 一筆搜尋結果（各語言共用的欄位）
#[derive(Debug, Clone)]
pub struct Hit {
    pub eco: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub stars: Option<u64>,
    pub downloads: Option<u64>,
    /// 2.6：GitHub 上還沒發佈到官方 registry 的（name 是 owner/repo）
    pub unpublished: bool,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

fn hit(eco: &str, v: &Value) -> Hit {
    Hit {
        eco: eco.to_string(),
        name: s(v, "name"),
        version: s(v, "version"),
        description: s(v, "description"),
        stars: v.get("stars").and_then(Value::as_u64),
        downloads: v.get("downloads").and_then(Value::as_u64),
        unpublished: v.get("unpublished").and_then(Value::as_bool).unwrap_or(false),
    }
}

/// 搜尋。scope：all 名稱與說明、name 只搜名稱、desc 只搜說明（rupm 網站代查的由網站過濾；crates.io、npm、PyPI 在這裡過濾）。
/// src（Rust、npm、Python）：published 官方 registry、unpublished GitHub 上還沒發佈的（rupm 網站代查）、all 兩者
pub fn search(eco: &str, q: &str, limit: usize, scope: &str, task: &str, src: &str) -> Result<Vec<Hit>, String> {
    if !matches!(eco, "rust" | "npm" | "pip") || src == "published" {
        return search_registry(eco, q, limit, scope, task);
    }
    let mut hits = if src == "unpublished" { Vec::new() } else { search_registry(eco, q, limit, scope, task)? };
    match search_unpublished(eco, q, limit, scope) {
        Ok(mut v) => hits.append(&mut v),
        Err(e) if hits.is_empty() => return Err(e),
        Err(e) => esay!("[{eco}] GitHub 上未發佈的套件查不到：{e}"),
    }
    Ok(hits)
}

/// GitHub 上還沒發佈的套件（rupm 網站讀 repo 的 manifest、比對官方 registry）
fn search_unpublished(eco: &str, q: &str, limit: usize, scope: &str) -> Result<Vec<Hit>, String> {
    let scope_q = if scope == "all" { String::new() } else { format!("&in={scope}") };
    let url = format!("{}/api/search?eco={eco}&q={}&limit={limit}&src=unpublished{scope_q}", registry(), enc(q));
    let d = get_json(&url)?.unwrap_or(Value::Null);
    let g = &d["results"][0];
    if let Some(e) = g["github_error"].as_str() {
        return Err(e.to_string());
    }
    Ok(g["results"].as_array().map(|a| a.iter().map(|v| Hit { unpublished: true, ..hit(eco, v) }).collect()).unwrap_or_default())
}

fn search_registry(eco: &str, q: &str, limit: usize, scope: &str, task: &str) -> Result<Vec<Hit>, String> {
    if scope == "all" || !matches!(eco, "rust" | "npm" | "pip") {
        return search_all(eco, q, limit, scope, task);
    }
    let terms: Vec<String> = q.to_lowercase().split([' ', ',']).filter(|t| !t.is_empty()).map(String::from).collect();
    let hits = search_all(eco, q, (limit * 3).min(100), scope, task)?;
    Ok(hits.into_iter().filter(|h| in_scope(h, &terms, scope)).take(limit).collect())
}

/// 每個詞都出現在範圍內的欄位
pub fn in_scope(h: &Hit, terms: &[String], scope: &str) -> bool {
    let field = match scope {
        "name" => h.name.to_lowercase(),
        "desc" => h.description.to_lowercase(),
        _ => return true,
    };
    terms.iter().all(|t| field.contains(t.as_str()))
}

fn search_all(eco: &str, q: &str, limit: usize, scope: &str, task: &str) -> Result<Vec<Hit>, String> {
    match eco {
        // rupm 索引裡的語言，以及描述檔的語言（轉接的也由 rupm 網站代查）
        e if !matches!(e, "rust" | "npm" | "pip") => {
            let mut scope_q = if scope == "all" { String::new() } else { format!("&in={scope}") };
            if !task.is_empty() && e == "hf" {
                scope_q += &format!("&task={}", enc(task));
            }
            let url = format!("{}/api/search?eco={eco}&q={}&limit={limit}{scope_q}", registry(), enc(q));
            let d = get_json(&url)?.unwrap_or(Value::Null);
            Ok(d["results"][0]["results"].as_array().map(|a| a.iter().map(|v| hit(eco, v)).collect()).unwrap_or_default())
        }
        "rust" => {
            let d = get_json(&format!("https://crates.io/api/v1/crates?q={}&per_page={limit}", enc(q)))?.unwrap_or(Value::Null);
            Ok(d["crates"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|c| Hit {
                            eco: "rust".into(),
                            name: s(c, "name"),
                            version: c.get("max_stable_version").and_then(Value::as_str).map(String::from).unwrap_or_else(|| s(c, "max_version")),
                            description: s(c, "description"),
                            stars: None,
                            downloads: c.get("downloads").and_then(Value::as_u64),
                            unpublished: false,
                        })
                        .collect()
                })
                .unwrap_or_default())
        }
        "npm" => {
            let d = get_json(&format!("https://registry.npmjs.org/-/v1/search?text={}&size={limit}", enc(q)))?.unwrap_or(Value::Null);
            Ok(d["objects"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|o| Hit { downloads: o["downloads"]["monthly"].as_u64(), ..hit("npm", &o["package"]) })
                        .collect()
                })
                .unwrap_or_default())
        }
        "pip" => {
            // PyPI 沒有搜尋 API，只能查完全同名的套件
            let d = get_json(&format!("https://pypi.org/pypi/{}/json", enc(q)))?;
            Ok(d.map(|d| {
                vec![Hit {
                    eco: "pip".into(),
                    name: s(&d["info"], "name"),
                    version: s(&d["info"], "version"),
                    description: s(&d["info"], "summary"),
                    stars: None,
                    downloads: None,
                    unpublished: false,
                }]
            })
            .unwrap_or_default())
        }
        _ => unreachable!(),
    }
}

/// 單一套件的詳細資料（rupm 網站的 /api/pkg 格式，含 install、snippet）
pub fn info(eco: &str, name: &str) -> Result<Option<Value>, String> {
    get_json(&format!("{}/api/pkg/{eco}/{}", registry(), enc(name)))
}

/// 不在索引裡的 GitHub repo：讀 lakefile 取得 Lean 套件名稱與預設分支
pub fn github_repo(full: &str) -> Option<Value> {
    get_json(&format!("https://api.github.com/repos/{full}")).ok().flatten()
}

pub fn lake_name_from_github(full: &str, branch: &str) -> Option<String> {
    let raw = |f: &str| get_text(&format!("https://raw.githubusercontent.com/{full}/{branch}/{f}"));
    if let Some(t) = raw("lakefile.toml") {
        for l in t.lines() {
            if let Some(v) = l.trim().strip_prefix("name").map(str::trim_start).and_then(|v| v.strip_prefix('=')) {
                return Some(v.trim().trim_matches('"').to_string());
            }
        }
    }
    if let Some(t) = raw("lakefile.lean") {
        for l in t.lines() {
            if let Some(rest) = l.strip_prefix("package ") {
                let n = rest.split_whitespace().next()?.trim_matches(|c| c == '«' || c == '»');
                return Some(n.to_string());
            }
        }
    }
    None
}

/// 帶 GitHub token 的請求（publish / unpublish / whoami）；回傳 (狀態碼, JSON)
pub fn request(method: &str, url: &str, token: &str, body: Option<&Value>) -> Result<(u16, Value), String> {
    let agent = agent();
    let auth = format!("Bearer {token}");
    let res = match (method, body) {
        ("POST", Some(b)) => agent.post(url).header("User-Agent", UA).header("Authorization", &auth).send_json(b),
        ("DELETE", _) => agent.delete(url).header("User-Agent", UA).header("Authorization", &auth).call(),
        _ => agent.get(url).header("User-Agent", UA).header("Authorization", &auth).header("Accept", "application/json").call(),
    };
    let mut res = res.map_err(|e| format!("連不上 {url}：{e}"))?;
    let status = res.status().as_u16();
    let text = res.body_mut().read_to_string().map_err(|e| format!("讀取 {url} 失敗：{e}"))?;
    let v = serde_json::from_str(&text).unwrap_or_else(|_| serde_json::json!({ "error": text.chars().take(200).collect::<String>() }));
    Ok((status, v))
}

/// GitHub API 的網址（測試時可以用 RUPM_GITHUB_API 換成假的）
pub fn github_api() -> String {
    std::env::var("RUPM_GITHUB_API").unwrap_or_else(|_| "https://api.github.com".into()).trim_end_matches('/').to_string()
}

/// POST JSON（不帶 token）；timeout 秒數內沒回應就放棄。回傳 (狀態碼, JSON)
pub fn post_json(url: &str, body: &Value, timeout: u64) -> Result<(u16, Value), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .timeout_global(Some(std::time::Duration::from_secs(timeout)))
        .build()
        .into();
    let mut res = agent.post(url).header("User-Agent", UA).send_json(body).map_err(|e| format!("連不上 {url}：{e}"))?;
    let status = res.status().as_u16();
    let text = res.body_mut().read_to_string().map_err(|e| format!("讀取 {url} 失敗：{e}"))?;
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

/// 安裝成功後告訴 rupm 網站（只送語言與套件名稱，用來算安裝次數）。
/// 設了 RUPM_NO_TELEMETRY 或 DO_NOT_TRACK 就不送；失敗也不影響安裝。
pub fn report_install(eco: &str, name: &str) {
    let off = |k: &str| std::env::var(k).is_ok_and(|v| !v.is_empty() && v != "0");
    if off("RUPM_NO_TELEMETRY") || off("DO_NOT_TRACK") {
        return;
    }
    let _ = post_json(&format!("{}/api/stats/install", registry()), &serde_json::json!({ "eco": eco, "name": name }), 3);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_scope() {
        let h = Hit { eco: "rust".into(), name: "serde_json".into(), version: String::new(), description: "A JSON serialization file format".into(), stars: None, downloads: None, unpublished: false };
        let t = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert!(in_scope(&h, &t("json"), "name"));
        assert!(!in_scope(&h, &t("serialization"), "name"));
        assert!(in_scope(&h, &t("serialization"), "desc"));
        assert!(!in_scope(&h, &t("serde"), "desc"));
        assert!(in_scope(&h, &t("anything"), "all"));
    }
}
