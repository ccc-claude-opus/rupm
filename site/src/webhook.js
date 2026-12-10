// GitHub App 的 webhook：POST /api/github/webhook
//
// 維護者把 rupm GitHub App 安裝到自己的 repo（只有 repo 的管理者能安裝，所以安裝本身就證明了維護者身分）：
// - installation / installation_repositories（新增 repo）：把 repo 收錄進索引（origin = user，owner = 安裝的人），
//   Lean / C/C++ / Cloudflare 應用自動判斷；名稱被佔走就用 owner/repo。
// - push（預設分支）、release、create（tag）：更新這個 repo 在索引裡所有套件的說明、星數、更新時間，
//   並清掉 Lean 版本的快取，網站立刻看得到新版本。
// - installation_repositories（移除 repo）、installation deleted：不刪除已收錄的套件（維護者可以 rupm unpublish）。
//
// 簽章：X-Hub-Signature-256 = HMAC-SHA256(GITHUB_WEBHOOK_SECRET, body)。沒有設定 secret 就拒絕所有請求。

import { inspect, NAME_RE, HttpError, PUBLISHABLE } from './publish.js';
import { lookalike } from './trust.js';

const ECOS = PUBLISHABLE;

async function hmacHex(secret, body) {
  const key = await crypto.subtle.importKey('raw', new TextEncoder().encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  const sig = await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(body));
  return [...new Uint8Array(sig)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/** 固定時間比較，避免從回應時間猜出簽章 */
export function safeEqual(a, b) {
  if (a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}

export async function verifySignature(secret, body, header) {
  if (!secret || !header || !header.startsWith('sha256=')) return false;
  return safeEqual(header.slice(7), await hmacHex(secret, body));
}

/** 把 webhook 裡的 repository 轉成 inspect 用的 repo 資訊 */
const repoInfo = (r) => ({
  full_name: r.full_name, name: r.name, description: r.description || '', stargazers_count: r.stargazers_count || 0,
  license: r.license || null, homepage: r.homepage || '', topics: r.topics || [], pushed_at: r.pushed_at ? new Date(typeof r.pushed_at === 'number' ? r.pushed_at * 1000 : r.pushed_at).toISOString() : '',
  default_branch: r.default_branch || 'main', private: !!r.private, language: r.language || '',
});

/** 已經在索引裡的這個 repo 的套件：更新說明、星數、更新時間；清掉 Lean 版本快取 */
export async function refreshRepo(env, repository, ua) {
  const db = env.DB;
  const info = repoInfo(repository);
  const { results } = await db.prepare('SELECT eco, name, origin, data FROM packages WHERE lower(repo) = lower(?)').bind(info.full_name).all();
  const updated = [];
  for (const row of results) {
    const old = JSON.parse(row.data);
    let rec;
    try {
      rec = await inspect(row.eco, info.full_name, info, old.branch || info.default_branch, old.path || '', ua);
    } catch {
      continue; // 結構變了（例如 lakefile 拿掉了）：保留舊資料
    }
    delete rec.defaultName;
    // 自動索引的套件保留原本的安裝方式（Reservoir、ConanCenter），只更新說明與數字
    const data = row.origin === 'index'
      ? { ...old, description: rec.description || old.description, stars: rec.stars, topics: rec.topics, updated: rec.updated }
      : { ...old, ...rec, name: row.name, origin: old.origin, refreshed: new Date().toISOString() };
    await db.prepare('UPDATE packages SET description = ?, stars = ?, topics = ?, data = ? WHERE eco = ? AND name = ?')
      .bind(data.description || '', data.stars || 0, (data.topics || []).join(' '), JSON.stringify(data), row.eco, row.name).run();
    updated.push(`${row.eco}:${row.name}`);
  }
  await db.prepare("DELETE FROM meta WHERE key LIKE ?").bind(`leanv:${info.full_name}/%`).run();
  return updated;
}

/** App 安裝到 repo：還沒收錄的就收錄（三種語言都試，根目錄符合哪種就收哪種） */
export async function addRepo(env, repository, login, ua) {
  const db = env.DB;
  const info = repoInfo(repository);
  if (info.private) return [];
  const added = [];
  for (const eco of ECOS) {
    const exists = await db.prepare("SELECT name FROM packages WHERE eco = ? AND lower(repo) = lower(?) AND coalesce(json_extract(data, '$.path'), '') = ''")
      .bind(eco, info.full_name).first();
    if (exists) continue;
    let rec;
    try {
      rec = await inspect(eco, info.full_name, info, info.default_branch, '', ua);
    } catch (e) {
      if (e instanceof HttpError) continue;
      throw e;
    }
    let name = rec.defaultName;
    const taken = await db.prepare('SELECT 1 FROM packages WHERE eco = ? AND lower(name) = lower(?)').bind(eco, name).first();
    if (!name || !NAME_RE.test(name) || taken || (await lookalike(db, eco, name, info.full_name))) name = info.full_name;
    delete rec.defaultName;
    const now = new Date().toISOString();
    const data = { ...rec, name, origin: 'user', publisher: login, published: now, refreshed: now, via: 'github-app' };
    await db.prepare('INSERT OR IGNORE INTO packages (eco, name, repo, description, stars, topics, data, origin, owner) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)')
      .bind(eco, name, info.full_name, rec.description || '', rec.stars || 0, (rec.topics || []).join(' '), JSON.stringify(data), 'user', login).run();
    added.push(`${eco}:${name}`);
  }
  return added;
}

/** webhook 的 installation 事件只給 repo 的名稱；向 GitHub 補齊 repo 資料（公開 repo 不用 token） */
async function fetchRepo(env, full, ua) {
  const headers = { 'user-agent': ua, accept: 'application/vnd.github+json' };
  if (env.GITHUB_TOKEN) headers.authorization = `Bearer ${env.GITHUB_TOKEN}`;
  const api = (env.GITHUB_API || 'https://api.github.com').replace(/\/$/, '');
  const res = await fetch(`${api}/repos/${full}`, { headers });
  return res.ok ? res.json() : null;
}

export async function webhook(request, env, ua) {
  const body = await request.text();
  if (!(await verifySignature(env.GITHUB_WEBHOOK_SECRET, body, request.headers.get('x-hub-signature-256')))) {
    throw new HttpError(401, 'webhook 簽章不對（或網站沒有設定 GITHUB_WEBHOOK_SECRET）');
  }
  const event = request.headers.get('x-github-event') || '';
  const p = JSON.parse(body);
  const login = p.sender && p.sender.login;
  if (event === 'ping') return { ok: true, pong: true };
  if (event === 'installation' && (p.action === 'created' || p.action === 'new_permissions_accepted')) {
    return { ok: true, added: await addMany(env, p.repositories || [], login, ua) };
  }
  if (event === 'installation_repositories' && p.action === 'added') {
    return { ok: true, added: await addMany(env, p.repositories_added || [], login, ua) };
  }
  if (event === 'push') {
    const branch = String(p.ref || '').replace(/^refs\/heads\//, '');
    const isTag = String(p.ref || '').startsWith('refs/tags/');
    if (!isTag && p.repository && branch !== p.repository.default_branch) return { ok: true, ignored: '不是預設分支' };
    return { ok: true, updated: await refreshRepo(env, p.repository, ua) };
  }
  if ((event === 'release' && p.action === 'published') || (event === 'create' && p.ref_type === 'tag')) {
    return { ok: true, updated: await refreshRepo(env, p.repository, ua) };
  }
  return { ok: true, ignored: `${event}${p.action ? '.' + p.action : ''}` };
}

async function addMany(env, repos, login, ua) {
  const added = [];
  for (const r of repos.slice(0, 20)) {
    const full = await fetchRepo(env, r.full_name, ua);
    if (full) added.push(...(await addRepo(env, full, login, ua)));
  }
  return added;
}
