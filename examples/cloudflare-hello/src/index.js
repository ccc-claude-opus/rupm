// cloudflare-hello：rupm 的 Cloudflare Worker 範例（放在 rupm repo 的 examples/ 子資料夾）。
// 安裝：rupm install app:cloudflare-hello（--wrangler 部署到 Cloudflare）
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname.startsWith("/api/")) {
      return Response.json({
        hello: "Hello from cloudflare-hello (installed via rupm)!",
        sum: Number(url.searchParams.get("a") ?? 20) + Number(url.searchParams.get("b") ?? 22),
      });
    }
    return env.ASSETS.fetch(request);
  },
};
