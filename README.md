# rupm — 多語言套件管理器與搜尋網站

rupm 替兩種**沒有好用中央套件管理**的語言，以及 **Cloudflare Workers / [rucloud](https://github.com/ccc-claude-opus/rucloud) 應用**整理索引，並對已經有完整套件管理器的語言直接轉接：

| 語言 | 索引來源 | `rupm install` 做什麼 |
|---|---|---|
| Lean | rupm 索引：Reservoir + GitHub（Reservoir 沒收錄的也收）前 100 名 | 在 `lakefile.toml`（或 `lakefile.lean`）加 `require`，再跑 `lake update` |
| C/C++ | rupm 索引：GitHub 星數前 100 的函式庫，對照 ConanCenter | ConanCenter 有：寫進 `conanfile.txt` 再跑 `conan install`；沒有：寫進 `cmake/rupm-deps.cmake`（CMake FetchContent） |
| Rust | crates.io API | `cargo add` |
| npm | registry.npmjs.org API | `npm install` |
| Python | PyPI JSON API | `pip install`（有 `requirements.txt` 會一併寫入） |
| Cloudflare 應用 | rupm 索引：cloudflare/templates、rucloud 的 apps / examples、GitHub topic:cloudflare-workers 前 100 名（應用可以在 repo 的子資料夾裡） | 下載應用資料夾（子資料夾用 sparse checkout），有 npm 依賴就 `npm install` / `npm run build`，再 `rucloud deploy`（`--wrangler` 改用 `wrangler deploy` 部署到 Cloudflare） |

網站：<https://rupm.rucloud.cc/>（標準 wrangler 專案，同一份程式碼可以 `wrangler deploy` 到 Cloudflare，也可以 `rucloud deploy` 到自己的主機）。

```mermaid
flowchart LR
  CLI[rupm CLI] -->|lean / cpp| Site[rupm 網站 Worker]
  Web[瀏覽器] --> Site
  Site --> D1[(D1：Lean、C/C++、應用索引)]
  Site -->|rust / npm / pip| Reg[crates.io / npm / PyPI]
  CLI -->|rust / npm / pip| Reg
  CLI -->|install| Tools[lake / conan / cargo / npm / pip / rucloud / wrangler]
  Script[scripts/build_index.py] -->|public/data/*.json| D1
```

## 目錄

```
Cargo.toml, src/, tests/      rupm CLI（Rust）
site/                         網站（標準 wrangler 專案）
  src/worker.js               Worker：/api/search、/api/top、/api/pkg、/api/ecosystems
  schema.sql                  D1 結構（Worker 也會自己 CREATE TABLE IF NOT EXISTS）
  public/                     網頁（index.html、app.js、style.css）
  public/data/{lean,cpp,app}.json   索引（scripts/build_index.py 產生，commit 進 repo）
  test/api.test.mjs           網站 API 測試
data/extra.json               一定要收的 GitHub 套件 / 應用（不管星數、Reservoir 有沒有收錄）
scripts/build_index.py        產生索引
```

## rupm CLI

```bash
cargo install rupm
# 最新的開發版：cargo install --git https://github.com/ccc-claude-opus/rupm
# 或在 repo 裡：cargo install --path .
```

```bash
rupm search json                 # 搜全部語言
rupm search math -e lean         # 只搜 Lean
rupm info lean:mathlib           # 詳細資料與手動安裝的寫法
rupm install mathlib             # 在 Lean 專案裡（看得到 lakefile）不用寫 lean:
rupm install github:ccc-lean/leanai   # 不在索引裡的 GitHub 套件
rupm install cpp:fmt cpp:stb     # fmt 走 conan，stb 走 FetchContent
rupm install rust:serde npm:react pip:requests
rupm remove leanai
rupm list                        # 列出目前專案各 manifest 的依賴
```

### Cloudflare 應用（Cloudflare Workers / rucloud）

```bash
rupm search blog -e app                          # 搜尋應用
rupm info app:friendbook                         # 用到哪些綁定（D1、KV…）、在哪個資料夾
rupm install app:friendbook                      # 下載到 ./friendbook，再 rucloud deploy
rupm install https://github.com/ccc-claude-opus/rucloud/tree/main/apps/map   # 不在索引裡也行
rupm install app:cloudflare/templates/d1-template --to mysite --app mysite
rupm install app:friendbook --wrangler           # 改部署到 Cloudflare（npx wrangler deploy）
rupm install app:friendbook --no-sync            # 只下載；之後 cd friendbook && rucloud dev .
rupm remove app:friendbook [--purge]             # rucloud delete（--purge 連 D1、KV… 一起刪）
```

- 應用的寫法：索引名稱（`app:friendbook`）、`app:owner/repo/子資料夾`、或 GitHub 網址 `https://github.com/owner/repo/tree/分支/子資料夾`（網址有子資料夾時不必寫 `app:`）。
- 部署到哪台 rucloud：`--admin <網址>` 或環境變數 `RUCLOUD_ADMIN`（預設 `http://127.0.0.1:8799`），token 用 `RUCLOUD_ADMIN_TOKEN`（rucloud 自己讀）。遠端主機的管理埠通常只聽 127.0.0.1，先開 SSH 通道：`ssh -N -L 8799:127.0.0.1:8799 主機`。
- `--app` 改部署用的名稱（預設用套件名稱），`--to` 改下載的資料夾。資料夾已經存在而且是 Cloudflare 應用，就直接用它重新部署。

- `<套件>` 可以寫 `語言:名稱`、只寫名稱（從目前目錄的 lakefile / conanfile / CMakeLists.txt / Cargo.toml / package.json / requirements.txt 判斷語言）、`github:owner/repo`，或 Lean 的 `lean:owner/name`（直接查 Reservoir）。
- `--no-sync`：只改 manifest，不執行 `lake update` / `conan install`。
- `RUPM_REGISTRY`：rupm 索引網站，預設 `https://rupm.rucloud.cc`，本機開發可設成 `http://localhost:8787`。
- `RUPM_PYTHON`：pip 用哪個 Python，預設 `python3`。

Lean 的寫法：Reservoir 有收錄的套件用 scope（lake 會自己解析版本），沒收錄的用 git 位址：

```toml
[[require]]
name = "mathlib"
scope = "leanprover-community"

[[require]]
name = "leanai"
git = "https://github.com/ccc-lean/leanai"
rev = "main"
```

C/C++ 用 FetchContent 時，rupm 會在 `CMakeLists.txt` 的 `project(...)` 後面自動加上 `include(cmake/rupm-deps.cmake)`。

## 收錄自己的專案（rupm publish）

已經放在 GitHub 上的 Lean、C/C++ 或 Cloudflare 應用，可以登記進 rupm 的索引；**程式碼還是在 GitHub**，rupm 只記錄位置與說明。

```bash
rupm login                      # 有 gh 就用 gh auth token；沒有的話貼上 GitHub personal access token
cd my-lean-lib                  # 在 repo 裡，或它的子資料夾（例如 apps/blog）
rupm publish                    # 依 lakefile / CMakeLists.txt / wrangler 設定判斷 lean、cpp、app
rupm publish app --name myblog  # 指定語言、名稱
rupm publish --github           # 用 GitHub 位址當名稱：lean:owner/repo 或 app:owner/repo/apps/blog
rupm publish --branch v1        # 預設收錄 repo 的預設分支
rupm whoami                     # 帳號與自己收錄的套件
rupm unpublish app:myblog
rupm logout
```

- `repo` 取自 `git remote get-url origin`，子資料夾取自目前目錄相對於 repo 根目錄的位置（也可以用 `--repo owner/repo`、`--path 子資料夾` 指定）。收錄的是 GitHub 上的版本，本機沒 push 的修改不算。
- 驗證：網站拿你的 GitHub token 問 GitHub「你是誰」「你對這個 repo 有沒有 push 權限」，問完就丟，不保存。只收公開 repo。token 存在本機 `~/.config/rupm/credentials.json`（權限 600），也可以用環境變數 `RUPM_GITHUB_TOKEN`。
- 名稱：同一個語言裡不能重複。重複時會提示換名稱（`--name`），或用 GitHub 位址當名稱（`--github`）。已經在自動索引裡的專案不必收錄。同一個資料夾再 publish 一次就是更新說明、星數等資料。
- 子資料夾的 Lean 套件安裝時寫成 `subDir = "…"`，C/C++ 寫成 FetchContent 的 `SOURCE_SUBDIR`。
- Rust / npm / pip 請用它們自己的 `cargo publish` / `npm publish` / `twine upload`。

## 網站 API

| 路徑 | 說明 |
|---|---|
| `GET /api/ecosystems` | 支援的語言 |
| `GET /api/search?q=&eco=all\|lean\|cpp\|rust\|npm\|pip\|app&limit=20` | 搜尋，每個語言一組結果；PyPI 沒有搜尋 API，只查完全同名的套件 |
| `GET /api/top?eco=lean\|cpp\|app` | rupm 索引的全部套件（依星數） |
| `POST /api/publish` | 收錄：body `{eco, repo, path?, branch?, name? \| github: true}`，`Authorization: Bearer <GitHub token>`；名稱重複回 409（帶 `suggestion`） |
| `DELETE /api/publish/<eco>/<name>` | 移除自己收錄的套件（收錄者或對 repo 有 push 權限的人） |
| `GET /api/whoami` | token 對應的 GitHub 帳號與他收錄的套件 |
| `GET /api/pkg/<eco>/<name>` | 單一套件；回應帶 `rupm`（安裝指令）、`manifest`、`snippet`（手動要加的內容） |

## 更新索引

```bash
python3 scripts/build_index.py            # 全部；也可以只做 lean / cpp / app
```

需要 `gh` 已登入；中間結果快取在 `.cache/`（可整個刪掉）。

- Lean：淺層 clone `leanprover/reservoir-index` 讀全部 metadata（含星數、版本），加上 GitHub 搜尋 `language:Lean` 中有 lakefile 但 Reservoir 沒收的，以及 `data/extra.json`，依星數取前 100（extra 一定收）。
- C/C++：GitHub 搜尋 `language:C` / `language:C++` 星數 ≥ 1500 的 repo，只留函式庫（ConanCenter 有同名 recipe，或 topics 標了 library / header-only），依星數取前 100；ConanCenter 的版本取 `recipes/<名稱>/config.yml` 裡最新的。名稱對不上的知名套件寫在腳本的 `ALIAS`。
- 應用：整個掃過 `MULTI_APP_REPOS`（rucloud、cloudflare/templates）裡所有含 `wrangler.jsonc` / `.json` / `.toml` 的資料夾（一定收），再加 GitHub topic `cloudflare-workers` / `cloudflare-worker` / `wrangler` 中根目錄就是 wrangler 專案的 repo，依星數補滿 100 個；從 wrangler 設定讀出用到的綁定，子資料夾的說明取自它的 README。

重新產生後 commit、重新部署即可：JSON 裡的 `generated` 時間變了，Worker 下一次請求就會把 D1 的資料換掉。

## 本機開發與測試

```bash
cd site && rucloud dev . --d1-init DB=schema.sql   # http://localhost:8787（或 npx wrangler dev）
cd site && node --test test/*.test.mjs             # API 測試（RUPM_URL 預設 http://localhost:8787）
cd site && RUPM_TEST_TOKEN=$(gh auth token) node --test test/*.test.mjs   # 加上收錄的測試（在 rupm repo 的 site/ 收錄再刪掉）
cargo test                                         # CLI 測試（假的索引網站、本機 git repo、假的 rucloud，不連外網）
```

## 部署

```bash
# 在 rucloud repo 裡執行
deploy/upload-site.sh ../rupm/site rupm    # → https://rupm.rucloud.cc/
```

部署到 Cloudflare：在 `site/` 執行 `npx wrangler d1 create rupm-db`，把 database_id 填進 `wrangler.jsonc`，再 `npx wrangler deploy`。
