// 可信的索引：搜尋排序、安裝次數、徽章、回報、名稱仿冒檢查。
//
// - 搜尋：關鍵字拆成詞，每個詞都要出現在名稱、repo、說明或 topics；分數綜合「哪裡相符」、星數、
//   近 30 天安裝次數與最近更新。被回報到門檻的套件不出現在搜尋與熱門列表。
// - 安裝次數：CLI 安裝成功後送 POST /api/stats/install（只有語言與套件名稱，不帶身分；
//   同一個 IP 同一天同一個套件只算一次，IP 只存雜湊，兩天後刪掉）。
// - 回報：POST /api/report，不同的人回報到 REPORT_HIDE 次就暫時隱藏，管理者用 ADMIN_TOKEN 清除。
// - 名稱仿冒：收錄或自動加入時，名稱跟熱門套件只差一個字（或只差大小寫、- _ .）就不給用。
import { bearerIs } from './publish.js';

export const REPORT_HIDE = 3;
const POPULAR_STARS = 100;

export const TABLES = [
  `CREATE TABLE IF NOT EXISTS installs (eco TEXT NOT NULL, name TEXT NOT NULL, day TEXT NOT NULL, n INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (eco, name, day))`,
  'CREATE TABLE IF NOT EXISTS install_seen (key TEXT PRIMARY KEY, day TEXT NOT NULL)',
  `CREATE TABLE IF NOT EXISTS reports (eco TEXT NOT NULL, name TEXT NOT NULL, reporter TEXT NOT NULL, reason TEXT NOT NULL,
    at TEXT NOT NULL, PRIMARY KEY (eco, name, reporter))`,
];

const today = () => new Date().toISOString().slice(0, 10);
const daysAgo = (n) => new Date(Date.now() - n * 864e5).toISOString().slice(0, 10);

async function sha256(text) {
  const d = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text));
  return [...new Uint8Array(d)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

const clientIp = (request) => request.headers.get('cf-connecting-ip') || request.headers.get('x-forwarded-for')?.split(',')[0].trim() || request.headers.get('x-real-ip') || 'unknown';

// ---------------------------------------------------------------- 搜尋

/** 搜尋範圍：all 名稱與說明、name 只看名稱（套件名稱、repo 名稱，不含擁有者）、desc 只看說明（說明、topics） */
export const SCOPES = ['all', 'name', 'desc'];

/** 一個詞在套件裡相符的分數（只看 scope 範圍內的欄位） */
export function termScore(p, term, scope = 'all') {
  const name = String(p.name || '').toLowerCase();
  // 只搜名稱時只看 repo 名稱，不看擁有者（owner/repo 的 owner）
  const fullRepo = String(p.repo || '').toLowerCase();
  const repo = scope === 'name' ? fullRepo.split('/').pop() : fullRepo;
  const desc = String(p.description || '').toLowerCase();
  const topics = (p.topics || []).map((t) => String(t).toLowerCase());
  if (scope !== 'desc') {
    if (name === term) return 100;
    if (name.startsWith(term)) return 45;
    if (name.includes(term)) return 30;
  }
  if (scope !== 'name' && topics.includes(term)) return 20;
  if (scope !== 'desc' && repo.includes(term)) return 12;
  if (scope !== 'name') {
    if (topics.some((t) => t.includes(term))) return 8;
    if (desc.split(/[^a-z0-9+#]+/).includes(term)) return 6;
    if (desc.includes(term)) return 3;
  }
  return 0;
}

/** 每個詞都出現在 scope 範圍內（轉接語言的結果由官方 registry 排序，只用這個過濾） */
export function inScope(p, ts, scope) {
  return scope === 'all' || ts.every((t) => termScore(p, t, scope) > 0);
}

/** 總分：每個詞都要相符；再加上星數、安裝次數、最近更新 */
export function score(p, terms, installs30 = 0, scope = 'all') {
  let s = 0;
  for (const t of terms) {
    const x = termScore(p, t, scope);
    if (!x) return 0;
    s += x;
  }
  s += Math.log10((p.stars || 0) + 1) * 4;
  s += Math.log10(installs30 + 1) * 6;
  if (p.updated && p.updated >= daysAgo(365)) s += 2;
  if (p.build) s += p.build.ok ? 5 : -5; // 建置驗證（scripts/verify.py）
  return s;
}

export const terms = (q) => [...new Set(q.toLowerCase().split(/[\s,]+/).filter(Boolean))].slice(0, 6);

/** 搜尋 rupm 索引（lean / cpp / app）：SQL 先用第一個詞撈候選，再在 JS 裡評分排序 */
export async function searchIndex(env, eco, q, limit, withInstall, scope = 'all') {
  const ts = terms(q);
  if (!ts.length) return [];
  const longest = [...ts].sort((a, b) => b.length - a.length)[0];
  const like = `%${longest.replace(/[%_\\]/g, (c) => '\\' + c)}%`;
  const cols = { all: ['p.name', 'p.repo', 'p.description', 'p.topics'], name: ['p.name', 'p.repo'], desc: ['p.description', 'p.topics'] }[scope];
  const where = cols.map((c) => `lower(${c}) LIKE ?2 ESCAPE '\\'`).join(' OR ');
  const { results } = await env.DB.prepare(
    `SELECT p.data, coalesce(i.n, 0) AS n FROM packages p
     LEFT JOIN (SELECT name, sum(n) AS n FROM installs WHERE eco = ?1 AND day >= ?3 GROUP BY name) i ON i.name = p.name
     WHERE p.eco = ?1 AND (${where})
       AND (SELECT count(*) FROM reports r WHERE r.eco = p.eco AND r.name = p.name) < ?4
     LIMIT 500`,
  ).bind(eco, like, daysAgo(30), REPORT_HIDE).all();
  return results
    .map((r) => ({ p: JSON.parse(r.data), n: r.n }))
    .map((x) => ({ ...x, s: score(x.p, ts, x.n, scope) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s)
    .slice(0, limit)
    .map((x) => withInstall({ ...x.p, installs30: x.n }));
}

// ---------------------------------------------------------------- 安裝次數

export async function recordInstall(request, env, indexed) {
  let body;
  try { body = await request.json(); } catch { return { ok: false }; }
  const eco = String(body.eco || '');
  const name = String(body.name || '').slice(0, 200);
  if (!indexed.includes(eco) || !name) return { ok: false };
  const row = await env.DB.prepare('SELECT name FROM packages WHERE eco = ? AND lower(name) = lower(?)').bind(eco, name).first();
  if (!row) return { ok: false };
  const day = today();
  const key = await sha256(`${clientIp(request)}|${eco}|${row.name}|${day}`);
  const seen = await env.DB.prepare('INSERT OR IGNORE INTO install_seen (key, day) VALUES (?, ?)').bind(key, day).run();
  if ((seen.meta?.changes ?? 1) === 0) return { ok: true, counted: false };
  await env.DB.prepare('INSERT INTO installs (eco, name, day, n) VALUES (?, ?, ?, 1) ON CONFLICT (eco, name, day) DO UPDATE SET n = n + 1')
    .bind(eco, row.name, day).run();
  return { ok: true, counted: true };
}

/** 每天清掉兩天前的去重記錄（cron） */
export async function pruneSeen(env) {
  await env.DB.prepare('DELETE FROM install_seen WHERE day < ?').bind(daysAgo(2)).run();
}

export async function installStats(env, eco, name) {
  const r = await env.DB.prepare('SELECT coalesce(sum(n), 0) AS total, coalesce(sum(CASE WHEN day >= ? THEN n END), 0) AS d30 FROM installs WHERE eco = ? AND name = ?')
    .bind(daysAgo(30), eco, name).first();
  return { total: r ? r.total : 0, last30: r ? r.d30 : 0 };
}

/** 熱門：近 30 天安裝次數，同分看星數 */
export async function trending(env, eco, limit) {
  const { results } = await env.DB.prepare(
    `SELECT p.data, coalesce(i.n, 0) AS n FROM packages p
     LEFT JOIN (SELECT name, sum(n) AS n FROM installs WHERE eco = ?1 AND day >= ?2 GROUP BY name) i ON i.name = p.name
     WHERE p.eco = ?1 AND (SELECT count(*) FROM reports r WHERE r.eco = p.eco AND r.name = p.name) < ?3
     ORDER BY n DESC, p.stars DESC LIMIT ?4`,
  ).bind(eco, daysAgo(30), REPORT_HIDE, limit).all();
  return results.map((r) => ({ ...JSON.parse(r.data), installs30: r.n }));
}

/** 新上架：使用者收錄與監控自動加入的，依時間 */
export async function newest(env, eco, limit) {
  const { results } = await env.DB.prepare(
    `SELECT data FROM packages WHERE eco = ? AND origin IN ('user', 'watch')
     ORDER BY coalesce(json_extract(data, '$.published'), json_extract(data, '$.discovered')) DESC LIMIT ?`,
  ).bind(eco, limit).all();
  return results.map((r) => JSON.parse(r.data));
}

// ---------------------------------------------------------------- 徽章

const escXml = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
// 粗估文字寬度（Verdana 11px）
const textWidth = (s) => [...String(s)].reduce((w, c) => w + (c.charCodeAt(0) > 255 ? 11 : /[il.:|]/.test(c) ? 3.5 : /[mw]/.test(c) ? 9 : 6.6), 0);

export function badgeSvg(label, value, color = '#2563eb') {
  const lw = Math.round(textWidth(label) + 12);
  const vw = Math.round(textWidth(value) + 12);
  const w = lw + vw;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="20" role="img" aria-label="${escXml(label)}: ${escXml(value)}">
<linearGradient id="s" x2="0" y2="100%"><stop offset="0" stop-color="#bbb" stop-opacity=".1"/><stop offset="1" stop-opacity=".1"/></linearGradient>
<clipPath id="r"><rect width="${w}" height="20" rx="3" fill="#fff"/></clipPath>
<g clip-path="url(#r)"><rect width="${lw}" height="20" fill="#555"/><rect x="${lw}" width="${vw}" height="20" fill="${color}"/><rect width="${w}" height="20" fill="url(#s)"/></g>
<g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" font-size="11">
<text x="${lw / 2}" y="14">${escXml(label)}</text><text x="${lw + vw / 2}" y="14">${escXml(value)}</text></g></svg>`;
}

export async function badge(env, eco, name) {
  const row = await env.DB.prepare('SELECT name FROM packages WHERE eco = ? AND lower(name) = lower(?)').bind(eco, name).first();
  const headers = { 'content-type': 'image/svg+xml; charset=utf-8', 'cache-control': 'public, max-age=3600' };
  if (!row) return new Response(badgeSvg('rupm', 'not found', '#9ca3af'), { status: 404, headers });
  const s = await installStats(env, eco, row.name);
  const value = s.total ? `${eco}:${row.name} · ${s.total} installs` : `${eco}:${row.name}`;
  return new Response(badgeSvg('rupm', value), { headers });
}

// ---------------------------------------------------------------- 回報

export async function report(request, env, HttpError) {
  let body;
  try { body = await request.json(); } catch { throw new HttpError(400, 'body 要是 JSON'); }
  const eco = String(body.eco || '');
  const name = String(body.name || '');
  const reason = String(body.reason || '').trim().slice(0, 500);
  if (!reason) throw new HttpError(400, '請寫回報的原因');
  const row = await env.DB.prepare('SELECT name FROM packages WHERE eco = ? AND lower(name) = lower(?)').bind(eco, name).first();
  if (!row) throw new HttpError(404, `找不到 ${eco}:${name}`);
  const reporter = await sha256(`report|${clientIp(request)}`);
  await env.DB.prepare('INSERT OR REPLACE INTO reports (eco, name, reporter, reason, at) VALUES (?, ?, ?, ?, ?)')
    .bind(eco, row.name, reporter, reason, new Date().toISOString()).run();
  const n = await reportCount(env, eco, row.name);
  return { ok: true, reports: n, hidden: n >= REPORT_HIDE };
}

export async function reportCount(env, eco, name) {
  const r = await env.DB.prepare('SELECT count(*) AS n FROM reports WHERE eco = ? AND name = ?').bind(eco, name).first();
  return r ? r.n : 0;
}

/** 管理者清除回報（Authorization: Bearer ADMIN_TOKEN） */
export async function clearReports(request, env, eco, name, HttpError) {
  if (!bearerIs(request, env.ADMIN_TOKEN)) throw new HttpError(403, '需要管理者 token');
  const r = await env.DB.prepare('DELETE FROM reports WHERE eco = ? AND lower(name) = lower(?)').bind(eco, name).run();
  return { ok: true, cleared: r.meta?.changes ?? 0 };
}

export async function listReports(request, env, HttpError) {
  if (!bearerIs(request, env.ADMIN_TOKEN)) throw new HttpError(403, '需要管理者 token');
  const { results } = await env.DB.prepare('SELECT eco, name, count(*) AS n, group_concat(reason, \' | \') AS reasons, max(at) AS last FROM reports GROUP BY eco, name ORDER BY n DESC').all();
  return { reports: results };
}

// ---------------------------------------------------------------- 名稱仿冒

/** 正規化：小寫，去掉 - _ . */
export const normName = (s) => String(s).toLowerCase().replace(/[-_.]/g, '');

/** 編輯距離是否 ≤ 1 */
export function withinOne(a, b) {
  if (a === b) return true;
  if (Math.abs(a.length - b.length) > 1) return false;
  let i = 0;
  while (i < a.length && i < b.length && a[i] === b[i]) i++;
  if (a.length === b.length) {
    // 換掉一個字，或相鄰兩個字對調
    return a.slice(i + 1) === b.slice(i + 1) || (a[i] === b[i + 1] && a[i + 1] === b[i] && a.slice(i + 2) === b.slice(i + 2));
  }
  return a.length > b.length ? a.slice(i + 1) === b.slice(i) : a.slice(i) === b.slice(i + 1);
}

/**
 * 名稱跟熱門套件（星數 ≥ POPULAR_STARS）太像、而且是別的 repo：回傳那個套件；否則 null。
 * 名稱太短（正規化後 < 4 個字）只看完全相同。
 */
export async function lookalike(db, eco, name, repo) {
  const n = normName(name);
  const { results } = await db.prepare('SELECT name, repo, stars FROM packages WHERE eco = ? AND stars >= ?').bind(eco, POPULAR_STARS).all();
  for (const p of results) {
    if (String(p.repo).toLowerCase() === String(repo).toLowerCase()) continue;
    if (String(p.name).toLowerCase() === String(name).toLowerCase()) continue; // 同名另外由名稱重複處理
    const m = normName(p.name);
    if (n === m || (n.length >= 4 && withinOne(n, m))) return p;
  }
  return null;
}
