# rupm 的 Docker / Docker Compose 專案套件（設計）

狀態：已實作（2.18.0，2026-12-20，決策 1A 2A 3A 4A）。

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
`docker-compose.yaml`、`docker-compose.yml`。只有 `Dockerfile` 沒有 compose 的專案：
產生一份最小 compose（build: .）？或直接 `docker build` + `docker run`？——待決（見下）。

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

## 待決事項

1. 只有 Dockerfile 的專案：A. 產生最小 compose 後照常管理（推薦，生命週期一致）
   B. 只支援 compose 專案，Dockerfile-only 直接說明不支援
2. 單一 image（`docker:nginx` 這種 Docker Hub image）：A. 第一版不做，只做 compose 專案（推薦）
   B. 一起做 pull + run（要設計 port/volume 參數怎麼給）
3. `rupm.toml` 宣告：A. 第一版不做，lock 記錄即可 B. `[docker]` 段讓 `rupm sync` 一併啟動專案依賴的服務（例如資料庫）
4. 啟動時機：A. install 完直接 `up -d --build`（推薦，比照 app: 直接部署） B. 只下載，印出 up 指令讓使用者自己跑

## 驗收方式（實作時）

- 單元測試：compose 檔認定、引擎偵測順序、指令組裝、lock 記錄。
- e2e：用一個最小 compose 專案（例如 busybox/httpd）走 install → ps → logs → down → remove；
  VM 沒有真 Docker 時以 podman 等價驗證並註明，Mac 上用 Docker Desktop 驗收。
- 範例：把 rusearch 或 rucloud.cc 的 compose 專案收錄成 `docker:` 套件實測安裝。
