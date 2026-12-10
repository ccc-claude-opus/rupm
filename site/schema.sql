-- rupm 的 D1 結構：Lean 與 C/C++ 的套件索引（Rust / npm / pip 直接查官方 registry，不存）
-- 資料來自 public/data/{lean,cpp}.json，由 Worker 在第一次請求時灌入（版本不同就重灌）
CREATE TABLE IF NOT EXISTS packages (
  eco         TEXT NOT NULL,              -- lean | cpp
  name        TEXT NOT NULL,              -- rupm 用的名稱（lean：lake 套件名；cpp：conan recipe 或 repo 名）
  repo        TEXT NOT NULL,              -- GitHub owner/repo
  description TEXT NOT NULL DEFAULT '',
  stars       INTEGER NOT NULL DEFAULT 0,
  topics      TEXT NOT NULL DEFAULT '',   -- 空白分隔，搜尋用
  data        TEXT NOT NULL,              -- 完整記錄（JSON）
  origin      TEXT NOT NULL DEFAULT 'index', -- index：scripts/build_index.py 產生；user：使用者用 rupm publish 收錄；watch：監控 GitHub 自動加入
  owner       TEXT,                       -- user 收錄者的 GitHub 帳號
  PRIMARY KEY (eco, name)
);
CREATE INDEX IF NOT EXISTS packages_stars ON packages (eco, stars DESC);
CREATE TABLE IF NOT EXISTS meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
-- 監控 GitHub（src/watch.js）檢查過的 repo，不合格的過一陣子才再檢查
CREATE TABLE IF NOT EXISTS watch_seen (
  eco     TEXT NOT NULL,
  repo    TEXT NOT NULL,
  checked TEXT NOT NULL,   -- ISO 時間
  result  TEXT NOT NULL,   -- added 或不合格的原因
  PRIMARY KEY (eco, repo)
);
-- 安裝次數（CLI 安裝成功後匿名回報）：每個套件每天一筆
CREATE TABLE IF NOT EXISTS installs (
  eco  TEXT NOT NULL,
  name TEXT NOT NULL,
  day  TEXT NOT NULL,       -- YYYY-MM-DD
  n    INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (eco, name, day)
);
-- 同一個 IP 同一天同一個套件只算一次：key 是 (IP, 套件, 日期) 的雜湊，兩天後刪掉
CREATE TABLE IF NOT EXISTS install_seen (
  key TEXT PRIMARY KEY,
  day TEXT NOT NULL
);
-- 回報問題套件；不同的人回報到 3 次就暫時隱藏（src/trust.js 的 REPORT_HIDE）
CREATE TABLE IF NOT EXISTS reports (
  eco      TEXT NOT NULL,
  name     TEXT NOT NULL,
  reporter TEXT NOT NULL,   -- IP 的雜湊
  reason   TEXT NOT NULL,
  at       TEXT NOT NULL,
  PRIMARY KEY (eco, name, reporter)
);
-- 建置驗證的結果（scripts/verify.py 送來；最新一次也寫進 packages.data 的 build 欄位）
CREATE TABLE IF NOT EXISTS builds (
  eco       TEXT NOT NULL,
  name      TEXT NOT NULL,
  at        TEXT NOT NULL,
  rev       TEXT NOT NULL DEFAULT '',
  ok        INTEGER NOT NULL,
  toolchain TEXT NOT NULL DEFAULT '',
  seconds   INTEGER NOT NULL DEFAULT 0,
  log       TEXT NOT NULL DEFAULT '',   -- 最後 4000 字
  PRIMARY KEY (eco, name, at)
);
