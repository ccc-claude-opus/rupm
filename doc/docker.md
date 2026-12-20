# rupm 的 Docker / Docker Compose 專案套件（設計）

狀態：已實作（2.18.0，2026-12-20，決策 1A 2A 3A 4A；2.18.1 overlay 偵測與 daemon 預檢；2.19.0 補上 `rupm.toml` 的 `[docker]` 段；2.20.0 補上單一 image；2.21.0 補 --volume/--env、[docker] image 寫法、doctor 檢查與 install 健康等待，見下）。

## 目標

把「Docker Compose 專案」當成一種套件生態系（eco = `docker`，area = `app`），
和 `app:`（Cloudflare/rucloud 應用）平行：從 rupm 索引或 GitHub 安裝、下載專案資料夾、
`docker compose up -d` 啟動，之後用 rupm 管理生命週期、更新與移除，版本記在 `rupm.lock`。

不做的事：不重做容器引擎、不做 Kubernetes、不管 Docker Hub 帳號與私人 registry 登入
（沿用本機 `docker login` 的狀態）、不解析 compose YAML 的語意（交給 compose 自己驗證）。

## 使用者介面（提案）

```bash
rupm install docker:<名稱>                    # 索引裡的 compose 專案：下載到 ./<名稱>，compose up -d --build
rupm install docker:owner/repo[/子資料夾]     # 不在索引裡的 GitHub 專案（@分支或 commit 指定版本）
rupm install docker:<名稱> --no-sync          # 只下載，不啟動
rupm install docker:<名稱> --to <資料夾>      # 下載到指定資料夾

rupm docker up|down|ps|logs|restart|pull [名稱]   # 生命週期；不給名稱就用目前目錄的 compose 專案
rupm update docker:<名稱>                     # 下載新版（或 compose pull）後重新 up -d，volume 資料保留
rupm remove docker:<名稱>                     # compose down，資料夾與 volume 保留
rupm remove docker:<名稱> --purge             # compose down -v，連 volume 與資料夾一起刪
rupm list                                     # 列出已安裝的 docker 專案與容器狀態
rupm publish docker                           # 收錄目前的 compose 專案到索引
rupm search <關鍵字> -e docker                # 搜尋索引裡的 docker 專案
```

`rupm up` 已是 `update` 的別名，所以生命週期指令放在 `rupm docker` 子指令下，不另開頂層指令。

## 專案認定

專案資料夾（或子資料夾）要有下列任一檔案：`compose.yaml`、`compose.yml`、
`docker-compose.yaml`、`docker-compose.yml`，或 `docker-compose.<變體>.yml`
這類變體檔名（執行時自動加 `-f`）。只有 `Dockerfile` 沒有 compose 的專案：
產生一份最小 `compose.yaml`（build: .，port / volume 自己補）後照常管理（決策 1A）。

注意 overlay 檔：疊在別的 compose 檔上、service 只有 volumes / healthcheck
而沒有 image 也沒有 build 的檔案（例如 rusearch 的 `deploy/vm/docker-compose.vm.yml`）
不能獨立啟動。2.18.1 起，up / ps / install 前會檢查每個 service 有
image / build / extends，沒有就直接說明這看起來是 overlay，不丟 compose 的原始錯誤；
daemon 沒在跑也會先給清楚提示（請先啟動 Docker Desktop）。

安裝時自動準備資源（比照 `app:`）：`.env.example` 列出的變數逐一詢問
（或用環境變數 `RUPM_SECRET_<名稱>`），寫進專案的 `.env`（不覆蓋已存在的）。

## 引擎偵測

依序找：`docker compose`（v2 外掛）→ `docker-compose`（v1）→ `podman compose` → `podman-compose`。
找不到就說明怎麼裝（`rupm doctor` 也加一項檢查）。指令一律以 argv 執行，不經 shell。
compose 的 project name 固定用套件名稱（`--project-name <名稱>`），避免資料夾改名後容器對不上。

## 實作分工

| 部分 | 做法 |
|---|---|
| 索引/搜尋/收錄 | `langs/docker.toml` 描述檔（kind = indexed、area = app、markers = compose 檔），`scripts/langs.py` 產生網站清單；publish 比照其他 indexed 語言 |
| 下載 | 重用 `app::download`（GitHub tarball、子資料夾、commit 記錄） |
| 安裝/移除/更新 | `src/docker.rs` 新模組，main 的 install/remove/update 分派加 `docker` eco；lock 記 eco/name/repo/commit/subdir |
| 生命週期 | `rupm docker <動作> [名稱]`：名稱查 lock 找資料夾，沒給名稱用目前目錄 |
| 狀態 | `rupm list` 對 docker 專案跑 `compose ps --format json` 摘要（引擎不在就標示未知，不失敗） |

注意：描述檔的 `style = "app"` 也能做到「下載 + setup 指令」，但移除要 `compose down`、
更新要保留 volume、生命週期指令都要程式邏輯，所以 install/remove 走 `src/docker.rs`，
描述檔只負責索引、搜尋、收錄的認定。

## `rupm.toml` 的 `[docker]` 段（2.19.0）

混合型專案可以在 `rupm.toml` 宣告 compose 專案依賴，`rupm sync` 一併下載並啟動：

```toml
[docker]
db = { source = "github:owner/repo/compose/db" }   # 下載到 ./db 並 up -d
cache = "*"                                         # 索引裡的 docker 專案
```

名稱就是下載資料夾與 compose project name（覆蓋來源名稱）；已裝的跳過，
資料夾被刪時 sync 照 lock 補回，`rupm sync --frozen` 缺項會失敗，
`rupm init` 會從 lock 產生 `[docker]` 段。格式見 [rupm-toml.md](rupm-toml.md)。

## 決策結果

1. 只有 Dockerfile 的專案：A. 產生最小 compose 後照常管理（已實作）
2. 單一 image：第一版 A. 不做；2.20.0 補上 B. `docker:image:<image>[@tag]`（pull + run -d，`--app` 名稱、`--port 8080:80` 可重複；生命週期與 remove/update 走容器指令，lock 記 source = image 與 ports/volumes/envs，up/pull/update/還原重建時沿用；[docker] 段支援 { image = "redis@7", ports/volumes/envs }，sync 安裝、init 還原）
3. `rupm.toml` 宣告：第一版 A. 不做；2.19.0 補上 B. `[docker]` 段（見上）
4. 啟動時機：A. install 完直接 `up -d --build`（`--no-sync` 只下載）

## 驗收紀錄（2026-12-20）

- VM：單元 + CLI 測試全過（2.19.0 為 52 + 18，含 `[docker]` 段的
  sync 安裝+up、lock、重跑不重裝、frozen、刪資料夾補回、init 產生；
  2.20.0 單一 image 的 pull/run/lock/remove，及 port 對應記入 lock 後
  pull/up 重建沿用）；VM 沒有 docker/podman，e2e 以假引擎驗證指令組裝。
- Mac 真 Docker：busybox 最小專案 `rupm docker up/ps/logs/down` 通過
  （容器 Up、down 後乾淨移除）；overlay 範例（rusearch `deploy/vm`）
  在 2.18.1 得到清楚的 overlay 錯誤訊息。
- 索引 publish/search 要等 rupm 網站部署含 docker 的新版 `site/src/langs.js`
  後才生效；本機 install / 生命週期不受影響。
