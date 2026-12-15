// 使用者收錄：把已經在 GitHub 上的專案登記進 rupm 索引（專案還是在 GitHub，rupm 只記錄位置與說明）。
//   POST   /api/publish              body { eco, repo, path?, branch?, name? }
//   DELETE /api/publish/<eco>/<name>
// 兩者都要 Authorization: Bearer <GitHub token>。網站用這個 token 向 GitHub 問「你是誰」與
// 「你對這個 repo 有沒有 push 權限」，問完就丟掉，不保存。
// 名稱規則：同一個語言裡名稱不能重複；重複時回 409，請使用者換名稱，或用 GitHub 位址
// （owner/repo 或 owner/repo/子資料夾）當名稱收錄。

import { lookalike } from './trust.js';

import { LANG, LANGS } from './langs.js';

export const PUBLISHABLE = ['lean', 'cpp', 'app', ...LANGS.filter((l) => l.kind === 'indexed').map((l) => l.id)];
export const NAME_RE = /^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/;
const BINDINGS = {
  d1_databases: 'D1', kv_namespaces: 'KV', r2_buckets: 'R2', durable_objects: 'Durable Objects', queues: 'Queues',
  ai: 'Workers AI', vectorize: 'Vectorize', assets: 'Assets', services: 'Service bindings',
  analytics_engine_datasets: 'Analytics Engine', browser: 'Browser Rendering', workflows: 'Workflows', hyperdrive: 'Hyperdrive',
};

export class HttpError extends Error {
  constructor(status, message, extra = {}) {
    super(message);
    this.status = status;
    this.extra = extra;
  }
}

async function github(token, path, ua) {
  const res = await fetch(`https://api.github.com${path}`, {
    headers: { authorization: `Bearer ${token}`, 'user-agent': ua, accept: 'application/vnd.github+json' },
  });
  if (res.status === 401) throw new HttpError(401, 'GitHub token 無效或已過期，請重新 rupm login');
  if (res.status === 404) return null;
  if (!res.ok) throw new HttpError(502, `GitHub API 回應 ${res.status}`);
  return res.json();
}

async function raw(repo, branch, file, ua) {
  const res = await fetch(`https://raw.githubusercontent.com/${repo}/${encodeURIComponent(branch)}/${file}`, { headers: { 'user-agent': ua } });
  return res.ok ? res.text() : null;
}

function bearer(request) {
  const m = (request.headers.get('authorization') || '').match(/^Bearer\s+(\S+)$/i);
  if (!m) throw new HttpError(401, '需要登入：先執行 rupm login');
  return m[1];
}

/** 呼叫者的 GitHub 帳號，以及他對 repo 的權限 */
async function who(request, repo, ua) {
  const token = bearer(request);
  const user = await github(token, '/user', ua);
  if (!user) throw new HttpError(401, 'GitHub token 無效');
  const info = repo ? await github(token, `/repos/${repo}`, ua) : null;
  return { login: user.login, info };
}

const canPush = (info) => !!(info && info.permissions && (info.permissions.push || info.permissions.admin));

function stripJsonc(t) {
  let out = '', q = false;
  for (let i = 0; i < t.length; i++) {
    const c = t[i];
    if (q) {
      out += c;
      if (c === '\\') out += t[++i] ?? '';
      else if (c === '"') q = false;
    } else if (c === '"') { q = true; out += c; }
    else if (t.startsWith('//', i)) { while (i < t.length && t[i] !== '\n') i++; out += '\n'; }
    else if (t.startsWith('/*', i)) { const e = t.indexOf('*/', i + 2); i = e < 0 ? t.length : e + 1; }
    else out += c;
  }
  return out.replace(/,(\s*[}\]])/g, '$1');
}

/** wrangler 設定 → { name, bindings } */
export function parseWrangler(text, file) {
  if (file.endsWith('.toml')) {
    const name = (text.match(/^\s*name\s*=\s*"([^"]+)"/m) || [])[1] || '';
    const bindings = Object.entries(BINDINGS)
      .filter(([k]) => new RegExp(`^\\s*\\[\\[?${k}(\\]|\\.)`, 'm').test(text) || new RegExp(`^\\s*${k}\\s*=`, 'm').test(text))
      .map(([, v]) => v);
    if (/^\s*crons\s*=/m.test(text)) bindings.push('Cron');
    return { name, bindings };
  }
  const cfg = JSON.parse(stripJsonc(text));
  const bindings = Object.entries(BINDINGS).filter(([k]) => cfg[k] && (!Array.isArray(cfg[k]) || cfg[k].length)).map(([, v]) => v);
  if (cfg.triggers && Array.isArray(cfg.triggers.crons) && cfg.triggers.crons.length) bindings.push('Cron');
  return { name: cfg.name || '', bindings };
}

/** lakefile 的套件名稱 */
export function lakeName(text, file) {
  if (file.endsWith('.toml')) return (text.match(/^\s*name\s*=\s*"([^"]+)"/m) || [])[1] || '';
  const m = text.match(/^\s*package\s+(?:«([^»]+)»|([\w.\-]+))/m);
  return m ? m[1] || m[2] : '';
}

function readmeSummary(text) {
  const para = [];
  for (const line of (text || '').split('\n')) {
    const t = line.trim();
    if (!t) { if (para.length) break; continue; }
    if (/^(#|<|!\[|\[!\[|```|\||>|---|===)/.test(t)) { if (para.length) break; continue; }
    para.push(t);
  }
  return para.join(' ').replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').replace(/[`*_]/g, '').slice(0, 200);
}

const cleanPath = (p) => String(p || '').trim().replace(/^\/+|\/+$/g, '');

/** 讀 GitHub 上的專案，組成跟索引一樣格式的記錄（不含名稱檢查） */
export async function inspect(eco, repo, info, branch, path, ua) {
  const at = (f) => (path ? `${path}/${f}` : f);
  const base = {
    eco, repo: info.full_name, path, branch, description: (info.description || '').trim(), stars: info.stargazers_count || 0,
    license: (info.license && info.license.spdx_id) || '', homepage: info.homepage || '', topics: info.topics || [],
    updated: (info.pushed_at || '').slice(0, 10), version: '',
  };
  const git = `https://github.com/${info.full_name}`;
  if (path) base.description = readmeSummary(await raw(repo, branch, at('README.md'), ua))
    || readmeSummary(await raw(repo, branch, at('DATASET.md'), ua)) || base.description;
  const folder = (path ? path.split('/').pop() : info.name).toLowerCase();
  if (LANG[eco]) return inspectLang(LANG[eco], repo, info, branch, path, ua, base, git, folder, path ? path.split('/').pop() : info.name);
  if (eco === 'lean') {
    for (const f of ['lakefile.toml', 'lakefile.lean']) {
      const t = await raw(repo, branch, at(f), ua);
      if (t === null) continue;
      const lake = lakeName(t, f);
      if (!lake) throw new HttpError(400, `${at(f)} 裡找不到套件名稱`);
      return { ...base, defaultName: lake, reservoir: false, install: { lake, git, rev: branch, ...(path ? { subDir: path } : {}) } };
    }
    throw new HttpError(400, `${repo} 的 ${branch} 分支${path ? `、${path} 資料夾` : ''}沒有 lakefile.toml 或 lakefile.lean`);
  }
  if (eco === 'cpp') {
    const cmake = (await raw(repo, branch, at('CMakeLists.txt'), ua)) !== null;
    if (!cmake) throw new HttpError(400, `${repo} 的 ${branch} 分支${path ? `、${path} 資料夾` : ''}沒有 CMakeLists.txt（rupm 用 CMake FetchContent 安裝）`);
    return { ...base, defaultName: folder, conan: false, install: { conan: null, git, tag: branch, cmake, ...(path ? { subdir: path } : {}) } };
  }
  for (const f of ['wrangler.jsonc', 'wrangler.json', 'wrangler.toml']) {
    const t = await raw(repo, branch, at(f), ua);
    if (t === null) continue;
    let cfg;
    try { cfg = parseWrangler(t, f); } catch { throw new HttpError(400, `${at(f)} 解析失敗`); }
    return {
      ...base, defaultName: folder, bindings: cfg.bindings,
      source: path ? `${git}/tree/${branch}/${path}` : git,
      install: { git, branch, path, app: cfg.name || folder },
    };
  }
  throw new HttpError(400, `${repo} 的 ${branch} 分支${path ? `、${path} 資料夾` : ''}沒有 wrangler.jsonc / wrangler.json / wrangler.toml`);
}

/** 描述檔語言：有 markers 裡的檔案（或 repo 的主要語言相符）就收錄；名稱用描述檔的 [name] 從 manifest 讀。
 *  markers 可以用 {folder}（repo 或子資料夾的名稱，保留大小寫）；marker_match 的正規表示式都要符合檔案內容、marker_reject 都不能符合 */
export function markerOk(l, text) {
  const re = (p) => new RegExp(p, 'm').test(text);
  return (l.marker_match || []).every(re) && !(l.marker_reject || []).some(re);
}

async function inspectLang(l, repo, info, branch, path, ua, base, git, folder, rawFolder = folder) {
  const at = (f) => (path ? `${path}/${f}` : f);
  const where = `${repo} 的 ${branch} 分支${path ? `、${path} 資料夾` : ''}`;
  for (const f of l.exclude_markers || []) {
    if ((await raw(repo, branch, at(f), ua)) !== null) throw new HttpError(400, `${where}有 ${f}，不算 ${l.label}`);
  }
  let text = null, rejected = '';
  for (const m of l.markers || []) {
    const f = m.replaceAll('{folder}', rawFolder);
    const t = await raw(repo, branch, at(f), ua);
    if (t === null) continue;
    if (markerOk(l, t)) { text = t; break; }
    rejected = f;
  }
  if (text === null && rejected && !(l.languages || []).length) {
    throw new HttpError(400, `${where}的 ${rejected} 看起來不是 ${l.label}（內容不符合收錄條件）`);
  }
  const byLanguage = !path && (l.languages || []).includes(info.language);
  if (text === null && !byLanguage) {
    const need = [...(l.markers || []).map((m) => at(m.replaceAll('{folder}', rawFolder))), ...(path ? [] : (l.languages || []).map((x) => `主要語言是 ${x}`))];
    throw new HttpError(400, `${where}看不出是 ${l.label}（需要：${need.join(' 或 ')}）`);
  }
  let own = '';
  if (text !== null && l.name) {
    const m = text.match(new RegExp(l.name, 'm'));
    if (m) own = m[1];
  }
  return { ...base, defaultName: (own || folder).toLowerCase(), install: { git, branch, ...(path ? { subdir: path } : {}) } };
}

export async function publish(request, env, ua) {
  let body;
  try { body = await request.json(); } catch { throw new HttpError(400, 'body 要是 JSON'); }
  const eco = body.eco;
  if (!PUBLISHABLE.includes(eco)) {
    throw new HttpError(400, `rupm 只收錄 ${PUBLISHABLE.join('、')}；Rust / npm / pip 請用 cargo publish / npm publish / twine upload`);
  }
  const repo = String(body.repo || '').replace(/^https:\/\/github\.com\//, '').replace(/\.git$/, '').replace(/\/+$/, '');
  if (!/^[\w.-]+\/[\w.-]+$/.test(repo)) throw new HttpError(400, 'repo 要寫成 owner/repo');
  const path = cleanPath(body.path);
  if (path.split('/').some((s) => s === '..' || s === '.')) throw new HttpError(400, 'path 不能有 . 或 ..');

  const { login, info } = await who(request, repo, ua);
  if (!info) throw new HttpError(404, `GitHub 上找不到 ${repo}（或你的 token 看不到它）`);
  if (info.private) throw new HttpError(400, `${repo} 是私有 repo，rupm 只收錄公開的專案`);
  if (!canPush(info)) throw new HttpError(403, `${login} 對 ${repo} 沒有 push 權限，只有專案的維護者能收錄`);
  const branch = String(body.branch || info.default_branch || 'main');

  const rec = await inspect(eco, repo, info, branch, path, ua);
  const byGithub = body.name === true || body.github === true;
  const name = byGithub ? (path ? `${rec.repo}/${path}` : rec.repo) : String(body.name || rec.defaultName);
  delete rec.defaultName;
  if (!byGithub && !NAME_RE.test(name)) {
    throw new HttpError(400, `名稱 ${name} 不合法：只能用英數字、. _ -，最長 64 字；或改用 GitHub 位址當名稱（--github）`);
  }

  const db = env.DB;
  if (!byGithub) {
    const look = await lookalike(db, eco, name, rec.repo);
    if (look) {
      throw new HttpError(409, `名稱 ${eco}:${name} 跟熱門套件 ${eco}:${look.name}（${look.repo}）太像，容易被誤認；請換一個名稱（--name），或用 GitHub 位址當名稱（--github）`, {
        lookalike: { name: look.name, repo: look.repo },
        suggestion: path ? `${rec.repo}/${path}` : rec.repo,
      });
    }
  }
  const same = await db.prepare("SELECT name, origin, owner FROM packages WHERE eco = ? AND lower(repo) = lower(?) AND coalesce(json_extract(data, '$.path'), '') = ?")
    .bind(eco, rec.repo, path).first();
  if (same && same.origin === 'index') {
    throw new HttpError(409, `${rec.repo}${path ? '/' + path : ''} 已經在 rupm 索引裡，名稱是 ${same.name}，不必再收錄`, { existing: same.name });
  }
  // rupm 監控自動加入的（origin = 'watch'）：維護者收錄時接手，也可以換名稱
  if (same && same.origin !== 'watch' && same.name.toLowerCase() !== name.toLowerCase()) {
    throw new HttpError(409, `${rec.repo}${path ? '/' + path : ''} 已經用名稱 ${same.name} 收錄；要改名請先 rupm unpublish ${eco}:${same.name}`, { existing: same.name });
  }
  const taken = await db.prepare('SELECT name, repo, data FROM packages WHERE eco = ? AND lower(name) = lower(?)').bind(eco, name).first();
  if (taken && !(same && same.name.toLowerCase() === taken.name.toLowerCase())) {
    const p = JSON.parse(taken.data).path || '';
    throw new HttpError(409, `名稱 ${eco}:${taken.name} 已經被 ${taken.repo}${p ? '/' + p : ''} 使用，請換一個名稱（--name），或用 GitHub 位址當名稱（--github，會收錄成 ${eco}:${path ? `${rec.repo}/${path}` : rec.repo}）`, {
      conflict: { name: taken.name, repo: taken.repo, path: p },
      suggestion: path ? `${rec.repo}/${path}` : rec.repo,
    });
  }

  const now = new Date().toISOString();
  const prev = same && same.origin === 'user' ? await db.prepare('SELECT data FROM packages WHERE eco = ? AND name = ?').bind(eco, same.name).first() : null;
  const published = (prev && JSON.parse(prev.data).published) || now;
  const data = { ...rec, name, origin: 'user', publisher: login, published, refreshed: now };
  if (same && same.origin === 'watch') await db.prepare('DELETE FROM packages WHERE eco = ? AND name = ?').bind(eco, same.name).run();
  await db.prepare('INSERT OR REPLACE INTO packages (eco, name, repo, description, stars, topics, data, origin, owner) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)')
    .bind(eco, name, rec.repo, rec.description || '', rec.stars || 0, (rec.topics || []).join(' '), JSON.stringify(data), 'user', login).run();
  return { ok: true, updated: !!same, ...(same && same.origin === 'watch' ? { claimed: same.name } : {}), package: data };
}

export async function unpublish(request, env, eco, name, ua) {
  bearer(request); // 先確認有登入，再看套件
  const row = await env.DB.prepare('SELECT name, repo, origin, owner FROM packages WHERE eco = ? AND lower(name) = lower(?)').bind(eco, name).first();
  if (!row) throw new HttpError(404, `找不到 ${eco}:${name}`);
  if (row.origin === 'watch') {
    // 監控自動加入的：對 repo 有 push 權限的人可以移除（移除後不會再自動加入）
    const { info } = await who(request, row.repo, ua);
    if (!canPush(info)) throw new HttpError(403, `${eco}:${row.name} 是 rupm 監控 GitHub 自動加入的，只有 ${row.repo} 的維護者能移除`);
    await env.DB.batch([
      env.DB.prepare('DELETE FROM packages WHERE eco = ? AND name = ?').bind(eco, row.name),
      env.DB.prepare("INSERT OR REPLACE INTO watch_seen (eco, repo, checked, result) VALUES (?, ?, '9999-12-31T00:00:00.000Z', 'removed by maintainer')").bind(eco, row.repo),
    ]);
    return { ok: true, removed: `${eco}:${row.name}` };
  }
  if (row.origin !== 'user') throw new HttpError(403, `${eco}:${row.name} 是 rupm 自動索引的套件，不能 unpublish`);
  const { login, info } = await who(request, row.repo, ua);
  if (login.toLowerCase() !== String(row.owner || '').toLowerCase() && !canPush(info)) {
    throw new HttpError(403, `${eco}:${row.name} 是 ${row.owner} 收錄的，你（${login}）對 ${row.repo} 也沒有 push 權限`);
  }
  await env.DB.prepare('DELETE FROM packages WHERE eco = ? AND name = ?').bind(eco, row.name).run();
  return { ok: true, removed: `${eco}:${row.name}` };
}

/** GET /api/whoami：確認 token 有效 */
export async function whoami(request, env, ua) {
  const { login } = await who(request, null, ua);
  const { results } = await env.DB.prepare("SELECT eco, name, repo FROM packages WHERE origin = 'user' AND lower(owner) = lower(?) ORDER BY eco, name").bind(login).all();
  return { login, published: results };
}

/** Authorization: Bearer <token> 跟 expected 比對（固定時間，避免從回應時間猜出 token）；expected 沒設定時一律拒絕 */
export function bearerIs(request, expected) {
  const token = (request.headers.get('authorization') || '').replace(/^Bearer\s+/i, '');
  if (!expected || !token || token.length !== expected.length) return false;
  let d = 0;
  for (let i = 0; i < token.length; i++) d |= token.charCodeAt(i) ^ expected.charCodeAt(i);
  return d === 0;
}
