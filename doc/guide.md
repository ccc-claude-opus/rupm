# rupm 使用指南

## 入門

```bash
curl -fsSL https://rupm.rucloud.cc/install.sh | sh   # 預先編好的執行檔（macOS、Linux）
cargo install rupm                                     # 或用 cargo 編譯
rupm search json                 # 搜尋所有語言
rupm search ai --in name         # 只搜名稱（--in desc 只搜說明）；網站在搜尋框左邊選範圍
rupm search blog --area app      # 搜應用；--area hw 硬體專案、ai AI 模型、all 全部；網站在最上面的領域選單切換
rupm install hf:Qwen/Qwen3-0.6B  # AI 模型：hf download 下載，rupm.lock 記下 commit（--task 搜某個任務的模型）
rupm install lean:batteries      # 安裝到目前的專案（自動判斷 lakefile、CMakeLists.txt、package.json…）
rupm list                        # 目前專案用到的套件
rupm doctor                      # 檢查需要的工具（lake、cmake、conan、npm…）有沒有裝
```

`rupm install` 會改寫該語言自己的 manifest，再執行該語言的工具。rupm 管理的依賴（Lean、C/C++ 的 git 來源、Cloudflare 應用、描述檔語言、Hugging Face 模型）的確切版本記在 `rupm.lock`，請把它 commit 進 repo。

```mermaid
flowchart LR
  A[rupm install] --> B[改 manifest] --> C[執行 lake / conan / npm …] --> D[寫 rupm.lock]
  E[別人 clone 之後] --> F[rupm install 或 rupm sync] --> G[照 rupm.lock 的 commit 還原]
```

## 各語言

| 語言 | 專案的 manifest | `rupm install x` 做的事 |
|---|---|---|
| Lean | `lakefile.toml` / `lakefile.lean` | 加 `require`，挑 `lean-toolchain` 跟專案相同的版本，`lake update` |
| C/C++ | `conanfile.txt` 或 `CMakeLists.txt` | ConanCenter 有的走 conan；其他寫進 `cmake/rupm-deps.cmake`（FetchContent） |
| Rust | `Cargo.toml` | `cargo add` |
| npm | `package.json` | `npm install` |
| Python | `requirements.txt` / `pyproject.toml` | `pip install` |
| Cloudflare 應用 | — | 下載並部署到 rucloud（`--wrangler` 部署到 Cloudflare），自動建 D1、問 secrets |
| Veryl | `Veryl.toml` | 加到 `[dependencies]`，`veryl update` |
| Zig | `build.zig.zon` | `zig fetch --save` |
| Verilog / SystemVerilog | `ip/rupm.f` | 下載到 `ip/<名稱>`，HDL 檔案列進 `ip/rupm.f` |
| Go、Julia | `go.mod`、`Project.toml` | `go get`、`Pkg.add` |

一個專案用到好幾種語言時，用 [rupm.toml](rupm-toml.md) 一次宣告、`rupm sync` 一次裝好。

常用的其他指令：

```bash
rupm outdated                    # 哪些依賴有新版本
rupm update [名稱…]              # 升級並改寫 rupm.lock
rupm tree                        # 依賴樹
rupm remove lean:batteries
rupm audit                       # 用 OSV.dev 檢查已知漏洞（Cargo.lock、package-lock.json、requirements.txt、rupm.lock）
rupm new lean myproj             # 建立專案；rupm new lean-c、rupm new veryl … 見 rupm --help
```

## 維護者：讓 rupm 收錄你的專案

三種方式，擇一即可：

1. **自動**：rupm 每小時監控 GitHub，Lean、C/C++、Cloudflare 應用、Veryl、Zig、Verilog 的熱門專案會自動加入。
2. **rupm publish**：在 repo 裡執行 `rupm login && rupm publish`。rupm 用你的 GitHub 身分確認你對 repo 有 push 權限。
3. **GitHub App**：安裝 [rupm 的 GitHub App](https://github.com/apps/rupm-index)，安裝即收錄，push、release、tag 即時更新（[github-app.md](github-app.md)）。

收錄之後：

- 在 README 貼上徽章：`[![rupm](https://rupm.rucloud.cc/badge/<eco>/<名稱>.svg)](https://rupm.rucloud.cc/#pkg=<eco>%2F<名稱>)`；
- 每週的建置驗證會在網站上顯示「建置通過／失敗」；
- 要換名稱或說明，再執行一次 `rupm publish`；要移除，執行 `rupm unpublish`。

想支援新的語言：寫一個描述檔（[add-language.md](add-language.md)）。

## FAQ

**rupm 會取代 cargo、npm、pip 嗎？**
不會。這些語言 rupm 只轉接（搜尋查官方 registry，安裝執行官方工具）。rupm 自己做索引的，只有沒有好用的中央套件庫的語言。

**套件的程式碼放在哪裡？**
留在 GitHub（或官方 registry）。rupm 只記錄位置與版本，不託管程式碼。

**rupm.lock 跟 Cargo.lock、package-lock.json 有什麼不同？**
它只記 rupm 自己管理的依賴（git 來源的 commit SHA、conan reference、應用的來源）。cargo、npm、pip 的版本仍由它們自己的 lock 檔記錄。

**安裝統計會送什麼？**
只有語言與套件名稱，不帶身分；`RUPM_NO_TELEMETRY=1` 或 `DO_NOT_TRACK=1` 關閉。

**沒有網路或網站掛了怎麼辦？**
已經有 `rupm.lock` 的專案，還原只需要 git（照 commit 下載），而且同一個 commit 會用 `~/.rupm/cache/git/` 的快取。

**可以自己架 rupm 網站嗎？**
可以。`site/` 是一般的 Wrangler 專案，`rucloud deploy` 或 `wrangler deploy` 都能部署；CLI 設定 `RUPM_REGISTRY=<你的網址>`。

**格式之後會變嗎？**
1.x 期間只增不改，見 [spec.md](spec.md)。
