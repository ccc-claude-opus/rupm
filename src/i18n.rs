//! CLI 的多國語言（2.7）。
//!
//! 原文（繁體中文）寫在程式裡；i18n/<語言>.json 是「原文樣板 → 譯文樣板」（scripts/cli_i18n.py 抽出樣板）。
//! 印出訊息前拿整句比對樣板：樣板裡的格式參數 {…} 可以對到任何文字，對到就把那些文字也照樣翻譯
//! （訊息常常一層包一層，例如「rupm：{e}」裡的 e 又是另一句），再填進譯文的樣板。
//! 比對不到的（套件說明、檔名、指令的輸出）原樣印出，所以不會改到資料。
//!
//! 語言：RUPM_LANG，再來是 LC_ALL、LC_MESSAGES、LANG；zh_TW、zh_HK 是繁體中文，zh_CN、zh_SG 是簡體中文，
//! 其他語言用英文；都沒設（或是 C、POSIX）時維持繁體中文。
use regex::Regex;
use std::sync::OnceLock;

/// 印出一行（翻譯過）
macro_rules! say {
    () => { println!() };
    ($($t:tt)*) => { println!("{}", $crate::i18n::tr(&format!($($t)*))) };
}

/// 印到 stderr（翻譯過）
macro_rules! esay {
    () => { eprintln!() };
    ($($t:tt)*) => { eprintln!("{}", $crate::i18n::tr(&format!($($t)*))) };
}

/// 印出，不換行（翻譯過）
macro_rules! sayp {
    ($($t:tt)*) => { print!("{}", $crate::i18n::tr(&format!($($t)*))) };
}

const EN: &str = include_str!("../i18n/en.json");
const ZH_CN: &str = include_str!("../i18n/zh-CN.json");
const HELP_EN: &str = include_str!("../i18n/help.en.txt");
const HELP_ZH_CN: &str = include_str!("../i18n/help.zh-CN.txt");

/// 環境變數的值 → zh-TW、zh-CN、en；沒有可用的值回傳 None
pub fn detect(vals: &[Option<String>]) -> &'static str {
    for v in vals.iter().flatten() {
        let l = v.trim().to_ascii_lowercase().replace('-', "_");
        if l.is_empty() || l == "c" || l == "posix" || l.starts_with("c.") {
            continue;
        }
        if l.starts_with("zh") {
            return if l.contains("cn") || l.contains("sg") || l.contains("hans") { "zh-CN" } else { "zh-TW" };
        }
        return "en";
    }
    "zh-TW"
}

pub fn lang() -> &'static str {
    static L: OnceLock<&'static str> = OnceLock::new();
    L.get_or_init(|| detect(&["RUPM_LANG", "LC_ALL", "LC_MESSAGES", "LANG"].map(|k| std::env::var(k).ok())))
}

/// 冒號：中文用全形，其他語言用「: 」
pub fn colon() -> &'static str {
    if lang().starts_with("zh") { "：" } else { ": " }
}

/// 說明文字
pub fn help(zh_tw: &'static str) -> &'static str {
    match lang() {
        "en" => HELP_EN,
        "zh-CN" => HELP_ZH_CN,
        _ => zh_tw,
    }
}

struct Template {
    re: Regex,
    /// 譯文：(字面文字, 接著的格式參數在 keys 裡的位置)
    parts: Vec<(String, Option<usize>)>,
}

fn ph_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\{\{|\}\}|\{[^{}]*\}").unwrap())
}

fn named(p: &str) -> bool {
    p[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}

/// 原文樣板 → 比對用的 regex 與格式參數
fn compile(key: &str, val: &str) -> Option<Template> {
    let mut re = String::from("(?s)^");
    let mut keys = vec![];
    let mut last = 0;
    let ms: Vec<_> = ph_re().find_iter(key).collect();
    for (j, m) in ms.iter().enumerate() {
        re += &regex::escape(&key[last..m.start()]);
        match m.as_str() {
            "{{" => re += r"\{",
            "}}" => re += r"\}",
            p => {
                // 後面緊接著另一個格式參數（commit {short}{note}）：前一個不含中文與全形標點，才分得開
                let next = ms.get(j + 1).filter(|n| n.start() == m.end() && !matches!(n.as_str(), "{{" | "}}"));
                re += if next.is_some() { "([^\\u{4e00}-\\u{9fff}；（，：、「]*)" } else { "(.*?)" };
                keys.push(p.to_string());
            }
        }
        last = m.end();
    }
    re += &regex::escape(&key[last..]);
    re += "$";
    // 譯文的格式參數對回原文：有名字的看名字，沒名字的照順序
    let mut used = vec![false; keys.len()];
    let mut parts = vec![];
    let mut text = String::new();
    let mut last = 0;
    for m in ph_re().find_iter(val) {
        text += &val[last..m.start()];
        last = m.end();
        match m.as_str() {
            "{{" => text.push('{'),
            "}}" => text.push('}'),
            p => {
                let i = if named(p) {
                    keys.iter().enumerate().position(|(i, k)| !used[i] && k == p)?
                } else {
                    keys.iter().enumerate().position(|(i, k)| !used[i] && !named(k))?
                };
                used[i] = true;
                parts.push((std::mem::take(&mut text), Some(i)));
            }
        }
    }
    text += &val[last..];
    parts.push((text, None));
    Some(Template { re: Regex::new(&re).ok()?, parts })
}

/// 字典：長的（越具體）先比對
fn load(json: &str) -> Vec<Template> {
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    let mut pairs: Vec<(&String, &str)> = map.iter().filter_map(|(k, v)| v.as_str().map(|v| (k, v))).collect();
    pairs.sort_by_key(|(k, _)| std::cmp::Reverse(ph_re().replace_all(k, "").chars().count()));
    pairs.into_iter().filter_map(|(k, v)| compile(k, v)).collect()
}

fn dict() -> Option<&'static Vec<Template>> {
    static EN_D: OnceLock<Vec<Template>> = OnceLock::new();
    static CN_D: OnceLock<Vec<Template>> = OnceLock::new();
    match lang() {
        "en" => Some(EN_D.get_or_init(|| load(EN))),
        "zh-CN" => Some(CN_D.get_or_init(|| load(ZH_CN))),
        _ => None,
    }
}

fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

/// 格式參數的值：整個翻；翻不出來時，兩個格式參數緊接著（commit {short}{note}）會把後一個的文字吞進前一個，
/// 所以從第一個中文字或全形標點切開，後半段再翻一次
fn value(d: &[Template], v: &str, depth: usize) -> String {
    if let Some(t) = translate(d, v, depth) {
        return t;
    }
    let cut = v.char_indices().find(|(_, c)| ('\u{4e00}'..='\u{9fff}').contains(c) || "；（，：、「".contains(*c)).map(|(i, _)| i);
    if let Some(i) = cut.filter(|i| *i > 0) {
        if let Some(t) = translate(d, &v[i..], depth) {
            return format!("{}{t}", &v[..i]);
        }
    }
    v.to_string()
}

fn translate(d: &[Template], s: &str, depth: usize) -> Option<String> {
    if depth > 8 || !has_cjk(s) {
        return None;
    }
    for t in d {
        if let Some(c) = t.re.captures(s) {
            let mut out = String::new();
            for (text, k) in &t.parts {
                out += text;
                if let Some(i) = k {
                    let v = c.get(i + 1).map(|m| m.as_str()).unwrap_or("");
                    out += &value(d, v, depth + 1);
                }
            }
            return Some(out);
        }
    }
    // 對不到整句：多行的逐行翻
    if s.contains('\n') {
        let lines: Vec<String> = s.split('\n').map(|l| translate(d, l, depth + 1).unwrap_or_else(|| l.to_string())).collect();
        return Some(lines.join("\n"));
    }
    None
}

/// 英文：整句已經沒有中文字時，程式裡接起來的全形標點（清單的「、」、括號）換成英文的
pub fn punct(s: &str) -> String {
    if has_cjk(s) || !s.contains(['、', '，', '（', '）', '：', '；']) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '、' | '，' => out.push_str(", "),
            '：' => out.push_str(": "),
            '；' => out.push_str("; "),
            '（' => {
                if !out.is_empty() && !out.ends_with([' ', '\n', '(']) {
                    out.push(' ');
                }
                out.push('(');
            }
            '）' => out.push(')'),
            c => out.push(c),
        }
    }
    out
}

/// 翻譯一句要印出的訊息（繁體中文時原樣回傳）
pub fn tr(s: &str) -> String {
    match dict() {
        Some(d) => {
            let t = translate(d, s, 0).unwrap_or_else(|| s.to_string());
            if lang() == "en" { punct(&t) } else { t }
        }
        None => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects() {
        let v = |x: &[&str]| x.iter().map(|s| if s.is_empty() { None } else { Some(s.to_string()) }).collect::<Vec<_>>();
        assert_eq!(detect(&v(&["", "", "", ""])), "zh-TW");
        assert_eq!(detect(&v(&["", "", "", "C.UTF-8"])), "zh-TW");
        assert_eq!(detect(&v(&["", "", "", "en_US.UTF-8"])), "en");
        assert_eq!(detect(&v(&["", "", "", "zh_TW.UTF-8"])), "zh-TW");
        assert_eq!(detect(&v(&["", "", "", "zh_CN.UTF-8"])), "zh-CN");
        assert_eq!(detect(&v(&["zh-TW", "", "", "en_US.UTF-8"])), "zh-TW", "RUPM_LANG 優先");
        assert_eq!(detect(&v(&["", "fr_FR.UTF-8", "", "zh_TW.UTF-8"])), "en", "LC_ALL 比 LANG 優先；法文先用英文");
    }

    #[test]
    fn templates() {
        let d = load(
            r#"{
                "已下載 {eco}:{name} 到 {dir}": "Downloaded {eco}:{name} to {dir}",
                "{} 結束碼 {}": "{} exited with code {}",
                "找不到 {}，請先安裝": "{} not found; install it first",
                "（{} 筆）": " ({} results)",
                "記到 {file}（還沒安裝）": "Recorded in {file} (not installed yet)",
                "：{} 個": ": {}",
                "大括號 {{x}} {}": "braces {{x}} {}"
            }"#,
        );
        let t = |s: &str| translate(&d, s, 0).unwrap_or_else(|| s.to_string());
        assert_eq!(t("已下載 hf:Qwen/Qwen3 到 /tmp/a"), "Downloaded hf:Qwen/Qwen3 to /tmp/a");
        // 一層包一層：格式參數的值也翻
        assert_eq!(t("找不到 hf 結束碼 1，請先安裝"), "hf exited with code 1 not found; install it first");
        assert_eq!(t("一個沒有依賴的 JSON 函式庫"), "一個沒有依賴的 JSON 函式庫", "對不到的原樣");
        assert_eq!(t("大括號 {x} 好"), "braces {x} 好");
        assert_eq!(t("第一行（3 筆）\n已下載 x:a 到 b"), "第一行（3 筆）\nDownloaded x:a to b", "多行的逐行翻");
        assert_eq!(t("（3 筆）"), " (3 results)");
        assert!(compile("{a} {b}", "{b} {a}").is_some(), "有名字的可以換順序");
        assert_eq!(punct("a、b（c）"), "a, b (c)");
        let d2 = load(r#"{"套件 {pkg}，commit {short}{note}": "package {pkg}, commit {short}{note}", "；還沒發佈到 {reg}": "; not yet published to {reg}"}"#);
        assert_eq!(translate(&d2, "套件 a，commit 39ef；還沒發佈到 PyPI", 0).unwrap(), "package a, commit 39ef; not yet published to PyPI", "緊接的格式參數");
        assert_eq!(punct("一個、兩個"), "一個、兩個", "還有中文的不動");
        assert!(compile("{a}", "{c}").is_none(), "多出原文沒有的格式參數");
    }
}
