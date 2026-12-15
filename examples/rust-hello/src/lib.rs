//! rust-hello：rupm 的 Rust 範例套件。
//! 安裝：`rupm install rust:ccc-claude-opus/rupm/examples/rust-hello`
//! （cargo 的 git 依賴不支援子資料夾，rupm 會把子資料夾抓進快取再用本機路徑安裝）

/// 打招呼
pub fn greet() -> &'static str {
    "Hello from rust-hello (installed via rupm)!"
}

/// 相加
pub fn add(a: i64, b: i64) -> i64 {
    a + b
}
