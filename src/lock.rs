//! rupm.lock：記錄 rupm 管理的依賴實際用的版本（commit SHA），讓安裝可以重現。
//! cargo、npm、pip 有自己的 lock 檔，這裡只記 rupm 自己管的：Lean、C/C++、Cloudflare 應用。
use serde::{Deserialize, Serialize};
use std::fs;

pub const LOCK_FILE: &str = "rupm.lock";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Locked {
    /// lean | cpp | app
    pub eco: String,
    /// 在 manifest 裡的名稱（lake 套件名、cmake / conan 名稱、應用名稱）
    pub name: String,
    /// git：git 位址加 commit；reservoir：Lean 的 Reservoir 套件（scope）；conan：ConanCenter 的 reference
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<String>,
    /// 寫進 manifest 的版本（tag 或分支）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
    /// rev 當時對應的 commit
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// repo 裡的子資料夾
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subdir: Option<String>,
    /// Lean Reservoir 的 scope
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// conan reference（name/version）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// AI 模型（2.5）：GGUF 模型只下載的那個檔案（分割檔是第一個）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// 應用：下載到哪個資料夾、部署名稱
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// Lean 的執行檔安裝（rupm install lean:<套件> --bin）：裝了哪些 lean_exe
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bins: Option<Vec<String>>,
    /// Docker 單一 image（2.20）：--port 對應（"8080:80"），up/pull/update 重建容器時沿用
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ports: Option<Vec<String>>,
    /// docker image 的 volume（--volume），重建時沿用
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volumes: Option<Vec<String>>,
    /// docker image 的環境變數（--env KEY=值），重建時沿用
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envs: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lock {
    pub version: u32,
    #[serde(default, rename = "package")]
    pub packages: Vec<Locked>,
}

impl Default for Lock {
    fn default() -> Self {
        Lock { version: 1, packages: vec![] }
    }
}

const HEADER: &str = "# rupm.lock：由 rupm 產生，請 commit 進 repo，不要手動修改。\n# rupm install（不帶參數）照這個檔案安裝；rupm update 升級後會改寫它。\n\n";

impl Lock {
    pub fn parse(text: &str) -> Result<Lock, String> {
        let l: Lock = toml::from_str(text).map_err(|e| format!("{LOCK_FILE} 格式錯誤：{e}（如果是合併衝突，先解決衝突，或刪掉 {LOCK_FILE} 再執行 rupm sync / rupm install 重建）"))?;
        // 1.x 期間格式只增不改：version 1 的欄位永遠有效，新欄位舊版會忽略；version 變大代表不相容
        if l.version > 1 {
            return Err(format!("{LOCK_FILE} 是較新的格式（version {}），請更新 rupm：cargo install rupm", l.version));
        }
        Ok(l)
    }

    pub fn load() -> Result<Option<Lock>, String> {
        match fs::read_to_string(LOCK_FILE) {
            Ok(t) => Lock::parse(&t).map(Some),
            Err(_) => Ok(None),
        }
    }

    pub fn render(&self) -> String {
        let mut l = self.clone();
        l.packages.sort_by(|a, b| (&a.eco, a.name.to_lowercase()).cmp(&(&b.eco, b.name.to_lowercase())));
        HEADER.to_string() + &toml::to_string(&l).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        fs::write(LOCK_FILE, self.render()).map_err(|e| format!("寫入 {LOCK_FILE} 失敗：{e}"))
    }

    pub fn get(&self, eco: &str, name: &str) -> Option<&Locked> {
        self.packages.iter().find(|p| p.eco == eco && p.name.eq_ignore_ascii_case(name))
    }

    pub fn upsert(&mut self, p: Locked) {
        self.remove(&p.eco.clone(), &p.name.clone());
        self.packages.push(p);
    }

    pub fn remove(&mut self, eco: &str, name: &str) -> bool {
        let n = self.packages.len();
        self.packages.retain(|p| !(p.eco == eco && p.name.eq_ignore_ascii_case(name)));
        n != self.packages.len()
    }
}

/// 更新 rupm.lock 的一筆（沒有 lock 檔就建立）
pub fn record(p: Locked) -> Result<(), String> {
    let mut l = Lock::load()?.unwrap_or_default();
    l.upsert(p);
    l.save()
}

/// 從 rupm.lock 移除一筆（沒有 lock 檔就不動）
pub fn forget(eco: &str, name: &str) -> Result<(), String> {
    if let Some(mut l) = Lock::load()? {
        if l.remove(eco, name) {
            l.save()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compatibility() {
        // 不認得的欄位（較新的 1.x 加的）忽略；version 2 拒絕
        let l = Lock::parse("version = 1\n[[package]]\neco = \"lean\"\nname = \"a\"\nsource = \"git\"\nfuture = 1\n").unwrap();
        assert_eq!(l.packages[0].name, "a");
        assert!(Lock::parse("version = 2\n").unwrap_err().contains("請更新 rupm"));
    }

    #[test]
    fn round_trip() {
        let mut l = Lock::default();
        l.upsert(Locked { eco: "lean".into(), name: "foo".into(), source: "git".into(), git: Some("https://x/foo".into()), rev: Some("v1.0".into()), commit: Some("a".repeat(40)), ..Default::default() });
        l.upsert(Locked { eco: "cpp".into(), name: "fmt".into(), source: "conan".into(), reference: Some("fmt/11.0.2".into()), ..Default::default() });
        l.upsert(Locked { eco: "lean".into(), name: "Foo".into(), source: "git".into(), rev: Some("v2.0".into()), ..Default::default() });
        assert_eq!(l.packages.len(), 2);
        let text = l.render();
        assert!(text.starts_with("# rupm.lock"));
        assert!(text.find("name = \"fmt\"").unwrap() < text.find("name = \"Foo\"").unwrap(), "依語言、名稱排序：{text}");
        let back = Lock::parse(&text).unwrap();
        assert_eq!(back.get("lean", "foo").unwrap().rev.as_deref(), Some("v2.0"));
        assert!(back.get("cpp", "fmt").unwrap().git.is_none());
    }
}
