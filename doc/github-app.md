# rupm GitHub App 設定

維護者把 rupm GitHub App 安裝到自己的 repo，rupm 就會：

- **收錄**：安裝時（或之後把 repo 加進安裝範圍時）自動判斷 repo 根目錄是 Lean（lakefile）、C/C++（CMakeLists.txt）還是 Cloudflare 應用（wrangler 設定），收錄進索引。只有 repo 的管理者能安裝 App，所以不必再用 token 證明身分。
- **即時更新**：push 到預設分支、發 release、建立 tag 時，更新索引裡這個 repo 的說明、星數、更新時間，並清掉 Lean 版本的快取。

程式在 [`site/src/webhook.js`](../site/src/webhook.js)，webhook 網址是 `https://rupm.rucloud.cc/api/github/webhook`。

## 建立 App（rupm 網站的管理者做一次）

1. GitHub → Settings → Developer settings → GitHub Apps → **New GitHub App**。
2. 填寫：

   | 欄位 | 值 |
   |---|---|
   | GitHub App name | `rupm` |
   | Homepage URL | `https://rupm.rucloud.cc` |
   | Webhook URL | `https://rupm.rucloud.cc/api/github/webhook` |
   | Webhook secret | 隨機字串（例如 `openssl rand -hex 32`），等一下設成 Worker 的 `GITHUB_WEBHOOK_SECRET` |
   | Repository permissions | **Metadata: Read-only**、**Contents: Read-only** |
   | Subscribe to events | **Push**、**Release**、**Create** |
   | Where can this GitHub App be installed? | **Any account** |

3. 建立後，把 webhook secret 設給網站：

   ```bash
   # Cloudflare
   cd site && npx wrangler secret put GITHUB_WEBHOOK_SECRET
   # rucloud（會自動重新載入，不必重新部署）
   printf '%s' "$SECRET" | rucloud secret put rupm GITHUB_WEBHOOK_SECRET --admin <管理埠>
   ```

4. 在 App 頁面的 **Advanced → Recent Deliveries** 看得到 ping 的回應 `{"ok":true,"pong":true}` 就成功了。
5. 把 App 的公開網址放到網站與 README，讓維護者安裝。rupm.rucloud.cc 的 App 是 <https://github.com/apps/rupm-index>。

GitHub 要求先產生 private key 才能安裝 App；rupm 用不到它，產生後妥善保存或刪掉即可，不要放進 repo。

rupm 不需要 App 的 private key：webhook 已經帶了需要的資料，缺的部分（repo 的說明、星數）用公開的 GitHub API 補（設了 `GITHUB_TOKEN` 就帶上，放寬次數限制）。

## 其他 secrets

| 名稱 | 用途 |
|---|---|
| `GITHUB_WEBHOOK_SECRET` | 驗證 webhook 的簽章（沒有設定就拒絕所有 webhook） |
| `GITHUB_TOKEN` | 呼叫 GitHub API 時帶上，放寬次數限制（監控、Lean 版本、webhook 補資料） |
| `VERIFY_TOKEN` | `scripts/verify.py` 送建置結果用（GitHub Actions 的 secret `RUPM_VERIFY_TOKEN` 設成一樣的值） |
| `ADMIN_TOKEN` | 管理者看 / 清除回報 |

本機開發時寫在 `site/.dev.vars`（已經在 .gitignore 裡）。

rupm.rucloud.cc 的 secrets 存在維護者電腦的 `~/.config/rupm/server-secrets.env`（一行一個 `NAME=值`，不要放進 repo），用 rucloud repo 的腳本設到主機上（自動重新載入，不必重新部署）：

```bash
../rucloud/deploy/put-secrets.sh rupm ~/.config/rupm/server-secrets.env               # 全部
../rucloud/deploy/put-secrets.sh rupm ~/.config/rupm/server-secrets.env GITHUB_TOKEN  # 只設一個
```

`GITHUB_TOKEN` 用 fine-grained token 就好：<https://github.com/settings/personal-access-tokens/new>，Repository access 選 **Public repositories**，不必給任何權限（只讀公開資料）。沒有 token 時搜尋 API 每分鐘 10 次、其他 API 每小時 60 次；有 token 是 30 次與 5000 次。
