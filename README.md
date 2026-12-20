# rupm — 多語言套件管理器與搜尋網站

[English](README.en.md) | 繁體中文

> **2.0 起分成四大領域**：軟體套件（`lib`）、應用（`app`）、硬體專案（`hw`）、AI 模型（`ai`）。網站最上面用選單切換；CLI 用 `rupm search … --area app`。各領域的進度見 [路線圖](doc/roadmap.md#2x-規劃四大類)。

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
  src/publish.js              使用者收錄（rupm publish）
  src/hf.js                   AI 模型：轉接 Hugging Face 的 API
  src/watch.js                監控 GitHub、自動加入索引（cron）
  test/api.test.mjs           網站 API 測試
  src/trust.js                搜尋排序、安裝次數、徽章、回報、名稱仿冒檢查
  test/watch.test.mjs         監控的單元測試（node:sqlite 模擬 D1，不連外網）
  test/trust.test.mjs         可信的索引的單元測試
  src/webhook.js              GitHub App 的 webhook
  src/builds.js               建置驗證的結果
  test/webhook.test.mjs       webhook 與建置結果的單元測試
  test/d1.mjs                 測試用的 D1（node:sqlite）
.github/workflows/            ci.yml（每次 push 跑測試）、release.yml（推 v* tag 時編譯各平台執行檔放到 GitHub Release）
data/extra.json               一定要收的 GitHub 套件 / 應用（不管星數、Reservoir 有沒有收錄）
scripts/build_index.py        產生索引
scripts/verify.py             建置驗證（.github/workflows/verify.yml 每週執行）
```

## rupm CLI

```bash
cargo install rupm                                     # 用 cargo 從原始碼編譯
# 最新的開發版：cargo install --git https://github.com/ccc-claude-opus/rupm
# 或在 repo 裡：cargo install --path .
```

```bash
rupm search json                 # 搜全部語言
rupm search ai --in name         # 只搜名稱（--in desc 只搜說明）
rupm search blog --area app      # 搜應用（hw 硬體專案、ai AI 模型、all 全部領域；預設 lib 軟體套件）
rupm search math -e lean         # 只搜 Lean
rupm info lean:mathlib           # 詳細資料與手動安裝的寫法
rupm install mathlib             # 在 Lean 專案裡（看得到 lakefile）不用寫 lean:
rupm install github:ccc-lean/leanai   # 不在索引裡的 GitHub 套件
rupm install cpp:fmt cpp:stb     # fmt 走 conan，stb 走 FetchContent
rupm install rust:serde npm:react pip:requests
rupm search markdown -e npm --unpublished   # GitHub 上還沒發佈到 npm 的套件（--published 只看已發佈的）
rupm install npm:sansolovyov/twinspark-js   # 直接從 GitHub 安裝，釘在目前的 commit（rust:、pip: 一樣）
rupm remove leanai
rupm list                        # 列出目前專案各 manifest 的依賴
```

### 可重現的安裝：rupm.lock

Lean、C/C++ 與 Cloudflare 應用的版本記在專案的 `rupm.lock`（請 commit 進 repo）。cargo、npm、pip 有自己的 lock 檔，rupm 不另外記。

- **預設裝最新的穩定版 tag**（v1.2.3 這類；沒有 tag 才用預設分支），用 `名稱@版本` 指定：`rupm install lean:aesop@v4.20.0`、`cpp:fmt@11.0.2`。
- Lean 的 lakefile 寫 tag，commit 記在 `rupm.lock`（lake 自己的 `lake-manifest.json` 也會固定 commit）。
- C/C++ 的 FetchContent 直接寫 commit：`GIT_TAG <SHA>  # v1.2.3`，上游的 tag 被改掉也不影響。
- 應用記下下載時的 commit 與資料夾。

```bash
rupm install          # 不帶參數：照 rupm.lock 補上 manifest 缺的依賴、下載缺的應用，並提醒跟 lock 不一致的地方
rupm outdated         # 列出有新版的依賴（釘在 tag 上的看有沒有更新的穩定版；跟著分支的看有沒有新 commit）
rupm update           # 全部升級並更新 rupm.lock；rupm update cpp:fmt 只升級一個
rupm tree             # rupm.lock 的依賴，加上 lake 的間接依賴
rupm doctor           # 檢查 git、elan、lake、cmake、conan、node、rucloud… 有沒有裝，缺的給安裝方式
rupm clean            # 列出各種快取（Lean toolchain、elan 暫存、cargo / npm / pip、rupm 下載快取），問過才刪
rupm clean lean npm   # 只清指定語言；--dry-run 只列、--yes 不問（不指定語言就問要清哪幾種）
rupm setup            # 列出語言環境（elan、rustup、node、python、cmake、conan…）的狀態，問要裝哪些
rupm setup lean rust  # 只裝指定語言；預設用免 sudo 的官方 script，--sudo 才代跑系統安裝
                      # --dry-run 只列指令、--yes 不問、--upgrade 已裝的也更新
```

### Lean 版本相容

Lean 的依賴通常要跟專案用同一個 toolchain 才編得過。專案有 `lean-toolchain` 時，`rupm install` 會讀每個版本（tag）的 `lean-toolchain`，挑出相容的：

- 有 toolchain 相同的版本：裝其中最新的（Lean 生態常用 toolchain 當 tag，例如 mathlib 的 `v4.20.0`，會先看同名的 tag）。
- 沒有相同的：改用 toolchain 比專案舊的最新版，並提醒「多半能用但不保證」。
- 全都比專案新：不安裝，說明最新版要哪個 toolchain、可以怎麼做（換 `lean-toolchain`，或 `名稱@版本` 硬裝）。
- 新依賴的 `lake-manifest.json` 裡的共同依賴（mathlib、batteries…）跟專案的版本不同時提醒。
- `rupm outdated` / `rupm update` 只建議相容的版本；有更新但不相容的會說明要哪個 toolchain。
- Reservoir 的套件（`scope`）也會加上 `rev`（例如 `rev = "v4.20.0"`），不再交給 lake 自己挑。

```bash
rupm new lean myproj                     # 用本機已經裝的 Lean 版本建立專案（--toolchain v4.20.0 指定、--toolchain latest 用最新的正式版）
cd myproj && rupm install lean:batteries # → batteries @ v4.x（跟 lean-toolchain 相同）
```

網站的 Lean 套件頁也列出各版本用的 toolchain（`GET /api/lean/versions/<名稱>`）。

### 盡量用本機的 Lean 版本

每個 Lean 專案都用 `lean-toolchain` 釘一個版本；本機沒有那個版本時，在專案裡執行 `lake`（甚至 `elan show`）就會先下載 1～2 GB。rupm 盡量沿用本機已經裝好的版本：

- `rupm new lean` 預設用本機的預設版本（elan 的 `stable` 解析成本機裝好的最新正式版），不連網查最新版。
- `rupm install`、`rupm remove`、`rupm sync` 執行 `lake` 前，專案釘的版本本機沒有就先提醒；在終端機上會問要不要下載（預設不下載）。
- `rupm lean use-local`：專案改用本機的預設版本。預設用 `elan override set`，只在這台電腦生效，`lean-toolchain` 不變，適合別人的專案；`--write` 直接改寫 `lean-toolchain`，適合自己的專案；`--unset` 還原。
- 換版本時一併檢查 lakefile 的每個依賴（2.12）：釘在 tag 上的（例如 mathlib 的 `rev = "v4.36.0"`），找跟本機版本相容的 tag（mathlib 有 `v4.37.0`）。預設只列出建議；`--write` 會連 lakefile 的依賴版本與 `rupm.lock` 一起改，再執行 `lake update`（`--no-sync` 不執行）。跟著分支的依賴交給 `lake update`。
- 設了 override 之後，`rupm install`、`rupm update`、`rupm outdated` 也照本機版本挑相容的依賴。
- `rupm install lean:<套件> --bin` 見下一節。
- rupm 判斷版本時只看 `~/.elan` 的資料夾與 `settings.toml`，不在專案裡執行 elan，所以查詢本身不會觸發下載。

```bash
cd minimath                # lean-toolchain 釘 v4.36.0，本機只有 v4.37.0；lakefile 的 mathlib 是 v4.36.0
rupm lean use-local        # → elan override set leanprover/lean4:v4.37.0；列出 mathlib：v4.36.0 → v4.37.0
rupm lean use-local --write  # 改 lean-toolchain 與 mathlib 的版本，接著 lake update mathlib
lake build                 # 用 v4.37.0，不下載
```

還是編不過（例如依賴沒有相容的版本）就 `rupm lean use-local --unset`，再 `elan toolchain install <版本>`。

### 把 Lean 套件裝成執行檔（`--bin`）

Lean 沒有 `cargo install`；rupm 補上：`--bin` 會 clone 原始碼，建置 lakefile 裡的 `lean_exe`，再把執行檔裝進 `~/.local/bin`（`--to` 換資料夾，`--bin <名稱>` 只裝那一個）。不需要目前的專案；套件釘的 `lean-toolchain` 本機沒有時，rupm 會把**快取副本**裡的 `lean-toolchain` 移開，用本機現有的預設 toolchain 編譯與執行，不為了建置下載幾 GB 的指定版本（本機有釘的版本時照釘的編；編不過會還原檔案並說明怎麼用 `elan toolchain install` 手動裝）。

```bash
rupm install lean:<套件> --bin          # 裝到 ~/.local/bin
rupm install lean:<套件> --bin --to ~/.cargo/bin
rupm install lean:leanai --bin clidemo       # 只裝 clidemo（leanai 有很多執行檔，有些要另外建置原生後端）
rupm install lean:leanai --bin leanrepl,colabkernel,colabapp   # 一次裝多個（也可以重複 --bin）
rupm remove lean:<套件> --bin           # 刪掉執行檔（原始碼快取也一起清）
```

只有定義 `lean_exe`（`lakefile.toml` 的 `[[lean_exe]]`、`lakefile.lean` 的 `lean_exe`）的套件才有執行檔，純函式庫會直接說明。原始碼放在 `$RUPM_HOME/lean-src/`，同一個 commit 不重複 clone；`rupm list` / `rupm tree` 會列出裝過的執行檔，`rupm install`（照 lock）發現檔案不見了會重新建置。

### 把 Rust 套件裝成執行檔（`--bin`，2.17）

`rupm install rust:<owner/repo>` 是把套件加進目前專案的依賴；加 `--bin` 改成裝執行檔：解析 repo 目前 commit，跑 `cargo install --git <repo> --rev <commit> <套件> --force`，裝進 `~/.cargo/bin`（`--to <資料夾>` 改裝到 `<資料夾>/bin`）。

```bash
rupm install rust:ccc-claude-opus/rubook --bin
```


### 把 Lean 套件註冊成全域函式庫（`--lib`）

`--bin` 裝執行檔；`--lib` 建置後註冊到全域註冊表 `~/.rupm/lean-registry.toml`，任何工具可用 `rupm lean-path <模組...>` 查 LEAN_PATH，在任何目錄 import，不必指定專案 root（設計見 `doc/lean-global-lib.md`）：

```bash
rupm install lean:leanai --lib     # clone + lake build + 註冊全部 lean_lib
rupm list --lib                    # 列出全域註冊模組
rupm lean-path RStat RPlot         # 輸出合併 LEAN_PATH
rupm remove lean:leanai --lib      # 解除註冊
rupm lean-register ~/project/leanai RStat,RPlot  # 本機專案直接註冊（不經 GitHub）
```

leanbook 會自動查註冊表，所以 `rupm install lean:leanai --lib` 一次之後，任何目錄 `leanbook --file prob-stat.ipynb` 都能直接 `import RStat`。

### 跨語言專案：rupm.toml 與 rupm sync

一份 `rupm.toml` 宣告各語言的依賴，`rupm sync` 一次裝好（格式見 [doc/rupm-toml.md](doc/rupm-toml.md)）：

```toml
[lean]
batteries = "*"

[cpp]
cjson = { github = "DaveGamble/cJSON", version = "^1.7" }

[npm]
hono = "^4"
```

```bash
rupm sync                                        # 先照 rupm.lock 補齊，再裝 rupm.toml 裡還沒裝的
rupm new lean-c hello-ffi                        # 範本：Lean 呼叫 C（FFI），C 函式庫由 rupm 取得
cd hello-ffi && rupm sync && lake build && .lake/build/bin/hello-ffi
```

- `rupm init` 從目前資料夾已有的 manifest（lakefile、`Cargo.toml`、`package.json`、`requirements.txt`、`conanfile.txt` 等）與 `rupm.lock` 產生 `rupm.toml`，舊專案也能直接開始用 `rupm sync`（2.15）。
- CI 用 `rupm sync --frozen`：只照 `rupm.lock` 裝，不解析新版本；`rupm.toml` 有、lock 沒有的依賴，或專案跟 lock 不一致，就失敗（2.15）。

### 執行：rupm run（2.13）

跟 `uv run`、`npm run`、`cargo run` 一樣，在專案的環境裡執行：

```bash
rupm run                       # 列出可以執行的；沒有 [scripts] 又只有一個 lean_exe 時直接執行它
rupm run test                  # rupm.toml 的 [scripts]
rupm run gpt --steps 5         # lakefile 的 lean_exe → lake exe gpt --steps 5
rupm run dev                   # package.json 的 scripts → npm run dev
rupm run hello.lean a b        # 單一檔案：.lean（有 lakefile 用 lake env lean --run）、.py、.js、.ts（tsx）、.sh
rupm run pytest -q             # 其他指令：PATH 加上 node_modules/.bin、.venv/bin、.lake/build/bin
```

```toml
# rupm.toml
[lean]
batteries = "*"

[scripts]
test = "lake build && lake test"
fmt = "./format.sh"
```

- 名稱依序找：`[scripts]` → `lean_exe` → `package.json` 的 scripts → 檔案 → 指令。名稱後面的參數原樣交給程式；`[scripts]` 的指令會把它們接在後面。
- `rupm.toml` 或 `rupm.lock` 在上次 sync 之後改過，先 `rupm sync`（記號放在 rupm 自己的資料夾，不在專案裡留檔案）；`rupm run --no-sync <名稱>` 不 sync。rupm 的選項要放在名稱前面。
- 結束碼照程式的，可以直接用在 CI。
- 跟模型對話改名 `rupm chat`；`rupm run hf:…` 還是可以用，會提醒改用 `rupm chat`。

### 不安裝直接執行：rupm x（2.14）

像 `uvx`、`npx`：執行套件裡的程式，不改專案、不寫 `rupm.lock`、不裝進 `PATH`。

```bash
rupm x lean:leanai leanrepl         # Lean：clone 到快取、只建置 leanrepl（建置過就直接用），再執行
rupm x npm:cowsay@1.6.0 hello       # npx --yes cowsay@1.6.0 hello
rupm x pip:ruff check .             # 有 uvx 就用 uvx，沒有就用快取的 venv（$RUPM_HOME/x/pip/）
rupm x rust:ripgrep rg foo          # cargo install 到 $RUPM_HOME/x/rust/（裝過就直接用）
rupm x --bin cowthink npm:cowsay hm # 套件有多個程式時用 --bin 指定（放在套件前面）
```

- 套件有好幾個程式時，挑法：`--bin` 指定的 → 套件後面第一個參數剛好是程式名稱 → 只有一個 → 跟套件同名的；都不是就列出全部讓你選。
- Lean 的 toolchain 照 2.11 的規則，盡量用本機已經裝的版本。結束碼照程式的。

### Veryl、Zig、Verilog、Arduino、PlatformIO、Go、Julia、Ruby、PHP、Dart、C#、Gleam、Deno、R（語言描述檔）

這些語言由 [`langs/`](langs) 的描述檔定義，加一種語言不必改程式，見 [doc/add-language.md](doc/add-language.md)。有 `[setup]` 的語言可以用 `rupm setup <id>` 安裝工具。

```bash
rupm langs                                       # 列出支援的語言
rupm install github:veryl-lang/sample            # Veryl：寫進 Veryl.toml 的 [dependencies]，再 veryl update
rupm install zig:<套件>                          # Zig：zig fetch --save（寫進 build.zig.zon）
rupm install verilog:<IP>                        # Verilog / SystemVerilog：下載到 ip/<名稱>，HDL 檔案列進 ip/rupm.f
rupm search http -e go                           # Go、Julia：轉接 GitHub 搜尋
rupm install go:github.com/gin-gonic/gin         # go get
rupm install julia:DataFrames                    # Pkg.add
rupm install ruby:rails                          # bundle add（RubyGems）
rupm install php:monolog/monolog                 # composer require（Packagist）
rupm install dart:http                           # dart pub add（pub.dev，Flutter 也適用）
rupm install csharp:Newtonsoft.Json              # dotnet add package（NuGet）
rupm install gleam:lustre                        # gleam add（Hex）
rupm install deno:@std/path                      # deno add jsr:…（JSR）
rupm install r:jsonlite                          # install.packages（R-universe / CRAN）
rupm search dht --area hw                        # 硬體類：Arduino、PlatformIO 的函式庫與 Verilog、Veryl 一起搜
rupm install "arduino:DHT sensor library"        # arduino-cli lib install（裝到 Arduino 的 libraries，所有 sketch 共用）
rupm install "pio:adafruit/DHT sensor library@^1.4.7"   # pio pkg install --library（寫進 platformio.ini 的 lib_deps）
```

Arduino 沒有搜尋 API（只有一個很大的 `library_index.json`），所以 Arduino 的函式庫用 PlatformIO Registry 裡 `framework:arduino` 的函式庫來搜尋，名稱跟 Arduino Library Manager 一樣。

### iOS、Android、React、Vue、純前端、Flutter、React Native、Electron、Tauri 應用（2.1、2.4）

```bash
rupm search tools --area app                     # 搜尋全部應用（Cloudflare、React、Vue、HTML、iOS、Android）
rupm install react:omni-tools                    # 下載到 ./omni-tools，執行 npm install，印出怎麼啟動（npm run dev）
rupm install ios:bark                            # 下載到 ./bark，告訴你用 Xcode 開哪個檔（有 Podfile 時提示 pod install）
rupm install android:nowinandroid                # 下載到 ./nowinandroid，提示 ./gradlew assembleDebug 或用 Android Studio 開啟
rupm install vue:vue-element-admin               # 下載、npm install，提示 npm run dev
rupm install html:2048                           # 純前端：下載後直接用瀏覽器開 index.html（或 python3 -m http.server）
rupm install flutter:fluffychat                  # Flutter：flutter pub get，提示 flutter run
rupm install reactnative:lx-music-mobile         # React Native：npm install，提示 npx expo start 或 npx react-native run-android
rupm install electron:picgo                      # Electron 桌面應用：npm install，提示 npm start
rupm install tauri:clash-verge-rev               # Tauri 桌面應用：npm install，提示 npm run tauri dev（需要 Rust）
rupm list                                        # 已下載的應用、版本、資料夾
rupm remove ios:bark                             # 只從 rupm.lock 移除；資料夾保留（裡面可能有你的修改）
```

收錄的條件（`rupm publish` 與每小時的 GitHub 監控都用同一套判斷）：

| 應用 | 要有的檔案 | 內容 |
|---|---|---|
| iOS | `<資料夾名稱>.xcodeproj/project.pbxproj`、`Podfile` 或 `project.yml` | `SDKROOT = iphoneos`、`platform :ios`（macOS 應用不算） |
| Android | `app/build.gradle.kts` 或 `app/build.gradle` | `com.android.application`、`libs.plugins.android.application` 或 `applicationId`（函式庫模組不算） |
| React | `package.json` | 依賴 `react-dom` 與建置工具（Vite、Next.js、react-scripts…）；有 `main`、`exports`、`peerDependencies` 的是函式庫，不算 |
| Vue | `package.json` | 依賴 `vue` 與建置工具（Vite、Vue CLI、Nuxt、Quasar）；函式庫不算 |
| 純前端（`html`） | `index.html` | 有 `<script>`；有 `package.json`（要建置）或 wrangler 設定的不算 |
| Flutter | `lib/main.dart` | 呼叫 `runApp`（套件只有 `example/lib/main.dart`，不算） |
| React Native | `app.json`、`app.config.ts` 或 `app.config.js` | 有 `expo` 或 `displayName` |
| Electron | `package.json` | 依賴 `electron`，有 `main` 或打包工具（electron-builder、Electron Forge、electron-vite）；有 `types`、`peerDependencies` 的是函式庫 |
| Tauri | `src-tauri/tauri.conf.json`（或 `.json5`、`Tauri.toml`） | 有就算；這種專案不會再算成 React 或 Vue |

### AI 模型：Hugging Face（2.2）

```bash
rupm search qwen --area ai                       # 搜尋 Hugging Face 的模型（依下載數）
rupm search whisper --task automatic-speech-recognition   # 只看某個任務（--task 會自動搜 AI 模型）
rupm info hf:Qwen/Qwen3-0.6B                     # 任務、函式庫、參數量、大小、授權、是否要申請
rupm install hf:Qwen/Qwen3-0.6B                  # hf download 到 Hugging Face 的共用快取，rupm.lock 記下 commit
rupm install hf:Qwen/Qwen3-0.6B --to models/qwen # 改放進專案的資料夾
rupm install hf:Qwen/Qwen3-0.6B@<commit 或分支>  # 指定版本
rupm install                                     # 別人 clone 專案後，照 rupm.lock 下載同一個 commit
rupm outdated / rupm update hf:Qwen/Qwen3-0.6B   # 跟著分支（預設 main）的模型有新 commit 就重新下載
rupm remove hf:Qwen/Qwen3-0.6B                   # 只從 rupm.lock 移除；模型檔留著（hf cache delete 清快取）
```

- 模型不放進 rupm 索引：搜尋、熱門（Hugging Face 的 trending）與模型頁都直接查 Hugging Face。
- 下載交給官方的 `hf`（`pip install -U huggingface_hub`）。要申請才能用的模型（例如 Llama），先在 Hugging Face 網站申請，再 `hf auth login`；rupm 不經手你的 token。
- 網站的 AI 模型首頁有任務選單（文字生成、文字生成圖片、語音辨識……），搜尋與熱門清單都照它過濾。

#### 本機執行模型：llama.cpp（2.5）

```bash
rupm install hf:Qwen/Qwen3-0.6B-GGUF             # GGUF 模型只下載一個量化版本（預設 Q4_K_M；--quant Q8_0 指定），記在 rupm.lock
rupm serve hf:Qwen/Qwen3-0.6B-GGUF               # llama-server：OpenAI 相容的 API，http://127.0.0.1:8080/v1（--port 改埠號）
rupm chat hf:Qwen/Qwen3-0.6B-GGUF "用一句話介紹台灣"  # llama-cli：有提示詞就只回答一次，沒有就進入對話
rupm serve hf:Qwen/Qwen3-0.6B                    # 沒有 GGUF 檔的模型會自動改用 <名稱>-GGUF
rupm serve -- -c 8192 -ngl 99                    # -- 之後的參數原樣交給 llama.cpp；rupm.lock 只有一個 GGUF 模型時可以不寫模型
```

- rupm 預設帶 `-c 4096`（context 長度）。llama.cpp 自己的預設是模型的上限（Qwen3 是 40960），KV cache 要好幾 GB，記憶體小的電腦會被拖垮；要更長就在 `--` 後面寫 `-c 16384`。
- 需要先安裝 llama.cpp：`brew install llama.cpp`，或從 [llama.cpp 的 releases](https://github.com/ggml-org/llama.cpp/releases) 下載。
- 跟 Ollama 一樣，可以用任何 OpenAI 的 SDK 呼叫（`base_url="http://127.0.0.1:8080/v1"`，模型名稱就是 `Qwen/Qwen3-0.6B-GGUF`）；版本與檔案記在 `rupm.lock`，團隊裡每個人跑的是同一個模型檔。
- 網站的任務選單有「可在本機執行（GGUF）」；模型頁列出每個量化版本的大小。
- 下載用的是 Hugging Face 的 `hf`。如果卡在 0 位元組，或連不上 `cdn.hf.co`（Xet 儲存），設 `HF_HUB_DISABLE_XET=1` 再裝一次。

#### 資料集（2.5）

```bash
rupm search squad -e dataset                     # 搜尋 Hugging Face 的資料集
rupm install dataset:rajpurkar/squad             # hf download --repo-type dataset，rupm.lock 記下 commit（--to data/squad 放進專案）
rupm install https://huggingface.co/datasets/rajpurkar/squad   # 也可以貼網址
```

### Cloudflare 應用（Cloudflare Workers / rucloud）

```bash
rupm search blog --area app                      # 搜尋應用
rupm info app:friendbook                         # 用到哪些綁定（D1、KV…）、在哪個資料夾
rupm install app:friendbook                      # 下載到 ./friendbook，再 rucloud deploy
rupm install https://github.com/ccc-claude-opus/rucloud/tree/main/apps/map   # 不在索引裡也行
rupm install app:cloudflare/templates/d1-template --to mysite --app mysite
rupm install app:friendbook --wrangler           # 改部署到 Cloudflare（npx wrangler deploy）
rupm install app:friendbook --no-sync            # 只下載；之後 cd friendbook && rucloud dev .
rupm remove app:friendbook [--purge]             # rucloud delete（--purge 連 D1、KV… 一起刪）
rupm list                                        # 已安裝的應用、版本、資料夾、部署名稱
rupm outdated                                    # 上游有沒有新版
rupm update app:friendbook                       # 下載新版、重新部署；D1、KV、R2 的資料保留
```

安裝時會自動準備資源，不需要手動設定：

- **D1**：rucloud 部署時自動套用 `migrations/`；應用只有 `schema.sql`（或 `db/schema.sql`、`sql/schema.sql`）時，rupm 把它轉成 `migrations/0001_schema.sql`。migrations 會記錄套用過哪些，升級時只套用新的。KV、R2 在 rucloud 上第一次使用時自動建立。
- **Secrets**：讀 `.dev.vars.example`（或 `.sample`、`.template`、`.env.example`）列出的名稱，還沒設定的就在終端機逐一詢問（按 Enter 略過）；不在終端機時用環境變數 `RUPM_SECRET_<名稱>`，都沒有就印出設定指令。已經設定過的不會再問。
- **升級**：`rupm update app:<名稱>` 下載新版取代資料夾，保留 `.dev.vars`、`node_modules`、本機資料（`.rucloud`、`.wrangler`），舊版放在 `.rupm-backup/`。
- **Cloudflare（`--wrangler`）**：secrets 用 `wrangler secret put` 設定；D1、KV 的建立交給 wrangler（新版 wrangler 部署時會自動建立沒有 id 的資源），migrations 請用 `npx wrangler d1 migrations apply <資料庫> --remote`。

網站的應用頁會顯示 README 裡的第一張截圖與線上示範網址（homepage）。

- 應用的寫法：索引名稱（`app:friendbook`）、`app:owner/repo/子資料夾`、或 GitHub 網址 `https://github.com/owner/repo/tree/分支/子資料夾`（網址有子資料夾時不必寫 `app:`）。
- 部署到哪台 rucloud：`--admin <網址>` 或環境變數 `RUCLOUD_ADMIN`（預設 `http://127.0.0.1:8799`），token 用 `RUCLOUD_ADMIN_TOKEN`（rucloud 自己讀）。遠端主機的管理埠通常只聽 127.0.0.1，先開 SSH 通道：`ssh -N -L 8799:127.0.0.1:8799 主機`。
- `--app` 改部署用的名稱（預設用套件名稱），`--to` 改下載的資料夾。資料夾已經存在而且是 Cloudflare 應用，就直接用它重新部署。

### Docker Compose 專案與單一 image（2.18–2.21）

```bash
rupm install docker:<名稱>                       # 索引裡的 compose 專案：下載到 ./<名稱>，compose up -d --build
rupm install docker:owner/repo[/子資料夾]        # 不在索引裡的 GitHub 專案（@分支或 commit 指定版本）
rupm install docker:image:nginx@1.27 --port 8080:80 --volume webdata:/usr/share/nginx/html --env TZ=Asia/Taipei  # 單一 image：pull + run -d（--app 換容器名稱、--port/--volume/--env 可重複、--no-sync 只 pull）
rupm install docker:<名稱> --no-sync             # 只下載，不啟動
rupm docker up|down|ps|logs|restart|pull|exec|inspect [名稱]  # 生命週期（不給名稱就用目前目錄的 compose 專案）
rupm update docker:<名稱>                        # 下載新版、重新 up；volume 資料保留
rupm remove docker:<名稱> [--purge]              # compose down；--purge 連 volume 與資料夾一起刪
rupm publish docker                              # 收錄自己的 compose 專案到索引
rupm search <關鍵字> -e docker                   # 搜尋索引裡的 docker 專案
```

- 專案要有 `compose.yaml` / `docker-compose.yml`（`docker-compose.vm.yml` 這種變體檔名也認，執行時自動加 `-f`）；只有 `Dockerfile` 會產生一份最小的 `compose.yaml`（build: .，port / volume 自己補）。
- 引擎依序找 `docker compose`、`docker-compose`、`podman compose`、`podman-compose`；compose 的 project name 固定用套件名稱。
- `.env.example` 列出的變數比照 Cloudflare 應用逐一詢問（或 `RUPM_SECRET_<名稱>`），寫進專案的 `.env`，不覆蓋已有的。
- 版本與 commit 記在 `rupm.lock`；`rupm list` 會顯示容器執行狀態。設計見 [doc/docker.md](doc/docker.md)。
- 疊在別的 compose 檔上的 overlay（service 沒有 image 也沒有 build）不能獨立啟動，rupm 會先說明；Docker daemon 沒在跑也會先提示（2.18.1）。
- 混合型專案可在 `rupm.toml` 加 `[docker]` 段宣告 compose 依賴，`rupm sync` 一併下載並 `up -d`（2.19，格式見 [doc/rupm-toml.md](doc/rupm-toml.md)）。
- 單一 image（2.20）：`docker:image:<image>[@tag]` pull 後 `run -d --restart unless-stopped`；生命週期（up/down/ps/logs/restart/pull）、`update`（pull 重建）、`remove`（`--purge` 連 image 刪）都走容器指令，`--port`/`--volume`/`--env` 記在 `rupm.lock`，重建時沿用。`rupm.toml` 的 `[docker]` 也可寫 image：`cache = { image = "redis@7", ports = ["6379:6379"], volumes = ["cachedata:/data"], envs = ["TZ=Asia/Taipei"] }`，`rupm sync` 一併 pull+run，`rupm init` 會從 lock 還原。密碼不要寫值：`--env PASSWORD` 或 `envs = ["PASSWORD"]` 只給名稱，值從目前環境帶入（lock 只記名稱）。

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

已經放在 GitHub 上的 Lean、C/C++、Cloudflare 應用或 Docker Compose 專案，可以登記進 rupm 的索引；**程式碼還是在 GitHub**，rupm 只記錄位置與說明。

```bash
rupm login                      # 有 gh 就用 gh auth token；沒有的話貼上 GitHub personal access token
cd my-lean-lib                  # 在 repo 裡，或它的子資料夾（例如 apps/blog）
rupm publish                    # 依 lakefile / CMakeLists.txt / wrangler / compose 設定判斷 lean、cpp、app、docker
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
| `GET /api/ecosystems?area=` | 支援的語言，每個都帶 `area`（領域）；`area=lib\|app\|hw\|ai` 只列一個領域 |
| `GET /api/search?q=&eco=all\|lean\|cpp\|rust\|npm\|pip\|app&limit=20&in=all\|name\|desc&area=lib\|app\|hw\|ai\|all` | 搜尋，每個語言一組結果；`eco=all` 只搜 `area` 指定的領域（沒寫等於 `all`，跟 1.x 一樣）；`in` 是範圍：`all` 名稱與說明（預設）、`name` 只搜名稱（套件名稱、repo 名稱）、`desc` 只搜說明（說明、topics）；PyPI 沒有搜尋 API，只查完全同名的套件 |
| `GET /api/search?…&src=all\|published\|unpublished` | Rust、npm、Python 的來源（2.6）：`published` 官方 registry、`unpublished` GitHub 上還沒發佈的（`name` 是 `owner/repo`，帶 `unpublished: true` 和 `package`）、`all` 兩者；指定 `eco` 時預設 `all`，`eco=all` 時預設 `published`。GitHub 搜尋失敗時該組帶 `github_error` |
| `GET /api/top?eco=lean\|cpp\|app` | rupm 索引的全部套件（依星數）；`eco=hf&task=` 是 Hugging Face 的熱門模型 |
| `GET /api/tasks` | AI 模型的任務（Hugging Face 的 `pipeline_tag`）；`/api/search` 加 `task=` 只搜那個任務的模型 |
| `POST /api/publish` | 收錄：body `{eco, repo, path?, branch?, name? \| github: true}`，`Authorization: Bearer <GitHub token>`；名稱重複回 409（帶 `suggestion`） |
| `DELETE /api/publish/<eco>/<name>` | 移除自己收錄的套件（收錄者或對 repo 有 push 權限的人） |
| `GET /api/whoami` | token 對應的 GitHub 帳號與他收錄的套件 |
| `GET /api/trending?eco=&limit=` | 近 30 天 rupm 安裝次數最多的套件（同分看星數） |
| `GET /api/new?eco=&limit=` | 最近收錄（publish）或監控自動加入的套件 |
| `POST /api/stats/install` | CLI 安裝成功後回報 `{eco, name}`（匿名；同一個 IP 同一天同一個套件只算一次，IP 只存雜湊、兩天後刪除） |
| `POST /api/report` | 回報問題套件 `{eco, name, reason}`；3 個不同的人回報就暫時隱藏 |
| `GET /api/reports`、`DELETE /api/report/<eco>/<name>` | 管理者看回報、清除回報（`Authorization: Bearer <ADMIN_TOKEN>`，ADMIN_TOKEN 是 Worker 的 secret） |
| `POST /api/github/webhook` | rupm GitHub App 的 webhook：安裝即收錄、push / release / tag 即更新（見 [doc/github-app.md](doc/github-app.md)） |
| `POST /api/builds`、`GET /api/builds?eco=&name=` | 建置驗證的結果（`scripts/verify.py` 用 `VERIFY_TOKEN` 送來） |
| `GET /badge/<eco>/<名稱>.svg` | README 用的徽章（套件名稱與 rupm 安裝次數） |
| `GET /api/lean/versions/<名稱>` | Lean 套件各版本（tag，最多 15 個）的 `lean-toolchain` 與預設分支的 toolchain（快取一天） |
| `GET /api/watch` | 監控 GitHub 的狀態：各語言最近一輪的結果、自動加入的套件數與最近 50 個 |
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

## 可信的索引

- **搜尋排序**：關鍵字拆成詞，每個詞都要出現在名稱、repo、topics 或說明裡；名稱完全相符的最前面，其次是名稱開頭、名稱包含、topics、repo、說明，再加上星數、近 30 天 rupm 安裝次數與最近一年有沒有更新。
- **安裝次數**：`rupm install` 成功後送 `POST /api/stats/install`（只有語言與套件名稱），網站顯示總數與近 30 天、首頁有「熱門」與「新上架」。設 `RUPM_NO_TELEMETRY=1` 或 `DO_NOT_TRACK=1` 就不送。
- **徽章**：套件頁有 README 用的 Markdown，例如 `[![rupm](https://rupm.rucloud.cc/badge/lean/leanai.svg)](https://rupm.rucloud.cc/#pkg=lean%2Fleanai)`。
- **名稱仿冒**：`rupm publish` 或監控自動加入時，名稱跟熱門套件（★ ≥ 100）只差一個字、或只差大小寫與 `-` `_` `.`，就不給用（收錄時回 409，可以改用 `--github`；監控改用 `owner/repo`）。
- **回報**：套件頁的「回報」按鈕；3 個不同的人回報就暫時從搜尋與熱門隱藏，套件頁顯示警告，等管理者確認（`DELETE /api/report/...`）。
- **授權**：沒有標示授權的套件在套件頁標示「使用前請確認」。
- **漏洞**：`rupm audit` 用 [OSV.dev](https://osv.dev) 檢查 `Cargo.lock`、`package-lock.json`、`requirements.txt`（固定版本的）、`rupm.lock`（conan 的 reference，以及 git 依賴的 commit），有漏洞時結束碼不是 0，可以放進 CI。

## GitHub App 與建置驗證

- **GitHub App**：維護者把 [rupm App](https://github.com/apps/rupm-index) 安裝到 repo，就自動收錄（安裝本身證明了維護者身分）；之後每次 push 到預設分支、發 release、建 tag，索引立刻更新。設定方式見 [doc/github-app.md](doc/github-app.md)。每小時的監控（下一節）變成補充，用來找還沒安裝 App 的專案。
- **建置驗證**：`.github/workflows/verify.yml` 每週日用 `scripts/verify.py` 實際建置各語言前 15 名的最新穩定版（Lean：`lake build`；C/C++：`cmake` 建置；應用：`npm install`、`npm run build`、`wrangler deploy --dry-run`），結果送到網站。套件頁顯示「建置通過 / 失敗」與紀錄，搜尋排序也會算進去。

```bash
python3 scripts/verify.py --eco cpp --only fmt,stb      # 本機試跑，只印結果
RUPM_VERIFY_TOKEN=... python3 scripts/verify.py --eco lean --top 15 --post
```

## 監控 GitHub、自動加入索引

除了上面手動產生的索引，網站本身每小時（`wrangler.jsonc` 的 `triggers.crons`）會搜尋 GitHub 上最近有更新的專案，確認結構後自動加入索引（`src/watch.js`）。三種語言輪流，每種每 3 小時一次：

| 語言 | GitHub 搜尋 | 星數 | 加入的條件 |
|---|---|---|---|
| Lean | `language:Lean` | ≥ 3 | 根目錄有 `lakefile.toml` / `lakefile.lean`（名稱取 lakefile 的 package 名稱） |
| C/C++ | `topic:cpp-library`、`topic:header-only`、`topic:c-library` | ≥ 30 | 根目錄有 `CMakeLists.txt`，名稱或說明不像教學 / 清單（用 CMake FetchContent 安裝） |
| Cloudflare 應用 | `topic:cloudflare-workers`、`topic:cloudflare-worker`、`topic:rucloud` | ≥ 2 | 根目錄有 `wrangler.jsonc` / `.json` / `.toml` |

都只看最近 30 天有 push、不是 fork、沒有封存的 repo。

- 每輪最多檢查 10 個新的 repo（星數多的先），一輪的對外請求不超過 Cloudflare 免費方案的 50 個；沒輪到的下一輪再看。
- 檢查過的記在 D1 的 `watch_seen`，不合格的 30 天後才再檢查；已經自動加入的，之後再搜到會更新星數與說明。
- 預設名稱已經被用了，就用 `owner/repo` 當名稱。之後 `build_index.py` 產生的索引也收了同一個 repo，就以索引為準。
- 網站上這些套件標著「自動發現」。專案維護者可以 `rupm publish` 接手（改名稱、改說明，變成使用者收錄），或 `rupm unpublish` 移除（之後不會再自動加入）。

設定（`wrangler.jsonc` 的 `vars`，或 secrets）：

| 名稱 | 預設 | 說明 |
|---|---|---|
| `GITHUB_TOKEN` | 無 | GitHub token（secret）。沒有也能跑，但搜尋 API 每分鐘只有 10 次 |
| `WATCH` | | 設成 `off` 停用 |
| `WATCH_MAX` | 10 | 每輪最多檢查幾個新 repo |
| `WATCH_DAYS` | 30 | 只看最近幾天有 push 的 repo |
| `WATCH_RECHECK_DAYS` | 30 | 不合格的 repo 幾天後再檢查 |

本機手動跑一輪：`rucloud dev` 時 `curl 'localhost:8787/__scheduled?cron=23+*+*+*+*'`（`npx wrangler dev --test-scheduled` 也一樣），再看 `GET /api/watch`。

## 本機開發與測試

```bash
cd site && rucloud dev . --d1-init DB=schema.sql   # http://localhost:8787（或 npx wrangler dev）
cd site && node --test test/*.test.mjs             # API 測試（RUPM_URL 預設 http://localhost:8787）與監控的單元測試
cd site && node --test test/watch.test.mjs         # 只跑監控的單元測試（不用開網站、不連外網）
cd site && RUPM_TEST_TOKEN=$(gh auth token) node --test test/*.test.mjs   # 加上收錄的測試（在 rupm repo 的 site/ 收錄再刪掉）
cargo test                                         # CLI 測試（假的索引網站、本機 git repo、假的 rucloud，不連外網）
```

## 網站的介面語言

網站有八種介面語言（頁首的選單切換）：繁中、简中、English、Français、Deutsch、Español、日本語、한국어。字典在 `site/public/i18n/`，改了 `app.js` 的文字後執行 `python3 scripts/i18n.py` 看哪些要補翻譯；加新語言只要加一個字典檔，並加進 `public/i18n.js` 的 `LANGS`。

CLI 的訊息有繁中、简中、English（2.7）：`RUPM_LANG=en`，沒設就看 `LC_ALL`、`LANG`（`zh_TW` 繁中、`zh_CN` 简中，其他語言用英文；都沒設維持繁中）。字典在 `i18n/`：程式裡含中文的字串整句當樣板（`{…}` 格式參數原樣保留），印出前比對樣板再換成譯文，比對不到的（例如套件說明）原樣印出。改了訊息後執行 `python3 scripts/cli_i18n.py --missing en` 看哪些要補翻譯，簡中用 `python3 scripts/cli_i18n.py --zh-cn` 產生；說明文字（`rupm --help`）的英文版在 `i18n/help.en.txt`。

## 文件

- [doc/guide.md](doc/guide.md)：使用指南（入門、各語言、維護者、FAQ）
- [doc/spec.md](doc/spec.md)：1.x 的格式規格與相容性承諾

## 路線圖

從目前的 0.2 到 1.0 的版本規劃：[doc/roadmap.md](doc/roadmap.md)。

## 部署

```bash
./deploy.sh            # → https://rupm.rucloud.cc/（在哪個資料夾執行都可以）
./deploy.sh --index    # 先重新產生索引（抓 GitHub 上最新的星數、說明、topics），再部署
```

`deploy.sh` 會先檢查 `site/src/langs.js` 是不是最新的、翻譯字典有沒有缺，再呼叫 rucloud repo 的 `deploy/upload-site.sh`（預設在 `../rucloud`，用 `RUCLOUD_DIR` 指定）。

部署到 Cloudflare：在 `site/` 執行 `npx wrangler d1 create rupm-db`，把 database_id 填進 `wrangler.jsonc`，再 `npx wrangler deploy`。
