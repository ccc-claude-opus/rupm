# examples — 各語言的示範套件

每種語言一個最小套件，示範「發佈到 rupm → 安裝 → 使用」的完整流程。
這些資料夾隨 rupm repo 一起上 GitHub，安裝時以子資料夾為單位。

| 資料夾 | 語言 | 發佈 / 安裝 |
|---|---|---|
| [lean-hello](lean-hello/) | Lean | `rupm publish`（在此資料夾）→ `rupm install lean:lean-hello` |
| [cpp-hello](cpp-hello/) | C/C++ | `rupm publish` → `rupm install cpp:cpp-hello`（FetchContent） |
| [rust-hello](rust-hello/) | Rust | `rupm install rust:ccc-claude-opus/rupm/examples/rust-hello`（cargo 的 git 依賴不支援子資料夾，rupm 抓進快取再用本機路徑） |
| [npm-hello](npm-hello/) | Node.js | `rupm install npm:ccc-claude-opus/rupm/examples/npm-hello`（同上，npm install 本機資料夾） |
| [pip-hello](pip-hello/) | Python | `rupm install pip:ccc-claude-opus/rupm/examples/pip-hello`（pip 原生支援 `#subdirectory=`） |
| [cloudflare-hello](cloudflare-hello/) | Cloudflare | `rupm publish` → `rupm install app:cloudflare-hello`（`--wrangler` 部署到 Cloudflare） |
| [veryl_hello](veryl_hello/) | Veryl | `rupm publish` → `rupm install veryl:veryl_hello@main`（veryl 的 git 依賴不支援子資料夾，rupm 抓進快取再用本機路徑） |
| [verilog-hello](verilog-hello/) | Verilog / SystemVerilog | `rupm publish` → `rupm install verilog:verilog-hello@main`（下載到 `ip/`，列進 `ip/rupm.f`） |
| [models/irnn-gpt](models/irnn-gpt/) | AI 模型 | `rupm publish` → `rupm install model:irnn-gpt@main`（下載到 `models/`；推論用 leanai 的 `lake exe irnngpt --load`） |
| [data-titanic](data-titanic/) | 資料集（csv） | `rupm publish` → `rupm install data:data-titanic`（下載到 `data/`） |
| [data-quotes](data-quotes/) | 資料集（json） | `rupm publish` → `rupm install data:data-quotes` |
| [data-notes](data-notes/) | 資料集（text） | `rupm publish` → `rupm install data:data-notes` |
| [data-corpus](data-corpus/) | 資料集（text 語料） | `rupm publish` → `rupm install data:data-corpus@main`（leanai 的中文訓練語料 gpt-zh.txt） |
