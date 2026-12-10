//! rupm new 的跨語言範本（templates/ 下的檔案編譯時嵌入）。{{name}} 換成專案名稱。
use std::path::Path;

pub struct Template {
    pub id: &'static str,
    pub about: &'static str,
    /// 需要 lean-toolchain
    pub lean: bool,
    pub files: &'static [(&'static str, &'static str)],
    pub next: &'static str,
}

pub const TEMPLATES: &[Template] = &[Template {
    id: "lean-c",
    about: "Lean 呼叫 C（FFI），C 的部分用 rupm 裝的 C 函式庫（cJSON），CMake 由 lake 建置時執行",
    lean: true,
    files: &[
        ("rupm.toml", include_str!("../templates/lean-c/rupm.toml")),
        ("lakefile.lean", include_str!("../templates/lean-c/lakefile.lean")),
        ("Main.lean", include_str!("../templates/lean-c/Main.lean")),
        ("CMakeLists.txt", include_str!("../templates/lean-c/CMakeLists.txt")),
        ("c/native.c", include_str!("../templates/lean-c/c/native.c")),
        ("README.md", include_str!("../templates/lean-c/README.md")),
        (".gitignore", include_str!("../templates/lean-c/gitignore")),
    ],
    next: "rupm sync && lake build && .lake/build/bin/{{name}}",
}];

pub fn get(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}

pub fn create(t: &Template, name: &str, toolchain: Option<String>) -> Result<(), String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err("專案名稱只能用英數字、_、-".into());
    }
    let dir = Path::new(name);
    if dir.exists() {
        return Err(format!("{name} 已經存在"));
    }
    let mut files: Vec<(String, String)> = t.files.iter().map(|(f, c)| (f.to_string(), c.replace("{{name}}", name))).collect();
    if t.lean {
        let tc = match toolchain {
            Some(t) if t.contains(':') => t,
            Some(t) => format!("leanprover/lean4:{t}"),
            None => crate::lean::latest_toolchain().ok_or("查不到最新的 Lean 版本（可以用 --toolchain v4.x.0 指定）")?,
        };
        files.push(("lean-toolchain".into(), format!("{tc}\n")));
    }
    for (f, text) in &files {
        let p = dir.join(f);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("建立 {} 失敗：{e}", parent.display()))?;
        }
        std::fs::write(&p, text).map_err(|e| format!("寫入 {} 失敗：{e}", p.display()))?;
    }
    println!("已用範本 {} 建立 {name}：{}\n  cd {name}\n  {}", t.id, t.about, t.next.replace("{{name}}", name));
    Ok(())
}
