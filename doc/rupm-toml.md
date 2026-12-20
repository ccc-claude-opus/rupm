# rupm.toml 與 rupm sync

一個專案用到好幾種語言時，在專案根目錄放一份 `rupm.toml`，宣告各語言的依賴，然後：

```bash
rupm sync
```

```mermaid
flowchart LR
  T[rupm.toml] --> S[rupm sync]
  L[rupm.lock] --> S
  S --> M1[lakefile.toml / lakefile.lean]
  S --> M2[conanfile.txt / cmake/rupm-deps.cmake]
  S --> M3[package.json / Cargo.toml / requirements.txt]
  S --> M4[Veryl.toml / build.zig.zon / ip/rupm.f …]
  S --> L
```

## 格式

每個 table 是一種語言（`rupm langs` 列出的名稱：`lean`、`cpp`、`rust`、`npm`、`pip`、`app`、`docker`、`veryl`、`zig`、`verilog`、`go`、`julia`），裡面每一行是一個依賴：

```toml
[lean]
batteries = "*"                                   # 最新的穩定版

[cpp]
fmt = "^11"
cjson = { github = "DaveGamble/cJSON", version = "^1.7" }

[npm]
hono = "^4"

[app]
friendbook = { source = "github:ccc-claude-opus/rucloud/apps/friendbook" }

[docker]
db = { source = "github:owner/repo/compose/db" }   # compose 專案：下載到 ./db 並 up -d
cache = "*"                                         # 索引裡的 docker 專案
```

值可以是：

| 寫法 | 意思 |
|---|---|
| `"*"`、`"latest"`、`""` | 最新的穩定版 |
| `"1.2.3"`、`"v1.2.3"` | 這個版本（tag） |
| `"^1.2"` | `>=1.2.0, <2.0.0`（`^0.3` 是 `>=0.3.0, <0.4.0`） |
| `"~1.2"` | `>=1.2.0, <1.3.0` |
| `">=1.2, <2"`、`"=1.2.3"`、`"1.x"` | 比較式（逗號分隔，全部都要符合） |
| `{ version = "…", github = "owner/repo" }` | 不查 rupm 的索引，直接用 GitHub 上的 repo（C/C++ 一律用 CMake FetchContent，不走 ConanCenter） |
| `{ source = "github:owner/repo/子資料夾" }` | Cloudflare 應用或 Docker Compose 專案的來源；`[docker]` 的名稱就是下載資料夾與 compose project name |

版本範圍對 git 來源的套件（Lean、C/C++ 的 FetchContent、Veryl、Zig、Verilog）由 rupm 自己解析：在 repo 的 tag 裡挑**符合範圍的最新穩定版**，lock 記下 commit。轉接其他套件管理器的語言（npm、Rust、pip、conan）把範圍交給它們（pip 的 `^`、`~` 轉成 `~=`，conan 寫成 `name/[^1.7]`）。

## rupm sync 做什麼

1. 有 `rupm.lock` 就先照它補齊（跟 `rupm install` 不帶參數一樣，版本跟 lock 一致）。
2. `rupm.toml` 裡還沒裝的依賴，照各語言的方式安裝（寫進各自的 manifest），並寫進 `rupm.lock`。
3. 在 `rupm.lock` 裡、但 `rupm.toml` 沒有的依賴不會自動移除，只列出來；用 `rupm remove` 移除。

所以：`rupm.toml`、`rupm.lock` 與各語言的 manifest 都要 commit；別人 clone 下來執行 `rupm sync` 就得到一樣的版本。

## rupm init：從現有的專案產生

```bash
cd 現有的專案 && rupm init      # 讀 lakefile、Cargo.toml、package.json、requirements.txt、conanfile.txt、rupm.lock…
```

版本照原本 manifest 寫的（lakefile 的 `rev` 是分支名稱時寫成 `"*"`）；`path`、`file:` 的本機依賴略過。已經有 `rupm.toml` 時要加 `--force` 才會覆蓋。

## rupm sync --frozen：給 CI

```bash
rupm sync --frozen
```

只照 `rupm.lock` 裝，不解析新版本、不改 `rupm.lock`。下列情況會失敗（結束碼不是 0）：

- `rupm.toml` 有、`rupm.lock` 沒有的依賴（npm、Rust、pip 的版本由 `package-lock.json`、`Cargo.lock` 等負責，只要已經寫在 manifest 裡就算數）；
- 專案裡的版本跟 `rupm.lock` 不一致；
- 沒有 `rupm.lock`。

參數與 `rupm install` 相同，例如 `--no-sync`（只改 manifest，不執行 `lake update`、`npm install` 等）。

## 範本：rupm new lean-c

```bash
rupm new lean-c hello-ffi       # Lean 呼叫 C（FFI），C 的部分用 rupm 裝的 cJSON
cd hello-ffi
rupm sync && lake build && .lake/build/bin/hello-ffi
```

範本的結構：

| 檔案 | 用途 |
|---|---|
| `rupm.toml` | `[cpp] cjson = { github = "DaveGamble/cJSON", version = "^1.7" }` |
| `CMakeLists.txt` | 把 `c/native.c` 和 cJSON 編成靜態函式庫 `libnative.a`；`rupm sync` 在 `project()` 後面加上 `include(cmake/rupm-deps.cmake)` |
| `lakefile.lean` | `extern_lib native`：lake 建置時執行 cmake，再把 `libnative.a` 連結進執行檔 |
| `c/native.c` | 用 `lean.h` 寫的 C 函式，呼叫 cJSON |
| `Main.lean` | `@[extern "…"]` 宣告並呼叫 C 函式 |

需要：`elan`（Lean）、`cmake`、C 編譯器。

## [scripts]：rupm run 的指令（2.13）

```toml
[scripts]
test = "lake build && lake test"
gpt = "lake exe gpt --steps 100"
```

`rupm run test` 用 shell 執行（Windows 是 `cmd /C`），`rupm run test -v` 把 `-v` 接在指令後面。`[scripts]` 不是依賴，`rupm sync` 會略過它。
