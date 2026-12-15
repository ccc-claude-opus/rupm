# 怎麼替 rupm 加一種語言

rupm 的語言分兩種：

| 種類 | 說明 | 例子 |
|---|---|---|
| **indexed** | 套件收在 rupm 索引裡（GitHub 上的 repo，用 `rupm publish`、GitHub App 或每小時的監控加入），rupm 決定版本、記在 `rupm.lock` | Veryl、Zig、Verilog |
| **adapter** | 語言已經有自己的套件管理工具，rupm 只轉接搜尋與安裝指令 | Go、Julia |

加一種語言只要在 [`langs/`](../langs) 寫一個描述檔 `<id>.toml`，**不必改 Rust 程式**：

- CLI 編譯時嵌入 `langs/*.toml`；使用者也可以把描述檔放在 `~/.rupm/langs/`（或 `$RUPM_HOME/langs/`），同一個 id 以使用者的為準。
- 網站：執行 `python3 scripts/langs.py` 產生 `site/src/langs.js`，Worker 的語言清單、搜尋、收錄、監控、GitHub App 都會用它。

```mermaid
flowchart LR
  D["langs/veryl.toml"] -->|build.rs 嵌入| CLI["rupm CLI<br/>install / remove / list / new / lock"]
  U["~/.rupm/langs/*.toml"] --> CLI
  D -->|scripts/langs.py| J["site/src/langs.js"]
  J --> W["網站 Worker<br/>搜尋、收錄、監控、GitHub App"]
```

## 欄位

```toml
id = "veryl"                 # 小寫英數字；寫成 veryl:<套件>
label = "Veryl"              # 顯示名稱
aliases = ["vl"]             # 其他寫法
kind = "indexed"             # indexed 或 adapter
category = "hardware"        # 網站語言目錄的類別：proof、systems、web、general、functional、science、hardware
area = "hw"                  # 領域（2.0）：lib 軟體套件（預設）、app 應用、hw 硬體專案、ai AI 模型
manifest = "Veryl.toml"      # 依賴寫在哪個檔案；目前目錄有這個檔案就當成這種專案（可以寫 *.csproj：任何副檔名相符的檔案）
tool = "veryl"               # 用到的工具（rupm langs 會列出）
languages = ["Veryl"]        # GitHub 的 repo 語言（收錄時，沒有 markers 的檔案也可以靠這個認）
markers = ["Veryl.toml"]     # 收錄時用來確認的檔案（預設是 manifest）；{folder} 是 repo 或子資料夾的名稱
exclude_markers = []         # 有這些檔案就不算這種語言
marker_match = []            # marker 檔案的內容：這些正規表示式都要符合（例如 Android 的 applicationId）
marker_reject = []           # 符合任何一個就不算（例如 React 的 "main"、"peerDependencies"：那是函式庫）

[name]                       # 從套件的 manifest 讀出它自己的名稱（多行模式的正規表示式，第一個括號）
pattern = '^\s*name\s*=\s*"([A-Za-z_][\w-]*)"'
```

### `[install]`：怎麼把依賴加進專案

`style` 有三種：

| style | 做法 | 其他欄位 |
|---|---|---|
| `toml` | 在 manifest 的 `[table]` 加一行 `<名稱> = <entry>`，保留原本的排版 | `table`、`entry`、`entry_git`（不在 GitHub 上的套件）、`after`（加完執行，`--no-sync` 時不執行） |
| `command` | 執行指令 | `command`、`command_latest`（沒指定版本時）、`latest`（沒指定版本時 `{version}` 換成什麼）、`remove_command` 或 `remove = "zon"` |
| `vendor` | 把套件下載到資料夾，HDL 之類的檔案列進檔案清單 | `dir`、`filelist`、`files`（副檔名）、`skip_dirs`、`unzip`（下載後解壓資料夾裡的 `.zip` 並刪掉壓縮檔，資料集用；先用 `unzip`，沒有再用 `python3 -m zipfile`） |
| `app` | 應用（2.1）：整個（子）資料夾下載到 `./<名稱>`，不改專案檔；`manifest = ""`；移除時資料夾保留 | `dir`、`setup`（在資料夾裡執行，例如 `["npm", "install"]`）、`hints`（印出的提示，`{dir}`、`{open}`）、`hints_if`（有某個檔案才印，例如 `{ Podfile = "…pod install" }`）、`open`（要開啟的檔案，例如 `["*.xcworkspace", "*.xcodeproj"]`） |

指令與 `entry` 裡可以用：

| 變數 | 值 |
|---|---|
| `{name}` | 依賴的名稱（套件 manifest 裡的名稱；讀不到就用索引名稱的最後一段；adapter 是使用者寫的名稱） |
| `{repo}` | GitHub 的 `owner/repo` |
| `{git}` | git 位址 |
| `{version}`、`{rev}` | 版本（tag 或 Veryl.pub 的版本） |
| `{commit}` | 版本的 commit |
| `{subdir}` | repo 裡的子資料夾 |

`versions` 決定版本從哪裡來：`tag`（預設：最新的穩定版 tag，沒有就用預設分支）或 `veryl-pub`（套件 repo 的 `Veryl.pub`）。

### 其他

```toml
[new]                        # rupm new <id> <名稱>
command = ["veryl", "new", "{name}"]
in_dir = false               # true：先建立資料夾，在裡面執行

[list]                       # rupm list 怎麼列出依賴（預設依 install.style）
pattern = '^\s*(?:require\s+)?([a-z0-9.-]+\.[a-z]{2,}/[\w./-]+)\s+(v[\w.+-]+)'   # 或
table = "deps"

[search]                     # adapter：網站怎麼搜尋（{q}、{limit}；結果的欄位用 {欄位名稱}，可以多層 {a.b}）
url = "https://api.github.com/search/repositories?q={q}+language:Go&sort=stars&per_page={limit}"
items = "items"              # 結果陣列的欄位；空字串表示整個回應就是陣列（RubyGems、Hex）
name = "github.com/{full_name}"
strip_suffix = ".jl"

[search.fields]              # 官方 registry 的欄位對應（沒寫就用 GitHub 搜尋的欄位）
description = "meta.description"   # 欄位路徑
version = "latest_stable_version"
downloads = "downloads.all"
stars = "favers"
url = "https://hex.pm/packages/{name}"   # 含 {…} 的是樣板
homepage = "meta.links.GitHub"
updated = "updated_at"

[watch]                      # indexed：每小時監控 GitHub 的搜尋條件（{since} 換成日期）與最低星數
stars = 1
queries = ["language:Veryl pushed:>={since}", "topic:veryl pushed:>={since}"]
```

### `[setup]`：`rupm setup` 怎麼安裝語言環境

`rupm setup <id>` 會檢查這個語言的工具，缺的用下面的指令安裝（先列出、問過才裝）。沒寫 `[setup]` 的語言不會出現在 `rupm setup`。

```toml
[setup]
check = ["go", "version"]         # 判斷已裝（省略時用 tool --version）
docs = "https://go.dev/dl/"       # 沒有安裝指令時顯示的文件
brew = ["brew", "install", "go"]
apt = ["apt-get", "install", "-y", "golang-go"]    # apt/dnf/pacman 會自動加 sudo
dnf = ["dnf", "install", "-y", "golang"]
pacman = ["pacman", "-S", "--noconfirm", "go"]
winget = ["winget", "install", "GoLang.Go"]
script = "curl -fsSL https://go.dev/dl/example.sh | sh"   # 使用者級安裝（預設免 sudo，auto 優先使用）
upgrade = "go version"            # 搭配 rupm setup --upgrade 更新
sudo = false                      # script 需要 sudo 才設 true（使用者要加 --sudo 才會執行）
```

- 指令都是完整的命令列（第一個是程式）。
- `--manager auto`（預設）先用 `script`（Windows 除外），沒有才用系統套件管理器；也可以指定 `brew`、`apt`、`dnf`、`pacman`、`winget`、`script`。
- 預設不代跑 sudo：需要 root 的指令只印出來，加 `--sudo` 才執行。
- 不指定語言時列出所有語言的狀態；`--dry-run` 只列、`--yes` 不問（要指定語言）。

## 步驟

1. 寫 `langs/<id>.toml`（參考 [veryl.toml](../langs/veryl.toml)、[zig.toml](../langs/zig.toml)、[verilog.toml](../langs/verilog.toml)、[go.toml](../langs/go.toml)）。
2. `cargo build && ./target/debug/rupm langs` 確認讀得到；在一個範例專案試 `rupm install <id>:<套件> --no-sync`、`rupm list`、`rupm remove`。
3. `python3 scripts/langs.py` 更新網站用的 `site/src/langs.js`（CI 會用 `--check` 檢查有沒有忘記）。
4. 在 `tests/cli.rs` 的 `descriptor_languages` 加一段測試（用 `file://` 的 git repo，不連外網）。

只想自己用、不想改 rupm：把描述檔放在 `~/.rupm/langs/`，`kind = "indexed"` 的語言要等網站也有同樣的描述檔才查得到套件；`adapter` 的語言（只執行指令）可以直接用。

## 目前的語言

| id | 種類 | 依賴寫在 | 做法 |
|---|---|---|---|
| `veryl` | indexed | `Veryl.toml` 的 `[dependencies]` | `name = { github = "owner/repo", version = "x.y.z" }`，再 `veryl update`；版本來自 `Veryl.pub` |
| `zig` | indexed | `build.zig.zon` | `zig fetch --save=<名稱> git+<網址>#<commit>`（zig 會算 hash） |
| `verilog` | indexed | `ip/<名稱>/`、`ip/rupm.f` | 下載 IP 核心，`.v` / `.sv` 列進 `ip/rupm.f`，`.vh` / `.svh` 的資料夾加 `+incdir+`；模擬或合成時用 `-f ip/rupm.f` |
| `arduino` | adapter（PlatformIO Registry 的 `framework:arduino`） | 不寫專案檔（`*.ino` 用來判斷專案） | `arduino-cli lib install "<名稱>@<版本>"`，裝到 Arduino 的 libraries 資料夾 |
| `platformio` | adapter（PlatformIO Registry） | `platformio.ini` 的 `lib_deps` | `pio pkg install --library "owner/名稱@版本"` |
| `go` | adapter | `go.mod` | `go get <模組>@<版本>` |
| `julia` | adapter | `Project.toml` | `Pkg.add` |
| `ruby` | adapter（RubyGems） | `Gemfile` | `bundle add` |
| `php` | adapter（Packagist） | `composer.json` | `composer require` |
| `dart` | adapter（pub.dev） | `pubspec.yaml` | `dart pub add`（Flutter 也適用） |
| `csharp` | adapter（NuGet） | `*.csproj` | `dotnet add package` |
| `gleam` | adapter（Hex） | `gleam.toml` | `gleam add`（Hex 上的 Erlang、Elixir 套件也能用） |
| `deno` | adapter（JSR） | `deno.json` | `deno add jsr:…` |
| `r` | adapter（R-universe / CRAN） | `DESCRIPTION` | `install.packages`（裝到 R 的函式庫，不改 DESCRIPTION） |
| `ios` | indexed（應用） | `./<名稱>/` | 下載 Xcode 專案，提示 `open *.xcworkspace`（有 Podfile 時 `pod install`） |
| `android` | indexed（應用） | `./<名稱>/` | 下載 Gradle 專案，提示 `./gradlew assembleDebug` |
| `react` | indexed（應用） | `./<名稱>/` | 下載後 `npm install`，提示 `npm run dev` |
| `vue` | indexed（應用） | `./<名稱>/` | 下載後 `npm install`，提示 `npm run dev`（Vue CLI 是 `npm run serve`） |
| `flutter` | indexed（應用） | `./<名稱>/` | 下載後 `flutter pub get`，提示 `flutter run` |
| `reactnative` | indexed（應用） | `./<名稱>/` | 下載後 `npm install`，提示 `npx expo start` 或 `npx react-native run-android`（有 `ios/Podfile` 時提示 `pod install`） |
| `electron` | indexed（應用） | `./<名稱>/` | 下載後 `npm install`，提示 `npm start` |
| `tauri` | indexed（應用） | `./<名稱>/` | 下載後 `npm install`，提示 `npm run tauri dev` |
| `html` | indexed（應用） | `./<名稱>/` | 純前端，不必建置：提示用瀏覽器開 `index.html` 或 `python3 -m http.server` |

Lean、C/C++、Cloudflare 應用、Rust、npm、pip 還是寫在程式裡：它們有描述檔表達不了的邏輯（Lean toolchain 相容、ConanCenter、應用部署）。
