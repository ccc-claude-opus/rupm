# rupm 路線圖：從 0.2 到 1.0

## 定位

rupm 不跟 cargo、npm、pip 競爭：這些語言已經有很好的套件管理器，rupm 只轉接過去。
rupm 要補的是**缺好套件管理器的語言與生態**：

- **Lean**：有 lake 與 Reservoir，但版本（toolchain、mathlib）相容性是最大的痛點。
- **C/C++**：有 conan、vcpkg、CMake FetchContent，但沒有統一的搜尋與一個指令就裝好的體驗。
- **Cloudflare 應用**：Cloudflare Workers / rucloud 的應用沒有「應用商店」。
- **硬體描述語言**（Veryl、Verilog、SystemVerilog）：幾乎沒有套件管理器。

1.0 的目標：**在這些生態裡，安裝可重現、版本相容有把握、索引可信，而且一個 rupm 就能管跨語言的專案。**

## 版本總覽

```mermaid
flowchart LR
  v02["0.2 ✓<br/>搜尋、安裝、收錄<br/>監控 GitHub"]
  v03["0.3 ✓<br/>可重現的安裝<br/>rupm.lock"]
  v04["0.4 ✓<br/>Lean 版本相容性"]
  v05["0.5 ✓<br/>可信的索引<br/>搜尋、統計、安全"]
  v06["0.6 ✓<br/>GitHub App<br/>建置驗證"]
  v07["0.7 ✓<br/>Cloudflare 應用商店"]
  v08["0.8 ✓<br/>語言描述檔<br/>Veryl / Verilog / Zig"]
  v09["0.9 ✓<br/>跨語言專案<br/>rupm.toml"]
  v10["1.0 ✓<br/>格式凍結<br/>穩定承諾"]
  v02 --> v03 --> v04 --> v05 --> v06 --> v07 --> v08 --> v09 --> v10
```

| 版本 | 主題 | 重點 |
|---|---|---|
| 0.2 ✓ | 搜尋、安裝、收錄 | 六種語言搜尋；Lean、C/C++、應用的索引；login / publish；監控 GitHub 自動加入索引 |
| 0.3 ✓ | 可重現的安裝 | `rupm.lock`、`outdated` / `update` / `tree` / `doctor`；預先編好的執行檔 |
| 0.4 ✓ | Lean 版本相容性 | 索引記錄每個版本的 `lean-toolchain`；依專案的 toolchain 挑相容版本 |
| 0.5 ✓ | 可信的索引 | 全文搜尋與排序、安裝次數、徽章、名稱仿冒檢查、回報、`rupm audit` |
| 0.6 ✓ | GitHub App 與建置驗證 | webhook 即時更新取代輪詢；CI 實際建置，網站顯示通過與否 |
| 0.7 ✓ | Cloudflare 應用商店 | 安裝時自動建立 D1 / KV / secrets；`upgrade` 保留資料；網站一鍵安裝到 rucloud |
| 0.8 ✓ | 語言描述檔與新語言 | 語言的處理改成資料描述；加入 Veryl、Verilog / SystemVerilog、Zig |
| 0.9 ✓ | 跨語言專案與推廣 | `rupm.toml` 一份宣告各語言依賴、`rupm sync`；英文版網站與文件 |
| 1.0 ✓ | 穩定 | 凍結 `rupm.toml`、`rupm.lock`、網站 API 的格式；相容性承諾；安全檢查 |

每個版本完成時都要：CLI 與網站的測試全過、README 更新、發佈到 crates.io、部署 rupm.rucloud.cc。

---

## 已完成

### 0.1：多語言搜尋與安裝

- 網站 <https://rupm.rucloud.cc>：Lean、C/C++、Rust、npm、Python 搜尋，標準 wrangler 專案（Cloudflare 與 rucloud 都能跑）。
- Lean：Reservoir 加上 Reservoir 沒收錄的 GitHub 套件，前 100 名；安裝時改 `lakefile.toml` / `lakefile.lean`。
- C/C++：ConanCenter 優先，否則 CMake FetchContent。
- Rust / npm / pip：轉接 cargo、npm、pip。

### 0.2：Cloudflare 應用、收錄與監控

- Cloudflare 應用：索引（可以在 repo 的子資料夾）、sparse checkout 下載、`rucloud deploy` 或 `wrangler deploy`。
- `rupm login` / `publish` / `unpublish`：用 GitHub 身分收錄自己的專案，名稱重複時提示換名稱或用 GitHub 位址。
- 0.2.1：「Workers 應用」改稱「Cloudflare 應用」。
- 網站監控 GitHub（cron）：每小時輪流搜尋三種語言最近更新的專案，確認結構後自動加入索引；維護者可以接手或移除。

---

## 0.3：可重現的安裝 ✓

**目標**：同一份專案，今天裝和半年後裝，拿到的是同一份程式碼。

目前 C/C++ 的 FetchContent 寫 `GIT_TAG main`、Lean 的 git 依賴寫分支名稱，上游一改就可能壞掉。

- [x] 安裝時用 `git ls-remote` 把版本解析成 tag 與 commit：預設取最新的穩定版 tag（沒有 tag 才用預設分支），`名稱@版本` 指定版本，找不到時列出可用的 tag。
- [x] C/C++ 的 FetchContent 寫 `GIT_TAG <SHA>  # <tag>`；Lean 的 lakefile 寫 tag（lake 的 `lake-manifest.json` 另外固定 commit）。
- [x] `rupm.lock`（TOML）：記錄 Lean、C/C++、應用的來源、版本、commit、子資料夾；conan 記 reference。
- [x] `rupm install`（不帶參數）：照 `rupm.lock` 補上 manifest 缺的依賴、下載缺的應用（照 commit），並提醒不一致的地方。
- [x] `rupm outdated`、`rupm update [套件]`：釘在 tag 的看有沒有更新的穩定版，跟著分支的看有沒有新 commit；conan 對照索引的最新 reference。
- [x] `rupm tree`：`rupm.lock` 加上 `lake-manifest.json` 的間接依賴（cargo / npm / pip 提示用它們自己的指令）。
- [x] `rupm doctor`：檢查 git、elan、lake、cmake、conan、cargo、node、npm、python、rucloud、npx，以及能不能連到註冊網站。
- [x] 發行：`.github/workflows/release.yml`（推 v* tag 時編譯 Linux musl、macOS、Windows 執行檔放到 GitHub Release）；`ci.yml` 每次 push 跑測試。
- [ ] 留到之後：Homebrew tap（要另外開 repo）；release workflow 要等第一次推 tag 才實際驗證。
- [x] 應用的升級移到 0.7（`rupm upgrade`，要保留資料）：0.7 已完成（`rupm update app:<名稱>`，`upgrade` 是別名）。

**完成條件**：在乾淨的機器上，用 `rupm.lock` 重裝一個 Lean 專案和一個 C/C++ 專案，結果的 commit 完全相同；測試涵蓋 lock 的寫入、讀取與 `update`。

## 0.4：Lean 版本相容性 ✓

**目標**：rupm 裝的 Lean 套件一定能跟你的 toolchain 一起編譯，不能的話事先說清楚原因。

- [x] 安裝時讀專案的 `lean-toolchain`，逐一讀各版本（tag，最多 24 個；先看跟 toolchain 同名的 tag）的 `lean-toolchain`，挑 toolchain 相同的最新版。
- [x] 沒有相同的就用比專案舊的最新版並提醒；全都比專案新時不安裝，說明最新版要哪個 toolchain、怎麼處理。`名稱@版本` 可以硬裝（會提醒）。
- [x] 讀新依賴的 `lake-manifest.json`，共同依賴（mathlib、batteries…）跟專案版本不同時提醒。
- [x] `rupm outdated` / `update` 對 Lean 依賴只建議相容的版本。
- [x] Reservoir 套件也加上 `rev`（lakefile.toml 的 `rev =`、lakefile.lean 的 `@ git "..."`）。
- [x] 網站的 Lean 套件頁顯示各版本的 toolchain 與支援範圍（`/api/lean/versions/<名稱>`，在 Worker 即時讀取、快取一天，不必改索引腳本）。
- [x] `rupm new lean <名稱>`：用最新的 Lean 正式版建立專案。
- 調整：原本計畫在索引腳本裡記錄每個版本的 toolchain，改成 CLI 安裝時與網站上即時讀取，索引不必重建、也不會過期。

**完成條件**：在 toolchain 不同的三個專案裡安裝同一個套件，各自拿到相容的版本；不相容時錯誤訊息講得出原因。

## 0.5：可信的索引 ✓

**目標**：搜尋結果排得好、有使用量資料，而且不容易被濫用。

- [x] 搜尋排序：多個詞都要相符；名稱完全相符 > 名稱開頭 > 名稱包含 > topics > repo > 說明，再加上星數、近 30 天安裝次數、最近更新。
- [x] 安裝次數：CLI 安裝成功後匿名回報（`RUPM_NO_TELEMETRY` / `DO_NOT_TRACK` 可關），同一個 IP 同一天同一個套件只算一次；網站顯示總數與近 30 天、首頁「熱門」「新上架」（`/api/trending`、`/api/new`）。
- [x] 徽章：`/badge/<語言>/<名稱>.svg`，套件頁附 README 用的 Markdown。
- [x] 名稱仿冒檢查：跟熱門套件只差一個字（含相鄰字對調）或只差大小寫與 `-_.` 的名稱不給用（publish 回 409、監控改用 owner/repo）。
- [x] 回報：3 個不同的人回報就暫時隱藏；管理者用 `ADMIN_TOKEN` 看回報、清除。
- [x] `rupm audit`：OSV.dev 檢查 Cargo.lock、package-lock.json、requirements.txt、rupm.lock（conan reference 與 git commit）。
- [x] 沒有標示授權的套件在套件頁提醒。
- 調整：原本計畫用 D1 的 FTS5。索引只有幾百個套件，改成 SQL 撈候選、在 Worker 裡評分，不必維護全文索引表（每個寫入路徑都要同步），排序規則也比較好調整。套件數量變大時再換 FTS5。

**完成條件**：常見查詢（json、http、matrix、todo app…）前 5 名都是合理的結果；仿冒名稱的測試案例會被擋下。

## 0.6：GitHub App 與建置驗證 ✓

**目標**：索引即時更新，而且知道每個套件到底能不能建置。

- [x] GitHub App 的 webhook（`/api/github/webhook`，HMAC 簽章驗證）：安裝到 repo 就自動收錄（判斷 Lean / C/C++ / 應用，名稱被佔或像熱門套件就用 owner/repo）；push 到預設分支、release、tag 就更新說明、星數並清掉 Lean 版本快取。
- [x] 建立 App 的步驟與需要的 secrets：[doc/github-app.md](github-app.md)。App 本身要由網站管理者在 GitHub 上建立（還沒建立）。
- [x] 每小時的監控保留，作為還沒安裝 App 的專案的補充；`GITHUB_TOKEN` 各處都會帶上。
- [x] 建置驗證：`scripts/verify.py` + `.github/workflows/verify.yml`（每週、各語言前 15 名）：Lean `lake build`、C/C++ `cmake` 建置、應用 `npm install` / `build` / `wrangler deploy --dry-run`；結果用 `VERIFY_TOKEN` 送到 `/api/builds`。
- [x] 網站套件頁顯示建置結果與紀錄；搜尋排序：建置通過 +5、失敗 −5。
- 調整：ETag 條件請求沒有做（有快取與 token 後用量已經很低）；建置在 GitHub Actions 跑，不用 rucloud 主機（主機只有 1 GB 記憶體）。

**完成條件**：在測試 repo 推一個新 tag，一分鐘內網站就看得到；索引前 100 名都有建置結果。

## 0.7：Cloudflare 應用商店 ✓

**目標**：裝一個 Cloudflare 應用就像在手機上裝 App，所有資源都會自動準備好。

- [x] 安裝時自動準備資源：D1 的 `schema.sql` 轉成 migrations（rucloud 部署時自動套用，升級只套用新的）；KV、R2 在 rucloud 上自動建立；secrets 讀 `.dev.vars.example`，終端機上逐一詢問、或用 `RUPM_SECRET_<名稱>`，已經設定過的不再問。
- [x] `rupm update app:<名稱>`（原本規劃叫 `rupm upgrade`，`upgrade` 是 `update` 的別名）：下載新版取代資料夾（保留 `.dev.vars`、`node_modules`、本機資料，舊版放 `.rupm-backup/`），重新部署；rucloud 上的資料跟著應用名稱保留。
- [x] `rupm list` 列出已安裝的應用（版本、commit、資料夾、部署名稱）；`rupm outdated` 看有沒有新版。
- [x] 套件頁顯示 README 裡的第一張截圖（略過徽章、按鈕、logo）與線上示範網址。
- [x] `--wrangler`：secrets 用 `wrangler secret put`；資源的建立交給 wrangler 的自動建立，migrations 印出指令。
- 延後：網站「安裝到我的 rucloud」一鍵部署。應用多半要先 `npm install` / `npm run build`，瀏覽器做不到；而且要把管理 token 交給網頁、管理埠也要開 CORS。改成在 rucloud 的管理介面做（rucloud 那邊的工作），rupm 網站提供安裝指令。
- 驗證：在空的 rucloud（`rucloud serve`）上 `RUPM_SECRET_AUTH_SECRET=... rupm install app:friendbook` 一個指令就部署好（D1 自動建表、secret 已設定，可以註冊帳號）；`rupm update` 重新部署後帳號還在。

**完成條件**：在空的 rucloud 上，一個指令裝好 friendbook（含 D1），不需要手動設定；`upgrade` 後資料還在。

## 0.8：語言描述檔與新語言 ✓

**目標**：加一種語言不必改 rupm 的核心程式。

- [x] 語言描述檔 `langs/*.toml`：manifest、怎麼加 / 移除 / 列出依賴（`toml`、`command`、`vendor` 三種做法）、版本來源（tag、Veryl.pub）、收錄時怎麼認、監控 GitHub 的條件、轉接的搜尋。CLI 編譯時嵌入（也讀 `~/.rupm/langs/`），網站用 `scripts/langs.py` 產生的 `site/src/langs.js`。
- 調整：Lean、C/C++、應用、Rust、npm、pip 沒有改成描述檔。它們有描述檔表達不了的邏輯（Lean toolchain 相容、ConanCenter、應用部署與資源），硬塞進描述檔只會讓格式變複雜；描述檔用在新語言，現有的測試完全不變。
- [x] 新語言：
  - **Veryl**：`Veryl.toml` 的 `[dependencies]`，名稱用套件自己的 project name，版本來自 `Veryl.pub`，再 `veryl update`。實測：`rupm install github:veryl-lang/sample` 在 `veryl new` 的專案裡加入 `veryl_sample` 0.18.0、`veryl update` 產生 Veryl.lock。
  - **Zig**：`zig fetch --save=<名稱> git+<網址>#<commit>`；移除時編輯 `build.zig.zon`。實測：zig-clap。
  - **Verilog / SystemVerilog**：IP 核心下載到 `ip/<名稱>`，HDL 檔案列進 `ip/rupm.f`（略過 tb、sim 等資料夾，標頭檔用 `+incdir+`）。收錄看 repo 的主要語言；FuseSoC 的 `.core` 沒有用上（要列目錄，留到之後）。
- [x] 轉接的語言（Go、Julia）只寫描述檔：網站轉接 GitHub 搜尋，安裝執行 `go get` / `Pkg.add`。「全部」搜尋不含它們（避免用掉 GitHub 搜尋的額度），用 `-e go` 指定。
- [x] 文件：[doc/add-language.md](add-language.md)；`rupm langs` 列出支援的語言。

**完成條件**：用描述檔加入 Veryl，不改 Rust 程式；rueda、veryl2chip 的專案能用 rupm 裝 Veryl 套件。

## 0.9：跨語言專案與推廣

**目標**：一個專案用到好幾種語言時，一份設定、一個指令就裝好。

- [x] `rupm.toml`：一份檔案宣告各語言的依賴，格式見 [doc/rupm-toml.md](rupm-toml.md)。原本計畫應用用 `git = …`，實際改成 `source = "github:…"`（跟 `rupm install` 的寫法一致）；另外加了 `github = "owner/repo"`，不查索引直接用 repo。
- [x] 版本範圍：`^`、`~`、`>=`、`<`、`=`、`1.x`。git 來源的套件由 rupm 在 tag 裡挑符合的最新穩定版；轉接的套件管理器把範圍交給它們。
- [x] `rupm sync`：先照 `rupm.lock` 補齊，再安裝 `rupm.toml` 裡還沒裝的。`rupm.toml` 拿掉的依賴只列出、不自動移除（避免誤刪手動裝的套件）。
- [x] 範本 `rupm new lean-c`：Lean 呼叫 C（FFI），C 函式庫（cJSON）由 rupm 用 CMake FetchContent 取得，lake 建置時執行 cmake。其他組合（Cloudflare 應用 + npm 前端、Rust + Python 綁定）延到 1.x：前者 `rupm install app:` 已經涵蓋，後者已有 maturin 的範本可用。
- [x] 英文版：`README.en.md`；網站依瀏覽器語言顯示英文介面（`?lang=en` / `?lang=zh` 切換，`site/public/i18n.js` 翻譯畫面文字，不動 app.js）。
- [ ] 社群介紹（Lean Zulip、Reddit）：由維護者在部署 0.9 之後手動張貼。
- 順便修正：`rupm-deps.cmake` 的 `GIT_TAG <sha>  # 版本` 後面的 `)` 被當成註解（CMake 錯誤），右括號改到下一行；CMakeLists.txt 註解裡提到 `project()` 或 `rupm-deps.cmake` 不再誤判。

**完成條件**：一個 Lean + C 的專案，clone 下來 `rupm sync` 就能 `lake build`。✓（`rupm new lean-c` 建立、git commit、clone 到別處、`rupm sync && lake build` 後執行成功）

## 1.0：穩定

**目標**：使用者可以放心在正式專案裡依賴 rupm。

- [x] 凍結格式並寫成規格文件：[doc/spec.md](spec.md)（`rupm.toml`、`rupm.lock`、語言描述檔、網站 API）。網站加上 `/api/v1/...`，跟 `/api/...` 是同一組 API；CLI 仍用 `/api/...`，這樣 1.0 的 CLI 不必等網站部署也能用。
- [x] 相容性承諾：`rupm.lock` 不認得的欄位忽略、`version` 大於 1 時請使用者更新 rupm；`rupm.toml` 不認得的欄位只警告。
- [x] 安全檢查：
  - token 存檔權限 `0600`（原本就是）；
  - 管理者與建置驗證的 token 改用固定時間比較；
  - 照 SHA 下載時，抓到的 commit 必須跟要求的一樣；
  - 仿冒名稱檢查在 0.5 已完成。
- [x] 效能：
  - 本機量測索引搜尋 1–70 ms；
  - rupm 自己下載的內容（應用、Verilog IP）用 `~/.rupm/cache/git/` 快取，同一個 commit 不重複下載；
  - Lean 與 CMake 的依賴由 lake、CMake 自己快取。
- [x] 完整文件：[doc/guide.md](guide.md)（入門、各語言、維護者、FAQ）。
- [x] 錯誤訊息：常見的錯誤補上下一步：
  - 沒裝 git；
  - 連不上網站（`RUPM_REGISTRY`）；
  - 版本不存在（列出可用的 tag）；
  - `rupm.lock` 格式錯誤或合併衝突。
- 發佈到 crates.io、部署 rupm.rucloud.cc：由維護者執行。

---

## 1.x 規劃

1.x 期間遵守 [spec.md](spec.md) 的相容性承諾：格式只增不改。

| 版本 | 主題 | 重點 |
|---|---|---|
| 1.1 ✓ | 多國語言介面 | 網站用下拉選單切換：繁中、簡中、English、Français、Deutsch、Español、日本語、한국어 |
| 1.2 ✓ | 更多程式語言與語言目錄 | 語言列改成「常用分頁 + 更多語言選單」，加語言目錄頁；用描述檔加入 Ruby、PHP、Dart、C#、Gleam、Deno、R |
| 1.3 ✓ | 搜尋範圍 | 可以只搜名稱或只搜說明（網站的範圍選單、API 的 `in=`、CLI 的 `--in`） |

## 1.1：多國語言介面

- [x] 頁首的語言下拉選單（`<select>`）：繁體中文、简体中文、English、Français、Deutsch、Español、日本語、한국어；預設照瀏覽器語言，選了會記住；網址 `?lang=` 可以直接指定（舊的 `?lang=zh` 等於繁中）。
- [x] 字典放在 `site/public/i18n/<語言>.json`，切換時才下載；`i18n.js` 在 `<head>` 同步執行，字典載入、翻完才顯示頁面（最多等 2.5 秒），不會先閃一下中文。
- [x] `scripts/i18n.py`：從 `app.js`、`index.html` 與網站 API 的錯誤訊息抽出要翻譯的文字（API 訊息只收 4 個字以上的片段，避免「是」「的」換掉別的字），`--check` 檢查每個語言有沒有缺（CI 執行）。
- [x] 簡中用 OpenCC（tw2sp）從繁中轉換，再把「套件」換成「软件包」；中日文保留全形標點，其他語言換成半形。
- [x] 套件說明（使用者的內容）不翻譯。

**完成條件**：八種語言都能從選單切換，畫面上沒有漏翻的介面文字。✓

## 1.2：更多程式語言與語言目錄

- [x] 語言列：常用的幾個（全部、Lean、C/C++、Rust、npm、Python、Cloudflare 應用）保留分頁，其他放進「更多語言…」下拉選單，用 `<optgroup>` 依類別分組；選了的語言選單會變成高亮。
- [x] 語言目錄頁（`#langs`）：依類別列出所有語言的代號、套件來源、專案檔、工具、方式（rupm 索引或轉接）。
- [x] 描述檔加上 `category`（proof、systems、web、general、functional、science、hardware）；`manifest` 可以寫 `*.csproj`。
- [x] 轉接搜尋搬到 `site/src/adapter.js`：`[search.fields]` 對應官方 registry 的欄位（多層路徑、樣板），`items = ""` 表示整個回應就是陣列。轉接語言的套件頁用搜尋補上說明與版本。
- [x] 新增 7 種語言（都只寫描述檔，不改 Rust 程式）：Ruby（RubyGems）、PHP（Packagist）、Dart / Flutter（pub.dev）、C# / .NET（NuGet）、Gleam（Hex）、Deno（JSR）、R（R-universe / CRAN）。實際試過 Deno（`new`、`install`、`list`、`remove`）與 Ruby（`bundle add` 寫進 Gemfile、`list`、`remove`）。
- 延後：Swift（`swift package add-dependency` 要版本或分支，GitHub 搜尋拿不到）、Haskell、Elixir、Java / Kotlin（沒有「加依賴」的指令，要編輯 `.cabal`、`mix.exs`、`build.gradle`）。

**完成條件**：網站與 CLI 都能搜尋、安裝新加的語言；語言多了之後畫面仍然只有一列。✓（18 種語言）

## 1.3：搜尋範圍

使用者反映：搜尋分不出是名稱還是說明相符，例如搜 `lean` 會出現說明裡有 `clean` 的套件。討論過改成「以單字比對」（`clean` 不算 `lean`），但這樣 `leanai` 搜 `ai` 也找不到；最後決定**比對方式維持字串包含，改成可以指定範圍**。

- [x] 範圍：`all` 名稱與說明（預設，跟以前一樣）、`name` 只搜名稱（套件名稱、repo 名稱，不含擁有者）、`desc` 只搜說明（說明、topics）。
- [x] 網站：搜尋框左邊的範圍選單，網址記成 `#q=…&eco=…&in=name`，結果標題顯示範圍。
- [x] API：`/api/v1/search?…&in=name`；rupm 索引的語言在 SQL 與評分都只看範圍內的欄位；轉接的語言（crates.io、npm、RubyGems…）由官方排序，網站多拿一些結果再過濾。
- [x] CLI：`rupm search ai --in name`。
- [x] 網站版面：上面那排只放「全部、Lean、C/C++、Cloudflare 應用」，Rust、npm、Python 與其他語言都在「更多語言」選單（「常用」一組放最前面）；手機與平板不再需要橫向捲動，語言目錄在手機上改成卡片。

## 2.x 規劃：四大類

rupm 從「多語言套件」擴充成四大類。在「語言（eco）」上面加一層**領域（area）**：

| 領域 | `area` | 放什麼 | 套件來源 |
|---|---|---|---|
| 軟體套件 | `lib` | 給程式引用的函式庫 | Lean、C/C++、Rust、npm、Python、Go、Ruby…（1.x 的那些） |
| 應用 | `app` | 可以直接跑、部署或改寫的完整專案 | Cloudflare（1.x 的 `app`）、iOS、Android、React…… |
| 硬體專案 | `hw` | 晶片設計、FPGA、嵌入式 | Verilog、Veryl；Arduino、PlatformIO…… |
| AI 模型 | `ai` | 模型與資料集 | Hugging Face…… |

安裝指令的格式不變，仍是 `代號:名稱`；領域決定網站上看到哪些語言、首頁放什麼，以及「全部」搜哪些。

```mermaid
flowchart LR
  A[領域 area] --> B[語言 eco] --> C[套件 / 專案 / 模型]
```

| 版本 | 主題 | 重點 |
|---|---|---|
| 2.0 ✓ | 四大類架構 | `area` 欄位（描述檔與 API）；網站最上面的領域選單，每類各自的常用語言、更多語言選單、首頁與目錄；Cloudflare 移到應用類、Verilog 與 Veryl 移到硬體類；`rupm search --area` |
| 2.1 ✓ | 應用類 | iOS（`*.xcodeproj`）、Android（`com.android.application`）、React、Vue（`package.json`）、純前端 HTML（`index.html`）：判斷規則、GitHub 收錄、`rupm install` 用 git clone 並提示怎麼跑 |
| 2.2 ✓ | AI 模型 | Hugging Face：搜尋、任務過濾、模型頁（任務、函式庫、授權、大小、是否 gated）；`rupm install hf:…` 呼叫 `hf download`，預設放 Hugging Face 共用快取，`rupm.lock` 記 revision |
| 2.3 ✓ | 硬體類 | Arduino（`arduino-cli lib install`）、PlatformIO（`pio pkg install`）；評估 VHDL、Chisel、FuseSoC |
| 2.4 ✓ | 更多應用 | Flutter、React Native（行動）、Electron、Tauri（桌面） |
| 2.5 ✓ | AI 資料集與本機模型服務 | Hugging Face 資料集；GGUF 模型只下載一個量化版本；`rupm serve` / `rupm run` 用 llama.cpp 在本機提供 OpenAI 相容的 API（類似 Ollama） |
| 之後 | | 發現還沒發佈的套件；CLI 多國語言 |

### 相容性

- 舊的描述檔不用改：沒寫 `area` 等於 `lib`（`category = "hardware"` 的語言除外，歸到 `hw`）。
- `/api/v1/search?eco=all` 沒寫 `area` 時跟 1.x 一樣搜全部領域（網站一律帶 `area`）；舊版 CLI 一個一個語言查，也不受影響。
- `app` 代號不變（`rupm.toml` 裡的 `app:…` 照樣能用），另加別名 `cloudflare`。
- `rupm.toml`、`rupm.lock` 的格式不變。

## 2.0：四大類架構

- [x] 描述檔與內建語言加 `area`（描述檔原本的 `kind` 是 indexed / adapter，所以新欄位叫 `area`）；`/api/v1/ecosystems` 回傳 `area`，可用 `?area=` 過濾；`/api/v1/search` 加 `area=`（沒寫等於 `all`，跟 1.x 相容）。
- [x] Cloudflare 應用移到 `app`（代號仍是 `app`，別名 `cloudflare`），Verilog、Veryl 移到 `hw`。
- [x] 網站：語言列最前面的領域選單（`#area=app`），每類各自的語言按鈕、更多語言選單（沒有其他語言時隱藏）、首頁（介紹與熱門清單；AI 模型先顯示「即將推出」）；套件頁與語言自動切到所屬領域；語言目錄依領域分組。
- [x] CLI：`rupm search … --area app|hw|ai|all`（預設 `lib`）；`rupm langs` 依領域分組。
- [x] 文件：spec、guide、add-language、README。

## 2.1：應用類（iOS、Android、React、Vue、純前端）

- [x] 三個描述檔 `ios`、`android`、`react`（`area = "app"`），新的安裝方式 `style = "app"`：整個（子）資料夾下載到 `./<名稱>`，執行 `setup`（React 的 `npm install`），印出怎麼跑起來（iOS 找出 `.xcworkspace` / `.xcodeproj`；有 Podfile 才提示 `pod install`）；記在 `rupm.lock`，`rupm list` 列出；`rupm remove` 保留資料夾。
- [x] 收錄的判斷：`markers` 可以用 `{folder}`（iOS 的 `<名稱>.xcodeproj`），`marker_match` / `marker_reject` 檢查內容。實際試過：IceCubesApp、Bark（iOS）、Now in Android、Element X（Android）、shadcn taxonomy、omni-tools（React）收錄；OkHttp（Android 函式庫）、zustand、facebook/react（React 函式庫）、CodeEdit（macOS 應用）不收。
- [x] 監控 GitHub：`topic:ios-app`、`topic:android-app`、`topic:react-app` 等，50 星以上。
- [x] 網站：應用類的語言列是 Cloudflare、React、iOS、Android；應用頁顯示手動下載與啟動方式、README 的截圖。
- [x] 2.1.1：Vue（`vue` 加建置工具，函式庫不算）與純前端（`html`：`index.html` 有 `<script>`、沒有 `package.json`，不必建置）。試過：vue-element-admin、Geeker-Admin 收錄，vuejs/core、element-plus 不收；2048 收錄。純前端在熱門專案裡很少（多數網頁應用都有 package.json），主要靠作者自己 `rupm publish`。
- 之後：Flutter、React Native、Electron、Tauri、Svelte 等（每種一個描述檔）；子資料夾裡的 iOS 專案（`ios/Runner.xcodeproj` 是 Flutter）。

## 2.2：AI 模型（Hugging Face）

- [x] 內建語言 `hf`（`area = "ai"`，別名 `huggingface`、`model`）。模型不放進 rupm 索引：網站代查 Hugging Face 的 API（搜尋依下載數、熱門用 trending、單一模型含檔案大小）。
- [x] 任務過濾：`/api/v1/search?task=`、`/api/v1/top?eco=hf&task=`、`/api/v1/tasks`；網站的 AI 模型區有任務選單，CLI 是 `rupm search … --task`。
- [x] 模型頁：任務、函式庫、參數量、大小與檔案數、授權、是否需要申請、下載數與按讚數；手動下載的 `hf download` 指令（帶 commit）。
- [x] CLI：`rupm install hf:owner/name[@版本] [--to 資料夾]` 先問 Hugging Face 那個版本的 commit，再 `hf download --revision <commit>`；`rupm.lock` 記 `rev` 與 `commit`；`rupm install` 照 lock 還原、`outdated` / `update` 看分支有沒有新 commit、`remove` 只改 lock、`list` 列出。
- [x] token 一律交給 `hf auth login`，rupm 不碰；要申請的模型安裝時提醒。
- 之後：資料集（`hf download --repo-type dataset`）、Ollama、GGUF 檔案挑選（`--include`）。

## 2.3：硬體類（Arduino、PlatformIO）

- [x] 描述檔 `platformio`（PlatformIO Registry 的搜尋 API，依熱門度；`pio pkg install --library` 寫進 `platformio.ini` 的 `lib_deps`，`rupm list` 讀 `lib_deps`）與 `arduino`（Arduino 沒有搜尋 API，用 PlatformIO Registry 裡 `framework:arduino` 的函式庫，名稱相同；`arduino-cli lib install`）。兩個都是 `area = "hw"`、`category = "embedded"`。
- [x] 全領域搜尋：軟體套件的轉接語言（Go、Ruby…）仍要用 `-e` 指定，硬體類的轉接語言跟 Verilog、Veryl 一起搜（`rupm search dht --area hw`、網站的硬體專案區）。
- [x] 網站：硬體專案區的語言列是 Arduino、PlatformIO、Verilog、Veryl；首頁有 Arduino、PlatformIO 的熱門函式庫（`/api/v1/top?eco=arduino`，registry 依熱門度的前 50 個）。
- 評估過但先不做：VHDL（沒有共通的套件格式，可以先用 `verilog` 的 vendor 方式下載）、Chisel（Scala 的 Maven 套件）、FuseSoC（core 檔案；之後可以把 `.core` 當成 Verilog 收錄的判斷）。

## 2.4：更多應用（Flutter、React Native、Electron、Tauri）

- [x] 四個描述檔，都是 `style = "app"`：`flutter`（最上層的 `lib/main.dart` 呼叫 `runApp`；`flutter pub get`）、`reactnative`（`app.json` / `app.config.*` 有 `expo` 或 `displayName`；`npm install`）、`electron`（`package.json` 依賴 electron，有 `main` 或打包工具；`npm install`）、`tauri`（`src-tauri/tauri.conf.json`；`npm install`，提示 `npm run tauri dev`）。
- [x] React、Vue 加 `exclude_markers`：有 `src-tauri/` 的算 Tauri。
- [x] 實際試過：spacex-go、flutter_ui_challenges（Flutter）、Rainbow、Mattermost、Bluesky（React Native）、FreeTube、electron-quick-start（Electron）、clash-verge-rev、cinny-desktop（Tauri）收錄；fl_chart、flutter/flutter、react-native-reanimated、electron-store、electron/electron、tauri-apps/tauri 不收。本機跑一輪監控加了 28 個（fluffychat、draw.io、洛雪音樂……）。
- 相容性：`flutter` 原本是 Dart 的別名，現在是 Flutter 應用的代號；Dart 套件請用 `dart:` 或 `pub:`。

## 2.5：AI 資料集與本機模型服務

做法（使用者選的）：只用 llama.cpp，不轉接 Ollama、不自己寫推論引擎。

- [x] 資料集：內建語言 `dataset`（`area = "ai"`）；網站代查 Hugging Face 的 `/api/datasets`（搜尋、熱門、資料集頁：任務、資料筆數、格式、大小、授權）；`rupm install dataset:owner/name` 用 `hf download --repo-type dataset`，`rupm.lock` 記 commit；還原、outdated / update、remove、list 都支援。
- [x] GGUF：repo 裡有 `.gguf` 檔的模型，`rupm install` 只下載一個量化版本（預設照 Q4_K_M、Q4_K_S、Q4_0…Q8_0、BF16 的順序挑，`--quant` 指定；分割檔一起下載；不含視覺模型的 mmproj），檔名記在 `rupm.lock` 的 `file`。網站與 CLI 用同一套挑法。
- [x] `rupm serve`：`llama-server -m <檔案> --alias <模型>`，OpenAI 相容的 API（`--host`、`--port`，`--` 之後的參數交給 llama.cpp）；`rupm run`：`llama-cli`，有提示詞就 `-st` 只回答一次。模型在 `rupm.lock` 裡就用 lock 的版本，不在就下載最新版（不寫 lock）；沒有 GGUF 檔的模型自動改用 `<名稱>-GGUF`，再沒有就列出 Hugging Face 上的 GGUF 版本。
- [x] Hugging Face 的網址可以直接當套件名稱（`rupm install https://huggingface.co/...`）。
- [x] 網站：任務選單加「可在本機執行（GGUF）」（`task=gguf`）；模型頁有「本機執行（llama.cpp）」，列出每個量化版本的大小。
- [x] 實際試過：Qwen/Qwen3-0.6B-GGUF 用 llama.cpp（b13146）`rupm run` 與 `rupm serve`（8 GB 的 M3，`-c 4096`，記憶體最高約 1.8 GB）。llama.cpp 預設的 context 是模型上限 40960，曾把 8 GB 的電腦拖到當機，所以 rupm 預設帶 `-c 4096`。
- 之後：多個模型同時服務（llama-server 的 router 模式）、背景執行（`rupm serve -d`）、mlx-lm（Mac）。

## 2.6：發現還沒發佈的套件（Rust、npm、Python）✓

這些語言已經有很好的套件管理器，但 GitHub 上很多好用的專案從來沒有發佈到官方 registry。

- [x] 網站代查（`site/src/unpub.js`）：GitHub 搜尋該語言的 repo（npm 是 JavaScript 或 TypeScript，依星數，前 50 個），讀根目錄的 `Cargo.toml`、`package.json`、`pyproject.toml` / `setup.py` 取得套件名稱，再問 crates.io / npm / PyPI。同名套件存在而且 registry 記的 GitHub repo 是同一個（擁有者相同或 repo 名稱相同，因為 repo 常改名或轉移）就算已發佈；沒有同名套件，或同名的是別人的專案，就是未發佈。
- [x] 不算套件的略過：manifest 不在根目錄、Cargo.toml 只有 `[workspace]` 或只有執行檔（沒有 `[lib]`、也沒有 `src/lib.rs`）、package.json 是 `private` 或 Electron 應用、或沒有 `exports`／`module`／`types`／`files`／`bin`，以及 pre-commit 的佔位套件。
- [x] `/api/search` 加 `src=all|published|unpublished`：指定語言時預設 `all`，全部語言一起搜時預設 `published`（避免每次都用到 GitHub 搜尋的額度；沒有 `GITHUB_TOKEN` 時每分鐘 10 次，結果在記憶體快取 10 分鐘）。`/api/pkg/<eco>/owner/repo` 是 GitHub 上的套件。
- [x] 網站：Rust、npm、Python 有「來源」選單（已發佈與未發佈、已發佈、未發佈）；未發佈的另外列一段（依星數），標「未發佈 · GitHub」，套件頁說明套件名稱與安裝方式。
- [x] CLI：`rupm search -e npm` 也列出未發佈的（標 `[未發佈]`），`--published`、`--unpublished` 過濾；`rupm install npm:owner/repo`（rust:、pip: 一樣）直接從 GitHub 安裝，用 `git ls-remote` 釘在一個 commit（`@tag` 或 `@分支` 也行）。
- 版本記在各語言自己的檔案，不另外寫 `rupm.lock`（跟「不取代 cargo、npm、pip」一致）：Cargo.toml 的 `rev`、package.json 的 `github:owner/repo#commit`、requirements.txt 的 `套件 @ git+https://github.com/owner/repo@commit`。
- 實際試過：`rust:ammkrn/nanoda_lib`、`npm:sansolovyov/twinspark-js`、`pip:pallets/itsdangerous@2.2.0` 安裝與移除。

## 2.7：CLI 多國語言 ✓

- [x] 語言：`RUPM_LANG`，再來是 `LC_ALL`、`LC_MESSAGES`、`LANG`；`zh_TW`／`zh_HK` 繁中、`zh_CN`／`zh_SG` 简中，其他語言用英文；都沒設（或 `C`、`POSIX`）維持繁中，跟以前一樣。
- [x] 做法（`src/i18n.rs`）：原文留在程式裡，`println!` 換成 `say!`。程式裡含中文的字串整句當樣板（`scripts/cli_i18n.py` 抽出，315 句），印出前比對樣板，格式參數的值也照樣翻譯（訊息常常一層包一層），再填進譯文；比對不到的（套件說明、指令輸出）原樣印出，不會像逐字替換那樣改到資料。兩個格式參數緊接著時，前一個不含中文，才分得開。
- [x] 英文：整句都翻完後，程式裡接起來的全形標點（清單的「、」、括號）換成英文的。說明文字另外維護 `i18n/help.en.txt`。
- [x] 简中：OpenCC（`tw2sp`）從原文產生，包括說明文字。
- [x] CI：`scripts/cli_i18n.py --check` 檢查字典不缺、格式參數一致。
- 之後：其他語言（日、韓、法、德、西）照網站的字典流程加；網站 API 回給 CLI 的文字（例如手動安裝的註解）還是中文。

## 2.8～2.10：Lean 套件裝成執行檔 ✓

- [x] 2.8：`rupm install lean:<套件> --bin` 建置 `lean_exe` 裝到 `~/.local/bin`；`rupm clean` 清沒在用的 toolchain 與快取。
- [x] 2.9：`rupm setup` 安裝語言環境（elan、rustup、node、python、cmake…）；2.9.1 `--bin` 優先用本機已有的 toolchain。
- [x] 2.10：`--bin` 釘的版本本機沒有時，移開快取副本的 `lean-toolchain`，用本機預設版本編譯；一次裝多個執行檔。

## 2.11：盡量用本機的 Lean 版本 ✓

問題：每個 Lean 專案都用 `lean-toolchain` 釘版本，本機沒有那個版本時，在專案裡執行 `lake`、`lean`，甚至 `elan show`，都會先下載 1～2 GB。

- [x] 查詢不觸發下載（`src/leantc.rs`）：本機有哪些版本、預設版本、有沒有 override，都看 `~/.elan/toolchains` 與 `settings.toml`，不在專案裡執行 elan。`stable` 這種頻道名稱解析成本機裝好的最新正式版；下載中斷留下的 `.lock` 不算裝好。
- [x] `rupm new lean`（和 Lean 範本）預設用本機的預設版本；`--toolchain latest` 才查網路上最新的。
- [x] `rupm lean use-local`：預設 `elan override set`（只在這台電腦生效，實測 override 的優先順序高於 `lean-toolchain`）；`--write` 改寫 `lean-toolchain`；`--unset` 還原。
- [x] 執行 `lake` 前（install、remove、sync…）：專案釘的版本本機沒有、也沒有 override 時提醒；終端機上問要不要下載（預設不下載），不是終端機照常繼續。
- [x] `rupm clean` 原本在目前資料夾跑 `elan show`，在釘了未安裝版本的專案裡會觸發下載；改成看資料夾。
- [x] `--bin` 的判斷抽成 `use_default_for_build`，補上單元測試；CLI 測試用假的 `~/.elan`、elan、lake。
- 依賴跟著換：見 2.12。

## 2.12：換成本機版本時，依賴也跟著換 ✓

- [x] `rupm lean use-local` 檢查 lakefile（toml、lean）的每個 `require`：釘在 tag 上的，用 `lean::pick` 找跟本機版本相容的 tag（mathlib 這類用 toolchain 當 tag 的會先直接看同名的 tag）；git 位址沒寫在 lakefile 的（Reservoir 的 `scope`）查 rupm 索引。跟著分支或沒釘版本的交給 `lake update`。
- [x] 預設只列出建議（override 模式承諾不改檔案）；`--write` 一起改 lakefile 的 `rev`（保留原本排版）與 `rupm.lock`，再 `lake update <依賴>`。
- [x] 「實際會用的 toolchain」（`lean::effective_toolchain`）：有 override 就看 override，`rupm install`、`update`、`outdated` 挑相容版本都用它。
- 實際試過：minimath（mathlib `v4.36.0`）在本機 v4.37.0 下建議 `v4.36.0 → v4.37.0`。
- 之後：間接依賴（lake-manifest.json 裡 `inherited` 的）不另外處理，跟著直接依賴的新版本由 lake update 決定。

## 2.13：rupm run（像 uv run）✓

- [x] `rupm run <名稱> [參數...]`：依序找 `rupm.toml` 的 `[scripts]`、lakefile 的 `lean_exe`（`lake exe`）、`package.json` 的 scripts（`npm run`）、檔案（`.lean` 用 `lake env lean --run` 或 `lean --run`，`.py`、`.js`、`.ts`、`.sh`）、指令。
- [x] 環境：`PATH` 加上 `node_modules/.bin`、`.venv/bin`、`.lake/build/bin`；有 `.venv` 就設 `VIRTUAL_ENV`。結束碼照程式的。
- [x] 執行前：`rupm.toml` 有依賴、而且它或 `rupm.lock` 在上次 sync 之後改過，就先 `rupm sync`（記號在 `$RUPM_HOME/run-stamps`）；`--no-sync` 不要。執行 lake 前照樣檢查 toolchain（2.11）。
- [x] 跟模型對話改名 `rupm chat`；`rupm run hf:…` 提醒後照舊執行。
- `rupm x`：見 2.14。

## 2.14：rupm x（像 uvx）✓

- [x] `rupm x <語言:套件>[@版本] [程式] [參數...]`：不改專案、不寫 `rupm.lock`，直接執行套件裡的程式。
- [x] Lean：`leanbin::build` 從 `--bin` 抽出來共用（clone 到 `$RUPM_HOME/lean-src`，只建置要用的 lean_exe，建置過就直接用；toolchain 照 2.11）。
- [x] npm：`npx --yes`（`--bin` 用 `--package`）。pip：有 `uvx` 就交給它，沒有就用快取的 venv（`$RUPM_HOME/x/pip/`）。Rust：`cargo install --root $RUPM_HOME/x/rust/<套件>`。
- [x] 挑程式：`--bin` → 第一個參數剛好是程式名稱 → 唯一的 → 跟套件同名的；都不是就列出全部。
- 實際試過：`rupm x lean:leanai leanrepl`（用已經建置的快取）、`rupm x npm:cowsay@1.6.0`、`rupm x pip:ruff --version`（uvx）、`rupm x pip:pyjokes`（沒有 uvx 時的 venv，第二次直接用快取）。
- 之後：GitHub 上的套件（`npm:owner/repo` 等）；`rupm clean` 清 `$RUPM_HOME/x`。

## 2.15：rupm init、rupm sync --frozen ✓

- [x] `rupm init [--force]`：從目前資料夾的 lakefile（`require` 的 rev、GitHub 位址）、`conanfile.txt`、`cmake/rupm-deps.cmake`、`Cargo.toml`（略過 `path` 依賴）、`package.json`（略過 `file:`）、`requirements.txt`、描述檔語言的 manifest 與 `rupm.lock` 產生 `rupm.toml`；版本照原本寫的，分支名稱當成 `"*"`。
- [x] `rupm sync --frozen`（給 CI）：只照 `rupm.lock` 補齊、不解析新版本、不寫 lock。`rupm.toml` 有、lock 沒有的依賴（npm、Rust、pip 看 manifest，版本交給各自的 lock 檔），或專案跟 lock 不一致（`restore` 的「注意」），或 lock 被改了，都會失敗。
- 實際試過：rupm 自己的 `Cargo.toml`、minimath 的 `lakefile.toml`（`mathlib = "v4.36.0"`）。

## 暫時不做

- **不自己託管套件內容**：程式碼一律留在 GitHub（或各語言官方的 registry），rupm 只做索引與安裝。
- **不取代 cargo、npm、pip**：這些語言只轉接，不另外做依賴解析。
- **不做私有套件**：1.0 之前只收錄公開的專案。
