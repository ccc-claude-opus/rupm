# rupm 格式規格與相容性承諾（1.0 起）

> 2.0 只**新增**欄位與參數（`area`），`rupm.toml`、`rupm.lock`（`version = 1`）與 `/api/v1` 都跟 1.x 相容；1.x 的 CLI 可以繼續使用。

這份文件定義 rupm 1.x 期間固定的格式：`rupm.toml`、`rupm.lock`、語言描述檔（`langs/*.toml`）與網站 API（`/api/v1`）。

## 相容性承諾

1.x 期間：

- **只增不改**：已經有的欄位、路徑、值的意思不變；新功能只用新的欄位或新的路徑。
- **舊版 CLI 讀新檔案**：
  - `rupm.lock` 與 API 回應裡不認得的欄位一律忽略；
  - `rupm.toml` 依賴裡不認得的欄位只警告、不中斷。
- **不相容就換版本號**：
  - `rupm.lock` 的 `version` 目前是 `1`，不相容的改變會把它改成 `2`，舊版 CLI 讀到時會請使用者更新 rupm；
  - API 不相容的改變用新的路徑 `/api/v2`，`/api/v1` 繼續保留。
- **舊版 CLI 能用新版網站**：
  - 0.x 的 CLI 用 `/api/...`，1.0 起 `/api/v1/...` 是同一組 API；
  - 兩者永遠保留，回應相同。

## rupm.toml

專案根目錄的依賴宣告，`rupm sync` 讀它。完整說明見 [rupm-toml.md](rupm-toml.md)。

```toml
[<語言 id>]                      # rupm langs 列出的 id 或別名
<名稱> = "<版本需求>"
<名稱> = { version = "<版本需求>", github = "<owner/repo>", source = "<來源>" }
```

| 欄位 | 型別 | 意思 |
|---|---|---|
| `version` | 字串 | 版本需求；`""`、`"*"`、`"latest"` 是最新的穩定版 |
| `github` | 字串 | `owner/repo`：不查索引，直接用這個 repo |
| `source` | 字串 | Cloudflare 應用的來源（`github:owner/repo/子資料夾` 或 git 網址） |

版本需求的文法（逗號分隔的條件全部都要符合）：

$$
\begin{aligned}
\texttt{\^{}}x.y.z &\Rightarrow\ \ge x.y.z,\ < (x{+}1).0.0 \quad (x > 0)\\
\texttt{\^{}}0.y.z &\Rightarrow\ \ge 0.y.z,\ < 0.(y{+}1).0\\
\texttt{\~{}}x.y &\Rightarrow\ \ge x.y.0,\ < x.(y{+}1).0\\
x.\texttt{x} &\Rightarrow\ \ge x.0.0,\ < (x{+}1).0.0
\end{aligned}
$$

另外有 `>=`、`>`、`<=`、`<`、`=`。只寫 `1.2.3`（沒有運算子）表示「這個 tag」。git 來源的套件只考慮穩定版的 tag（不含 `-rc`、`-beta` 等）。

## rupm.lock

rupm 產生、要 commit 的檔案，記錄 rupm 自己管理的依賴實際用的版本。cargo、npm、pip 用自己的 lock 檔，不記在這裡。

```toml
version = 1

[[package]]
eco = "lean"                     # 必填：語言 id
name = "batteries"               # 必填：在 manifest 裡的名稱
source = "git"                   # 必填：git、reservoir 或 conan
git = "https://github.com/leanprover-community/batteries"
rev = "v4.36.0"                  # 寫進 manifest 的版本（tag 或分支）
commit = "0123…"                 # rev 當時的 commit（40 字元 SHA）
```

| 欄位 | 用在 | 意思 |
|---|---|---|
| `git` | git 來源 | git 網址 |
| `rev` | git 來源 | tag 或分支 |
| `commit` | git 來源 | 完整的 commit SHA；還原時下載這個 commit，下載到的不是它就停止安裝 |
| `subdir` | 應用、子資料夾套件 | repo 裡的子資料夾 |
| `scope` | Lean（Reservoir） | Reservoir 的 scope |
| `reference` | C/C++（conan） | conan reference，例如 `fmt/11.0.2` 或 `cjson/[^1.7]` |
| `dir`、`app` | 應用 | 下載到的資料夾、部署名稱 |
| `file` | GGUF 模型（2.5 起） | 只下載的那個 `.gguf` 檔（分割檔是第一個）；還原時只下載它 |
| `dir` | AI 模型與資料集（`eco = "hf"` 或 `"dataset"`、`source = "huggingface"`，2.2 / 2.5 起） | `--to` 指定的資料夾；沒有就是 Hugging Face 的共用快取。`rev` 是分支或 tag（預設 `main`），`commit` 是 Hugging Face 的 commit |

`[[package]]` 依 `eco`、`name` 排序，重新產生時內容穩定（方便 diff）。

## 語言描述檔（langs/*.toml）

加一種語言只要一個描述檔，欄位說明見 [add-language.md](add-language.md)。1.x 期間：

- 已有的欄位（`id`、`label`、`aliases`、`kind`、`manifest`、`tool`、`[name]`、`[install]`、`[new]`、`[list]`）意思不變；
- `kind` 只會是 `indexed` 或 `adapter`；
- `install.style` 目前是 `toml`、`command`、`vendor`，之後可能增加新的 style；
- 舊版 CLI 讀到不認得的 style 會報錯，只影響那個描述檔。

## 網站 API（/api/v1）

回應都是 JSON（徽章是 SVG）。錯誤回 `{"error": "說明"}` 和對應的 HTTP 狀態碼。

| 方法與路徑 | 說明 |
|---|---|
| `GET /api/v1/ecosystems?area=` | 支援的語言：`[{id, label, indexed, area, …}]`；`area`（2.0 起）是領域：`lib` 軟體套件、`app` 應用、`hw` 硬體專案、`ai` AI 模型；帶 `?area=` 只列一個領域 |
| `GET /api/v1/search?q=&eco=&limit=&in=&area=` | 搜尋；`eco=all` 回每個語言一組結果；`in`（1.3 起）是範圍：`all`、`name`、`desc`，沒寫等於 `all`；`area`（2.0 起）限定 `eco=all` 搜哪個領域：`lib`、`app`、`hw`、`ai`、`all`，沒寫等於 `all`（跟 1.x 一樣）；`task`（2.2 起）只搜某個任務的 AI 模型或資料集（`/api/v1/tasks` 列出可用的值；`task=gguf`（2.5 起）只看有 GGUF 檔、可以用 llama.cpp 執行的模型） |
| `GET /api/v1/search?…&src=` | `src`（2.6 起）只對 `rust`、`npm`、`pip`：`published` 官方 registry、`unpublished` GitHub 上還沒發佈的、`all` 兩者；指定 `eco` 時預設 `all`，`eco=all` 時預設 `published`。未發佈的套件 `name` 是 `owner/repo`，帶 `unpublished: true`、`package`（manifest 裡的套件名稱）；GitHub 搜尋失敗時那一組帶 `github_error` |
| `GET /api/v1/top?eco=` | 索引的全部套件（依星數）；`eco=hf`（2.2 起）是 Hugging Face 的熱門模型，可加 `task=` |
| `GET /api/v1/pkg/<eco>/<name>` | 單一套件；`install` 物件給 CLI 用（`git`、`rev`／`tag`、`lake`、`conan`、`cmake`、`path`…） |
| `GET /api/v1/lean/versions/<name>` | Lean 套件各版本的 `lean-toolchain` |
| `GET /api/v1/trending`、`GET /api/v1/new` | 近 30 天安裝最多、最近加入 |
| `POST /api/v1/publish`、`DELETE /api/v1/publish/<eco>/<name>`、`GET /api/v1/whoami` | 收錄與移除（`Authorization: Bearer <GitHub token>`） |
| `POST /api/v1/stats/install` | 匿名安裝統計 `{eco, name}` |
| `POST /api/v1/report` | 回報問題套件 `{eco, name, reason}` |
| `GET /api/v1/reports`、`DELETE /api/v1/report/<eco>/<name>` | 管理者（`ADMIN_TOKEN`） |
| `POST /api/v1/builds`、`GET /api/v1/builds` | 建置驗證結果（寫入要 `VERIFY_TOKEN`） |
| `POST /api/v1/github/webhook` | GitHub App webhook（`X-Hub-Signature-256` 驗證） |
| `GET /api/v1/watch` | 監控 GitHub 的狀態 |
| `GET /badge/<eco>/<name>.svg` | 徽章 |

## 安全

| 項目 | 做法 |
|---|---|
| GitHub token（CLI） | 存在 `~/.config/rupm/credentials.json`，權限 `0600`；`RUPM_GITHUB_TOKEN` 優先。只送到 rupm 網站的 `/api/publish`、`/api/whoami` 和 GitHub API |
| 網站的權限 | 收錄、移除：用使用者的 token 向 GitHub 確認對 repo 有 push 權限；管理與建置驗證：Worker secret，比對用固定時間的比較 |
| webhook | HMAC-SHA256 簽章，固定時間比較 |
| 下載內容 | `rupm.lock` 記完整的 commit SHA；rupm 自己下載的（應用、Verilog IP）抓到的 commit 必須跟要求的一樣；Lean、CMake 由 lake、CMake 照 SHA 取得 |
| 仿冒名稱 | 收錄時跟熱門套件只差一個字（或只差大小寫、`-`、`_`、`.`）的名稱不給用 |
| 問題套件 | 3 個不同的人回報就暫時隱藏，等管理者確認 |
| 安裝統計 | 只有語言與套件名稱；IP 只存雜湊、兩天後刪除；`RUPM_NO_TELEMETRY=1` 或 `DO_NOT_TRACK=1` 關閉 |

## 下載快取

指定完整 commit SHA 的下載（照 `rupm.lock` 還原、或解析版本後）存在 `$RUPM_HOME/cache/git/`（預設 `~/.rupm/cache/git/`），同一個 commit 不重複下載；`RUPM_NO_CACHE=1` 停用，可以隨時刪掉整個資料夾。
