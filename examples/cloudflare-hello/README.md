# cloudflare-hello

rupm 的 Cloudflare Worker 範例（放在 rupm repo 的 examples/ 子資料夾）。

```bash
rupm install app:cloudflare-hello            # 下載 + rucloud deploy（自己的 rucloud）
rupm install app:cloudflare-hello --wrangler # 或部署到 Cloudflare（npx wrangler deploy）
rupm install app:cloudflare-hello --no-sync  # 只下載，之後 npm run dev / rucloud dev .
```

`GET /api/?a=20&b=22` 回 JSON；靜態頁面用 Workers Assets。
