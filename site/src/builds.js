// 建置驗證的結果：scripts/verify.py（GitHub Actions 每週執行）實際建置索引裡的套件，再把結果送到這裡。
//   POST /api/builds   Authorization: Bearer <VERIFY_TOKEN>，body { results: [{ eco, name, rev, ok, toolchain?, log?, seconds? }] }
//   GET  /api/builds?eco=&limit=   最近的建置結果
// 最新一次的結果也寫進套件記錄的 build 欄位（網站顯示、搜尋排序加分）。
import { HttpError } from './publish.js';

export const TABLE = `CREATE TABLE IF NOT EXISTS builds (eco TEXT NOT NULL, name TEXT NOT NULL, at TEXT NOT NULL, rev TEXT NOT NULL DEFAULT '',
  ok INTEGER NOT NULL, toolchain TEXT NOT NULL DEFAULT '', seconds INTEGER NOT NULL DEFAULT 0, log TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (eco, name, at))`;

export async function postBuilds(request, env) {
  const token = (request.headers.get('authorization') || '').replace(/^Bearer\s+/i, '');
  if (!env.VERIFY_TOKEN || token !== env.VERIFY_TOKEN) throw new HttpError(403, '需要建置驗證的 token（VERIFY_TOKEN）');
  let body;
  try { body = await request.json(); } catch { throw new HttpError(400, 'body 要是 JSON'); }
  const results = Array.isArray(body.results) ? body.results.slice(0, 500) : [];
  const at = new Date().toISOString();
  let saved = 0;
  for (const r of results) {
    const row = await env.DB.prepare('SELECT name, data FROM packages WHERE eco = ? AND lower(name) = lower(?)').bind(String(r.eco), String(r.name)).first();
    if (!row) continue;
    const b = { ok: !!r.ok, rev: String(r.rev || ''), toolchain: String(r.toolchain || ''), seconds: Math.round(Number(r.seconds) || 0), at };
    await env.DB.batch([
      env.DB.prepare('INSERT OR REPLACE INTO builds (eco, name, at, rev, ok, toolchain, seconds, log) VALUES (?, ?, ?, ?, ?, ?, ?, ?)')
        .bind(r.eco, row.name, at, b.rev, b.ok ? 1 : 0, b.toolchain, b.seconds, String(r.log || '').slice(-4000)),
      env.DB.prepare('UPDATE packages SET data = ? WHERE eco = ? AND name = ?').bind(JSON.stringify({ ...JSON.parse(row.data), build: b }), r.eco, row.name),
    ]);
    saved++;
  }
  return { ok: true, saved };
}

export async function listBuilds(env, eco, name, limit) {
  const where = name ? 'WHERE eco = ? AND lower(name) = lower(?)' : eco ? 'WHERE eco = ?' : '';
  const args = name ? [eco, name] : eco ? [eco] : [];
  const { results } = await env.DB.prepare(`SELECT eco, name, at, rev, ok, toolchain, seconds, ${name ? 'log' : "'' AS log"} FROM builds ${where} ORDER BY at DESC LIMIT ?`)
    .bind(...args, limit).all();
  return { results: results.map((r) => ({ ...r, ok: !!r.ok })) };
}
