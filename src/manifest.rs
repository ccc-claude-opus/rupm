//! 編輯各種 manifest 的純文字函式（不碰檔案系統、不連網路，方便測試）。
//! 每個 add_* 回傳 None 表示已經有了、不必改；remove_* 回傳 None 表示沒找到。

/// Lean 的依賴：Reservoir 上的套件用 scope，其他用 git 位址。
#[derive(Debug, Clone, PartialEq)]
pub enum LeanDep {
    /// Reservoir 套件；rev 是指定的版本（tag），None 表示由 lake 決定
    Scope { name: String, scope: String, rev: Option<String> },
    Git { name: String, git: String, rev: String, sub_dir: Option<String> },
}

impl LeanDep {
    pub fn name(&self) -> &str {
        match self {
            LeanDep::Scope { name, .. } | LeanDep::Git { name, .. } => name,
        }
    }
}

fn toml_require_names(text: &str) -> Vec<(usize, usize, String)> {
    // 回傳每個 [[require]] 區塊的 (起始行, 結束行(不含), name)
    let lines: Vec<&str> = text.lines().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim() == "[[require]]" {
            let start = i;
            let mut j = i + 1;
            let mut name = String::new();
            while j < lines.len() && !lines[j].trim_start().starts_with('[') {
                let l = lines[j].trim();
                if let Some(v) = l.strip_prefix("name") {
                    let v = v.trim_start();
                    if let Some(v) = v.strip_prefix('=') {
                        name = v.trim().trim_matches('"').to_string();
                    }
                }
                j += 1;
            }
            // 區塊後面的空行留給下一段
            let mut end = j;
            while end > start + 1 && lines[end - 1].trim().is_empty() {
                end -= 1;
            }
            out.push((start, end, name));
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

pub fn lakefile_toml_list(text: &str) -> Vec<String> {
    toml_require_names(text).into_iter().map(|(_, _, n)| n).collect()
}

pub fn lakefile_toml_add(text: &str, dep: &LeanDep) -> Option<String> {
    if lakefile_toml_list(text).iter().any(|n| n.eq_ignore_ascii_case(dep.name())) {
        return None;
    }
    let block = match dep {
        LeanDep::Scope { name, scope, rev } => {
            let rev = rev.as_ref().map(|r| format!("rev = \"{r}\"\n")).unwrap_or_default();
            format!("[[require]]\nname = \"{name}\"\nscope = \"{scope}\"\n{rev}")
        }
        LeanDep::Git { name, git, rev, sub_dir } => {
            let sub = sub_dir.as_ref().map(|d| format!("subDir = \"{d}\"\n")).unwrap_or_default();
            format!("[[require]]\nname = \"{name}\"\ngit = \"{git}\"\nrev = \"{rev}\"\n{sub}")
        }
    };
    let mut s = text.trim_end().to_string();
    if !s.is_empty() {
        s.push_str("\n\n");
    }
    s.push_str(&block);
    Some(s)
}

pub fn lakefile_toml_remove(text: &str, name: &str) -> Option<String> {
    let (start, end, _) = toml_require_names(text).into_iter().find(|(_, _, n)| n.eq_ignore_ascii_case(name))?;
    let lines: Vec<&str> = text.lines().collect();
    let mut kept: Vec<&str> = lines[..start].to_vec();
    let mut rest = &lines[end..];
    // 拿掉區塊後多出來的空行，避免留下兩個空行
    while kept.last().is_some_and(|l| l.trim().is_empty()) && rest.first().is_some_and(|l| l.trim().is_empty()) {
        rest = &rest[1..];
    }
    kept.extend_from_slice(rest);
    let mut s = kept.join("\n").trim_end().to_string();
    s.push('\n');
    Some(s)
}

fn lean_ident(name: &str) -> String {
    if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.starts_with(|c: char| c.is_ascii_digit()) {
        name.to_string()
    } else {
        format!("«{name}»")
    }
}

/// lakefile.lean 裡 `require` 敘述的套件名稱，與其所在行範圍（含縮排的續行）。
fn lean_requires(text: &str) -> Vec<(usize, usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if let Some(rest) = l.strip_prefix("require ") {
            let rest = rest.trim();
            let name = if let Some((_, b)) = rest.split_once('/').filter(|(a, _)| a.trim().starts_with('"')) {
                // require "scope" / "name"
                b.split_whitespace().next().unwrap_or("").trim_matches('"').to_string()
            } else {
                rest.split_whitespace().next().unwrap_or("").trim_matches(|c| c == '«' || c == '»').to_string()
            };
            let mut j = i + 1;
            while j < lines.len() && lines[j].starts_with(char::is_whitespace) && !lines[j].trim().is_empty() {
                j += 1;
            }
            out.push((i, j, name));
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

pub fn lakefile_lean_list(text: &str) -> Vec<String> {
    lean_requires(text).into_iter().map(|(_, _, n)| n).collect()
}

pub fn lakefile_lean_add(text: &str, dep: &LeanDep) -> Option<String> {
    if lakefile_lean_list(text).iter().any(|n| n.eq_ignore_ascii_case(dep.name())) {
        return None;
    }
    let line = match dep {
        LeanDep::Scope { name, scope, rev } => {
            let rev = rev.as_ref().map(|r| format!(" @ git \"{r}\"")).unwrap_or_default();
            format!("require \"{scope}\" / \"{name}\"{rev}")
        }
        LeanDep::Git { name, git, rev, sub_dir } => {
            let sub = sub_dir.as_ref().map(|d| format!(" / \"{d}\"")).unwrap_or_default();
            format!("require {} from git\n  \"{git}\" @ \"{rev}\"{sub}", lean_ident(name))
        }
    };
    // 放在最後一個 require 後面；沒有的話放在 package 宣告前面（或檔尾）
    let lines: Vec<&str> = text.lines().collect();
    let at = if let Some((_, end, _)) = lean_requires(text).last() {
        *end
    } else if let Some(p) = lines.iter().position(|l| l.starts_with("package ")) {
        // 連同 package 上方的 doc comment
        let mut p = p;
        while p > 0 && (lines[p - 1].starts_with("/--") || lines[p - 1].starts_with("  ") || lines[p - 1].ends_with("-/")) {
            p -= 1;
        }
        p
    } else {
        lines.len()
    };
    let mut out: Vec<String> = lines[..at].iter().map(|s| s.to_string()).collect();
    if lean_requires(text).is_empty() && at < lines.len() {
        out.push(line);
        out.push(String::new());
    } else {
        if at == lines.len() && out.last().is_some_and(|l| !l.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(line);
    }
    out.extend(lines[at..].iter().map(|s| s.to_string()));
    let mut s = out.join("\n").trim_end().to_string();
    s.push('\n');
    Some(s)
}

pub fn lakefile_lean_remove(text: &str, name: &str) -> Option<String> {
    let (start, end, _) = lean_requires(text).into_iter().find(|(_, _, n)| n.eq_ignore_ascii_case(name))?;
    let lines: Vec<&str> = text.lines().collect();
    let mut kept: Vec<&str> = lines[..start].to_vec();
    kept.extend_from_slice(&lines[end..]);
    let mut s = kept.join("\n").trim_end().to_string();
    s.push('\n');
    Some(s)
}

// ---------------------------------------------------------------- conanfile.txt

pub const CONANFILE_NEW: &str = "[requires]\n\n[generators]\nCMakeDeps\nCMakeToolchain\n\n[layout]\ncmake_layout\n";

/// [requires] 區段的 (行號, 內容)
fn conan_requires(text: &str) -> Vec<(usize, String)> {
    let mut on = false;
    let mut out = vec![];
    for (i, l) in text.lines().enumerate() {
        let t = l.trim();
        if t.starts_with('[') {
            on = t == "[requires]";
        } else if on && !t.is_empty() && !t.starts_with('#') {
            out.push((i, t.to_string()));
        }
    }
    out
}

pub fn conanfile_list(text: &str) -> Vec<String> {
    conan_requires(text).into_iter().map(|(_, r)| r).collect()
}

fn conan_name(r: &str) -> &str {
    r.split('/').next().unwrap_or(r)
}

/// reference 例如 fmt/12.2.1
pub fn conanfile_add(text: &str, reference: &str) -> Option<String> {
    let name = conan_name(reference);
    if conan_requires(text).iter().any(|(_, r)| conan_name(r).eq_ignore_ascii_case(name)) {
        return None;
    }
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    match lines.iter().position(|l| l.trim() == "[requires]") {
        Some(p) => {
            let mut at = p + 1;
            while at < lines.len() && !lines[at].trim().starts_with('[') && !lines[at].trim().is_empty() {
                at += 1;
            }
            lines.insert(at, reference.to_string());
        }
        None => {
            lines.insert(0, String::new());
            lines.insert(0, reference.to_string());
            lines.insert(0, "[requires]".to_string());
        }
    }
    let mut s = lines.join("\n").trim_end().to_string();
    s.push('\n');
    Some(s)
}

pub fn conanfile_remove(text: &str, name: &str) -> Option<String> {
    let (line, _) = conan_requires(text).into_iter().find(|(_, r)| conan_name(r).eq_ignore_ascii_case(name))?;
    let mut lines: Vec<&str> = text.lines().collect();
    lines.remove(line);
    let mut s = lines.join("\n").trim_end().to_string();
    s.push('\n');
    Some(s)
}

// ---------------------------------------------------------------- cmake/rupm-deps.cmake

pub const DEPS_CMAKE: &str = "cmake/rupm-deps.cmake";
const DEPS_HEADER: &str = "# 由 rupm 管理的 C/C++ 依賴（CMake FetchContent）。用 rupm install / rupm remove 修改。\ninclude(FetchContent)\n";

pub fn cmake_id(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect()
}

pub fn deps_cmake_list(text: &str) -> Vec<String> {
    text.lines().filter_map(|l| l.trim().strip_prefix("# rupm:begin ")).map(|s| s.trim().to_string()).collect()
}

/// tag 是 commit SHA 時寫成 `GIT_TAG <sha>  # <label>`（不能 GIT_SHALLOW）；否則照舊用 tag / 分支名稱
pub fn deps_cmake_add(text: &str, name: &str, git: &str, tag: &str, label: &str, subdir: &str) -> Option<String> {
    if deps_cmake_list(text).iter().any(|n| n.eq_ignore_ascii_case(name)) {
        return None;
    }
    let id = cmake_id(name);
    let sub = if subdir.is_empty() { String::new() } else { format!("\n  SOURCE_SUBDIR {subdir}") };
    let tag_line = if crate::git::is_sha(tag) {
        let note = if label.is_empty() || label == tag { String::new() } else { format!("  # {label}") };
        format!("GIT_TAG {tag}{note}")
    } else {
        format!("GIT_TAG {tag}\n  GIT_SHALLOW TRUE")
    };
    let mut s = if text.trim().is_empty() { DEPS_HEADER.to_string() } else { text.trim_end().to_string() + "\n" };
    s.push_str(&format!(
        "\n# rupm:begin {name}\nFetchContent_Declare({id}\n  GIT_REPOSITORY {git}\n  {tag_line}{sub}\n)\nFetchContent_MakeAvailable({id})\n# rupm:end {name}\n"
    ));
    Some(s)
}

/// rupm-deps.cmake 裡某個依賴的 GIT_TAG（SHA 或 tag）
pub fn deps_cmake_tag(text: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.trim().strip_prefix("# rupm:begin ").is_some_and(|n| n.trim().eq_ignore_ascii_case(name)))?;
    lines[start..]
        .iter()
        .take_while(|l| !l.trim().starts_with("# rupm:end"))
        .find_map(|l| l.trim().strip_prefix("GIT_TAG "))
        .map(|v| v.split_whitespace().next().unwrap_or("").to_string())
}

/// lakefile.toml 某個 [[require]] 的 rev
pub fn lakefile_toml_rev(text: &str, name: &str) -> Option<String> {
    let (start, end, _) = toml_require_names(text).into_iter().find(|(_, _, n)| n.eq_ignore_ascii_case(name))?;
    text.lines().skip(start).take(end - start).find_map(|l| {
        let v = l.trim().strip_prefix("rev")?.trim_start().strip_prefix('=')?;
        Some(v.trim().trim_matches('"').to_string())
    })
}

/// lakefile.lean 某個 require 的 @ "rev"
pub fn lakefile_lean_rev(text: &str, name: &str) -> Option<String> {
    let (start, end, _) = lean_requires(text).into_iter().find(|(_, _, n)| n.eq_ignore_ascii_case(name))?;
    let block = text.lines().skip(start).take(end - start).collect::<Vec<_>>().join("\n");
    let after = block.split_once('@')?.1.trim_start();
    let after = after.strip_prefix("git ").map(str::trim_start).unwrap_or(after);
    after.strip_prefix('"')?.split('"').next().map(String::from)
}

/// lakefile 裡的一個 require（rupm lean use-local 檢查依賴用）
#[derive(Debug, PartialEq)]
pub struct Require {
    pub name: String,
    /// 直接寫在 lakefile 的 git 位址；Reservoir 的（scope）沒有，要查索引
    pub git: Option<String>,
    pub rev: Option<String>,
    pub sub_dir: Option<String>,
}

fn toml_field(lines: &[&str], key: &str) -> Option<String> {
    lines.iter().find_map(|l| {
        let v = l.trim().strip_prefix(key)?.trim_start().strip_prefix('=')?;
        Some(v.trim().trim_matches('"').to_string())
    })
}

/// lakefile 的所有 require
pub fn lakefile_requires(text: &str, toml: bool) -> Vec<Require> {
    let lines: Vec<&str> = text.lines().collect();
    if toml {
        return toml_require_names(text)
            .into_iter()
            .map(|(s, e, name)| {
                let b = &lines[s..e];
                Require { git: toml_field(b, "git"), rev: toml_field(b, "rev"), sub_dir: toml_field(b, "subDir"), name }
            })
            .collect();
    }
    lean_requires(text)
        .into_iter()
        .map(|(s, e, name)| {
            let block = lines[s..e].join("\n");
            let git = block.split_once("from git").and_then(|(_, r)| r.trim_start().strip_prefix('"')?.split('"').next().map(String::from));
            let sub_dir = block.split_once('@').and_then(|(_, r)| {
                let r = r.trim_start();
                let r = r.strip_prefix("git ").map(str::trim_start).unwrap_or(r);
                let after = r.strip_prefix('"')?.split_once('"')?.1.trim_start();
                after.strip_prefix('/')?.trim_start().strip_prefix('"')?.split('"').next().map(String::from)
            });
            Require { rev: lakefile_lean_rev(text, &name), git, sub_dir, name }
        })
        .collect()
}

/// 把某個 require 的 rev 改成 new（只改有寫 rev 的；保留其他排版）
pub fn lakefile_set_rev(text: &str, toml: bool, name: &str, new: &str) -> Option<String> {
    let (s, e) = if toml {
        toml_require_names(text).into_iter().find(|(_, _, n)| n.eq_ignore_ascii_case(name)).map(|(s, e, _)| (s, e))?
    } else {
        lean_requires(text).into_iter().find(|(_, _, n)| n.eq_ignore_ascii_case(name)).map(|(s, e, _)| (s, e))?
    };
    let old = if toml { lakefile_toml_rev(text, name)? } else { lakefile_lean_rev(text, name)? };
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let mut done = false;
    for l in lines[s..e].iter_mut() {
        if toml {
            let t = l.trim_start();
            if t.strip_prefix("rev").is_some_and(|v| v.trim_start().starts_with('=')) {
                let indent = &l[..l.len() - t.len()];
                *l = format!("{indent}rev = \"{new}\"");
                done = true;
                break;
            }
        } else if let Some(i) = l.find('@') {
            let q = format!("\"{old}\"");
            if let Some(j) = l[i..].find(&q) {
                l.replace_range(i + j..i + j + q.len(), &format!("\"{new}\""));
                done = true;
                break;
            }
        }
    }
    if !done {
        return None;
    }
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

/// lakefile.toml 裡 [[lean_exe]] 區塊的名稱（rupm install lean:<套件> --bin 用）
pub fn lakefile_toml_exes(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim() == "[[lean_exe]]" {
            let mut j = i + 1;
            while j < lines.len() && !lines[j].trim_start().starts_with('[') {
                let l = lines[j].trim();
                if let Some(v) = l.strip_prefix("name").and_then(|v| v.trim_start().strip_prefix('=')) {
                    let name = v.trim().trim_matches('"').to_string();
                    if !name.is_empty() && !out.contains(&name) {
                        out.push(name);
                    }
                    break;
                }
                j += 1;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// lakefile.lean 裡 lean_exe 的名稱（`lean_exe foo`、`lean_exe «foo-bar»`）
pub fn lakefile_lean_exes(text: &str) -> Vec<String> {
    let mut out = vec![];
    for l in text.lines() {
        let Some(rest) = l.trim().strip_prefix("lean_exe") else { continue };
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let rest = rest.trim_start();
        let rest = rest.strip_prefix('«').unwrap_or(rest);
        let name: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != '»').collect();
        if name.is_empty() || matches!(name.as_str(), "where" | "root") || out.contains(&name) {
            continue;
        }
        out.push(name);
    }
    out
}

/// conanfile.txt 裡某個套件的完整 reference
pub fn conanfile_ref(text: &str, name: &str) -> Option<String> {
    conan_requires(text).into_iter().map(|(_, r)| r).find(|r| conan_name(r).eq_ignore_ascii_case(name))
}

pub fn deps_cmake_remove(text: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.trim().strip_prefix("# rupm:begin ").is_some_and(|n| n.trim().eq_ignore_ascii_case(name)))?;
    let end = lines[start..].iter().position(|l| l.trim().starts_with("# rupm:end")).map(|e| start + e + 1).unwrap_or(lines.len());
    let mut kept: Vec<&str> = lines[..start].to_vec();
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    kept.extend_from_slice(&lines[end..]);
    let mut s = kept.join("\n").trim_end().to_string();
    s.push('\n');
    Some(s)
}

/// 在 CMakeLists.txt 的 project(...) 之後加上 include(cmake/rupm-deps.cmake)；已經有了回傳 None。
pub fn cmakelists_include(text: &str) -> Option<String> {
    // 註解裡提到不算，要有真的 include(...rupm-deps.cmake...)
    if text.lines().any(|l| {
        let code = l.split('#').next().unwrap_or("");
        code.contains("include(") && code.contains("rupm-deps.cmake")
    }) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let line = "include(cmake/rupm-deps.cmake)";
    // 第一個不在註解裡的 project(
    let mut offset = 0;
    let mut found = None;
    for l in lower.split_inclusive('\n') {
        if let Some(i) = l.find("project(").filter(|&i| !l[..i].contains('#')) {
            found = Some(offset + i);
            break;
        }
        offset += l.len();
    }
    let insert_at = found.and_then(|p| {
        let mut depth = 0;
        for (k, c) in text[p..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        let after = p + k + 1;
                        return Some(text[after..].find('\n').map(|n| after + n + 1).unwrap_or(text.len()));
                    }
                }
                _ => {}
            }
        }
        None
    });
    Some(match insert_at {
        Some(at) => {
            let mut s = text[..at].to_string();
            if !s.ends_with('\n') {
                s.push('\n');
            }
            s.push_str(line);
            s.push('\n');
            s.push_str(&text[at..]);
            s
        }
        None => format!("{line}\n{text}"),
    })
}

// ---------------------------------------------------------------- 其他語言（只讀，給 rupm list 用）

/// Cargo.toml 的 [dependencies] 與 [dev-dependencies] 名稱
pub fn cargo_list(text: &str) -> Vec<String> {
    let mut on = false;
    let mut out = vec![];
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            on = matches!(t, "[dependencies]" | "[dev-dependencies]" | "[build-dependencies]");
        } else if on && !t.is_empty() && !t.starts_with('#') {
            if let Some((k, _)) = t.split_once('=') {
                out.push(k.trim().trim_matches('"').to_string());
            }
        }
    }
    out
}

pub fn package_json_list(text: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return vec![] };
    let mut out = vec![];
    for key in ["dependencies", "devDependencies"] {
        if let Some(o) = v.get(key).and_then(|d| d.as_object()) {
            out.extend(o.iter().map(|(k, ver)| format!("{k}@{}", ver.as_str().unwrap_or(""))));
        }
    }
    out
}

pub fn requirements_list(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('-')).map(String::from).collect()
}

fn req_name(line: &str) -> String {
    let end = line.find(|c: char| !(c.is_ascii_alphanumeric() || "-_.".contains(c))).unwrap_or(line.len());
    line[..end].to_ascii_lowercase().replace(['_', '.'], "-")
}

pub fn requirements_add(text: &str, name: &str) -> Option<String> {
    if requirements_list(text).iter().any(|l| req_name(l) == req_name(name)) {
        return None;
    }
    let mut s = text.trim_end().to_string();
    if !s.is_empty() {
        s.push('\n');
    }
    s.push_str(name);
    s.push('\n');
    Some(s)
}

pub fn requirements_remove(text: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let i = lines.iter().position(|l| {
        let t = l.trim();
        !t.starts_with('#') && !t.is_empty() && req_name(t) == req_name(name)
    })?;
    let mut kept = lines.clone();
    kept.remove(i);
    let mut s = kept.join("\n").trim_end().to_string();
    s.push('\n');
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_and_set_rev() {
        let t = "name = \"demo\"\n\n[[require]]\nname = \"mathlib\"\nscope = \"leanprover-community\"\nrev = \"v4.36.0\"\n\n[[require]]\nname = \"foo\"\ngit = \"https://github.com/a/foo\"\nrev = \"main\"\nsubDir = \"lib\"\n";
        let r = lakefile_requires(t, true);
        assert_eq!(r[0], Require { name: "mathlib".into(), git: None, rev: Some("v4.36.0".into()), sub_dir: None });
        assert_eq!(r[1], Require { name: "foo".into(), git: Some("https://github.com/a/foo".into()), rev: Some("main".into()), sub_dir: Some("lib".into()) });
        let n = lakefile_set_rev(t, true, "mathlib", "v4.37.0").unwrap();
        assert_eq!(n, t.replace("rev = \"v4.36.0\"", "rev = \"v4.37.0\""));
        assert_eq!(lakefile_set_rev(t, true, "nope", "x"), None);

        let l = "import Lake\nopen Lake DSL\n\nrequire \"leanprover-community\" / \"mathlib\" @ git \"v4.36.0\"\nrequire foo from git\n  \"https://github.com/a/foo\" @ \"v1.0\" / \"lib\"\n\npackage demo\n";
        let r = lakefile_requires(l, false);
        assert_eq!(r[0], Require { name: "mathlib".into(), git: None, rev: Some("v4.36.0".into()), sub_dir: None });
        assert_eq!(r[1], Require { name: "foo".into(), git: Some("https://github.com/a/foo".into()), rev: Some("v1.0".into()), sub_dir: Some("lib".into()) });
        let n = lakefile_set_rev(l, false, "mathlib", "v4.37.0").unwrap();
        assert_eq!(n, l.replace("git \"v4.36.0\"", "git \"v4.37.0\""));
        let n = lakefile_set_rev(l, false, "foo", "v2.0").unwrap();
        assert!(n.contains("@ \"v2.0\" / \"lib\""), "{n}");
    }

    fn git(name: &str) -> LeanDep {
        LeanDep::Git { name: name.into(), git: format!("https://github.com/x/{name}"), rev: "main".into(), sub_dir: None }
    }

    #[test]
    fn toml_add_list_remove() {
        let base = "name = \"demo\"\nversion = \"0.1.0\"\n\n[[lean_lib]]\nname = \"Demo\"\n";
        let a = lakefile_toml_add(base, &git("leanai")).unwrap();
        let b = lakefile_toml_add(&a, &LeanDep::Scope { name: "mathlib".into(), scope: "leanprover-community".into(), rev: None }).unwrap();
        assert_eq!(lakefile_toml_list(&b), ["leanai", "mathlib"]);
        assert!(b.contains("scope = \"leanprover-community\""));
        assert!(lakefile_toml_add(&b, &git("LeanAI")).is_none(), "名稱不分大小寫，不重複加");
        let c = lakefile_toml_remove(&b, "leanai").unwrap();
        assert_eq!(lakefile_toml_list(&c), ["mathlib"]);
        assert!(c.contains("[[lean_lib]]\nname = \"Demo\""), "其他區塊不受影響：{c}");
        let d = lakefile_toml_remove(&c, "mathlib").unwrap();
        assert_eq!(d, base);
        assert!(lakefile_toml_remove(&d, "nope").is_none());
    }

    #[test]
    fn lean_add_list_remove() {
        let base = "import Lake\nopen Lake DSL\n\n/-- 說明 -/\npackage demo where\n  version := v!\"0.1.0\"\n\n@[default_target]\nlean_lib Demo\n";
        let a = lakefile_lean_add(base, &git("leanai")).unwrap();
        assert!(a.contains("require leanai from git\n  \"https://github.com/x/leanai\" @ \"main\"\n\n/-- 說明 -/\npackage demo"), "{a}");
        let b = lakefile_lean_add(&a, &LeanDep::Scope { name: "mathlib".into(), scope: "leanprover-community".into(), rev: None }).unwrap();
        assert_eq!(lakefile_lean_list(&b), ["leanai", "mathlib"]);
        let c = lakefile_lean_add(&b, &LeanDep::Git { name: "my-pkg".into(), git: "https://github.com/x/my-pkg".into(), rev: "main".into(), sub_dir: Some("lib".into()) }).unwrap();
        assert!(c.contains("\"https://github.com/x/my-pkg\" @ \"main\" / \"lib\""), "{c}");
        assert!(c.contains("require «my-pkg» from git"));
        assert_eq!(lakefile_lean_list(&c), ["leanai", "mathlib", "my-pkg"]);
        let d = lakefile_lean_remove(&c, "leanai").unwrap();
        assert_eq!(lakefile_lean_list(&d), ["mathlib", "my-pkg"]);
        assert!(!d.contains("github.com/x/leanai"), "續行也要刪掉");
        assert!(d.contains("lean_lib Demo"));
    }

    #[test]
    fn conan_add_remove() {
        let a = conanfile_add(CONANFILE_NEW, "fmt/12.2.1").unwrap();
        let b = conanfile_add(&a, "zlib/1.3.1").unwrap();
        assert_eq!(conanfile_list(&b), ["fmt/12.2.1", "zlib/1.3.1"]);
        assert!(b.contains("[generators]\nCMakeDeps"));
        assert!(conanfile_add(&b, "fmt/11.0.0").is_none());
        let c = conanfile_remove(&b, "fmt").unwrap();
        assert_eq!(conanfile_list(&c), ["zlib/1.3.1"]);
        let d = conanfile_add("[generators]\nCMakeDeps\n", "fmt/1.0").unwrap();
        assert_eq!(conanfile_list(&d), ["fmt/1.0"]);
    }

    #[test]
    fn lean_revs() {
        let dep = LeanDep::Git { name: "foo".into(), git: "https://x/foo".into(), rev: "v1.2".into(), sub_dir: None };
        let t = lakefile_toml_add("name = \"demo\"\n", &dep).unwrap();
        assert_eq!(lakefile_toml_rev(&t, "foo").as_deref(), Some("v1.2"));
        let l = lakefile_lean_add("import Lake\nopen Lake DSL\n\npackage demo\n", &dep).unwrap();
        assert_eq!(lakefile_lean_rev(&l, "foo").as_deref(), Some("v1.2"));
        let m = LeanDep::Scope { name: "mathlib".into(), scope: "leanprover-community".into(), rev: Some("v4.20.0".into()) };
        let t2 = lakefile_toml_add("name = \"demo\"\n", &m).unwrap();
        assert!(t2.contains("scope = \"leanprover-community\"\nrev = \"v4.20.0\""), "{t2}");
        assert_eq!(lakefile_toml_rev(&t2, "mathlib").as_deref(), Some("v4.20.0"));
        let l2 = lakefile_lean_add("import Lake\nopen Lake DSL\n\npackage demo\n", &m).unwrap();
        assert!(l2.contains("require \"leanprover-community\" / \"mathlib\" @ git \"v4.20.0\""), "{l2}");
        assert_eq!(lakefile_lean_rev(&l2, "mathlib").as_deref(), Some("v4.20.0"));
        assert_eq!(conanfile_ref("[requires]\nfmt/1.0\n", "FMT").as_deref(), Some("fmt/1.0"));
    }

    #[test]
    fn deps_cmake_and_cmakelists() {
        let a = deps_cmake_add("", "stb", "https://github.com/nothings/stb", "master", "", "").unwrap();
        assert!(a.starts_with("# 由 rupm 管理"));
        let b = deps_cmake_add(&a, "json.h", "https://github.com/x/json.h", "v1", "", "lib").unwrap();
        assert!(b.contains("FetchContent_Declare(json_h"));
        assert!(b.contains("GIT_SHALLOW TRUE\n  SOURCE_SUBDIR lib\n)"), "{b}");
        assert_eq!(deps_cmake_list(&b), ["stb", "json.h"]);
        assert!(deps_cmake_add(&b, "stb", "x", "y", "", "").is_none());
        let sha = "a".repeat(40);
        let p = deps_cmake_add(&b, "fmt", "https://github.com/fmtlib/fmt", &sha, "12.0.0", "").unwrap();
        // 註解後面的 ) 會被當成註解：右括號要在下一行
        assert!(p.contains(&format!("GIT_TAG {sha}  # 12.0.0\n)")), "{p}");
        assert_eq!(deps_cmake_tag(&p, "fmt").as_deref(), Some(sha.as_str()));
        assert_eq!(deps_cmake_tag(&p, "json.h").as_deref(), Some("v1"));
        let c = deps_cmake_remove(&b, "stb").unwrap();
        assert_eq!(deps_cmake_list(&c), ["json.h"]);
        assert!(c.contains("include(FetchContent)") && !c.contains("nothings"));

        let cm = "cmake_minimum_required(VERSION 3.20)\nproject(demo\n  LANGUAGES CXX)\nadd_executable(demo main.cpp)\n";
        // 註解裡的 project() 不算
        let c2 = cmakelists_include("# 在 project() 之後\ncmake_minimum_required(VERSION 3.16)\nproject(x C)\nadd_library(a a.c)\n").unwrap();
        assert!(c2.contains("project(x C)\ninclude(cmake/rupm-deps.cmake)\n"), "{c2}");
        assert!(cmakelists_include("# 會載入 rupm-deps.cmake\nproject(x)\n").is_some());
        let x = cmakelists_include(cm).unwrap();
        assert_eq!(x, "cmake_minimum_required(VERSION 3.20)\nproject(demo\n  LANGUAGES CXX)\ninclude(cmake/rupm-deps.cmake)\nadd_executable(demo main.cpp)\n");
        assert!(cmakelists_include(&x).is_none());
    }

    #[test]
    fn exe_targets() {
        let t = "name = \"demo\"\n\n[[lean_lib]]\nname = \"Demo\"\n\n[[lean_exe]]\nname = \"demo-cli\"\nroot = \"Main\"\n\n[[lean_exe]]\nname = \"other\"\n";
        assert_eq!(lakefile_toml_exes(t), ["demo-cli", "other"]);
        let l = "import Lake\nopen Lake DSL\n\npackage demo\n\n@[default_target]\nlean_exe «hello-ffi» where\n  root := `Main\n\nlean_exe plain\n-- lean_exe commented\n";
        assert_eq!(lakefile_lean_exes(l), ["hello-ffi", "plain"]);
        assert!(lakefile_lean_exes("package demo\nlean_exe where\n").is_empty());
    }

    #[test]
    fn other_lists() {
        let cargo = "[package]\nname = \"x\"\n\n[dependencies]\nserde = \"1\"\ntokio = { version = \"1\" }\n\n[dev-dependencies]\ntempfile = \"3\"\n";
        assert_eq!(cargo_list(cargo), ["serde", "tokio", "tempfile"]);
        assert_eq!(package_json_list(r#"{"dependencies":{"react":"^19"},"devDependencies":{"vite":"^7"}}"#), ["react@^19", "vite@^7"]);
        let req = requirements_add("# deps\nrequests>=2\n", "numpy").unwrap();
        assert_eq!(requirements_list(&req), ["requests>=2", "numpy"]);
        assert!(requirements_add(&req, "Requests").is_none());
        assert_eq!(requirements_list(&requirements_remove(&req, "requests").unwrap()), ["numpy"]);
    }
}
