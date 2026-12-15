// rupm 的 Cloudflare Worker（同一份程式碼可 wrangler deploy 到 Cloudflare，也可 rucloud deploy）：
//   GET /api/ecosystems             支援的語言與各自的安裝方式
//   GET /api/search?q=&eco=&limit=  搜尋；eco = lean | cpp | rust | npm | pip | app | all（預設 all）
//                                   src = all | published | unpublished：Rust、npm、Python 要不要加上 GitHub 上還沒發佈的（2.6）
//   GET /api/top?eco=lean|cpp|app   rupm 自己的索引（依星數排序的前 100 名）
//   GET /api/pkg/:eco/:name         單一套件的詳細資料與安裝方式
//   POST /api/publish、DELETE /api/publish/:eco/:name、GET /api/whoami
//                                   使用者收錄自己在 GitHub 上的專案（見 publish.js）
//   GET /api/trending?eco=&limit=   近 30 天安裝最多的；GET /api/new?eco= 最近收錄 / 自動加入的
//   POST /api/stats/install         CLI 安裝成功後回報（匿名，見 trust.js）
//   POST /api/report                回報問題套件；GET /api/reports、DELETE /api/report/:eco/:name（管理者）
//   POST /api/github/webhook        GitHub App 的 webhook：安裝即收錄、push / release 即更新（見 webhook.js）
//   POST /api/builds、GET /api/builds?eco=&name=   建置驗證的結果（見 builds.js、scripts/verify.py）
//   GET /badge/:eco/:name.svg       README 用的徽章
//   GET /api/lean/versions/:name    Lean 套件各版本（tag）的 lean-toolchain（快取一天）
//   GET /api/watch                  監控 GitHub 自動加入索引的狀態（見 watch.js）
//   其他                             靜態檔案（public/，由 Assets 提供）
// Lean、C/C++ 與 Cloudflare 應用（Cloudflare Workers / rucloud）的索引存在 D1（資料來自 public/data/*.json，第一次請求時灌入，版本變了就重灌）；
// Rust / npm / pip 已有完整的套件管理器，直接轉接 crates.io、npm registry、PyPI 的官方 API。

import { publish, unpublish, whoami, HttpError } from './publish.js';
import { watch, watchStatus } from './watch.js';
import * as trust from './trust.js';
import { webhook } from './webhook.js';
import * as builds from './builds.js';
import { LANGS, LANG } from './langs.js';
import { searchAdapter } from './adapter.js';
import * as unpub from './unpub.js';
import { TASKS, validTask, searchHF, topHF, infoHF, searchHFData, topHFData, infoHFData } from './hf.js';

// 領域（2.0）：lib 軟體套件、app 應用、hw 硬體專案、ai AI 模型
export const AREAS = ['lib', 'app', 'hw', 'ai', 'data'];
const ECOSYSTEMS = [
  { id: 'lean', label: 'Lean', tool: 'lake', manifest: 'lakefile.toml', source: 'rupm 索引（Reservoir + GitHub）', indexed: true, category: 'proof', area: 'lib' },
  { id: 'cpp', label: 'C/C++', tool: 'conan / CMake', manifest: 'conanfile.txt', source: 'rupm 索引（GitHub + ConanCenter）', indexed: true, category: 'systems', area: 'lib' },
  { id: 'rust', label: 'Rust', tool: 'cargo', manifest: 'Cargo.toml', source: 'crates.io', category: 'systems', area: 'lib' },
  { id: 'npm', label: 'npm', tool: 'npm', manifest: 'package.json', source: 'registry.npmjs.org', category: 'web', area: 'lib' },
  { id: 'pip', label: 'Python', tool: 'pip', manifest: 'requirements.txt', source: 'pypi.org', category: 'general', area: 'lib' },
  { id: 'app', label: 'Cloudflare', tool: 'rucloud / wrangler', manifest: 'wrangler.jsonc', source: 'rupm 索引（GitHub，含子資料夾）', indexed: true, category: 'web', area: 'app' },
  { id: 'hf', label: 'Hugging Face', tool: 'hf（huggingface_hub）', manifest: 'Hugging Face 快取', source: 'huggingface.co', category: 'ml', area: 'ai' },
  { id: 'dataset', label: '資料集', tool: 'hf（huggingface_hub）', manifest: 'Hugging Face 快取', source: 'huggingface.co/datasets', category: 'ml', area: 'ai' },
  // 語言描述檔（langs/*.toml → scripts/langs.py → src/langs.js）
  ...LANGS.map((l) => ({ id: l.id, label: l.label, tool: l.tool, manifest: l.manifest, source: l.source, indexed: l.kind === 'indexed', category: l.category || 'general', area: l.area || 'lib' })),
];
const INDEXED = ECOSYSTEMS.filter((e) => e.indexed).map((e) => e.id);
const UA = 'rupm (https://rupm.rucloud.cc)';

const json = (data, status = 200) =>
  new Response(JSON.stringify(data), {
    status,
    headers: { 'content-type': 'application/json; charset=utf-8', 'access-control-allow-origin': '*' },
  });

export default {
  // 定時監控 GitHub（wrangler.jsonc 的 triggers.crons），每次輪一種語言
  async scheduled(event, env, ctx) {
    if (env.WATCH === 'off') return;
    ctx.waitUntil((async () => {
      await ensureData(env);
      await trust.pruneSeen(env);
      const r = await watch(env, UA);
      console.log(`rupm watch ${r.eco}：搜到 ${r.searched}、檢查 ${r.checked}、加入 ${r.added.length}${r.added.length ? '（' + r.added.join('、') + '）' : ''}${r.errors.length ? '；錯誤：' + r.errors.join('；') : ''}`);
    })());
  },

  async fetch(request, env) {
    const url = new URL(request.url);
    // /api/v1/... 是 1.0 起的穩定路徑；/api/... 是同一組 API（舊版 CLI 用），兩者永遠相同
    const path = url.pathname.replace(/^\/api\/v1\//, '/api/');
    const badge = path.match(/^\/badge\/([a-z]+)\/(.+)\.svg$/);
    if (badge) {
      await ensureData(env);
      return trust.badge(env, badge[1], decodeURIComponent(badge[2]));
    }
    if (!path.startsWith('/api/')) return env.ASSETS.fetch(request);
    try {
      if (path === '/api/ecosystems') {
        const area = url.searchParams.get('area');
        if (area && !AREAS.includes(area)) return json({ error: `area 只能是 ${AREAS.join('、')}` }, 400);
        return json(area ? ECOSYSTEMS.filter((e) => e.area === area) : ECOSYSTEMS);
      }
      await ensureData(env);
      if (path === '/api/publish' && request.method === 'POST') return json(await publish(request, env, UA));
      const del = path.match(/^\/api\/publish\/([a-z]+)\/(.+)$/);
      if (del && request.method === 'DELETE') return json(await unpublish(request, env, del[1], decodeURIComponent(del[2]), UA));
      if (path === '/api/whoami' && request.method === 'GET') return json(await whoami(request, env, UA));
      if (path === '/api/watch' && request.method === 'GET') return json(await watchStatus(env));
      if (path === '/api/github/webhook' && request.method === 'POST') return json(await webhook(request, env, UA));
      if (path === '/api/builds' && request.method === 'POST') return json(await builds.postBuilds(request, env));
      if (path === '/api/builds' && request.method === 'GET') {
        const limit = Math.min(Math.max(parseInt(url.searchParams.get('limit') || '50', 10) || 50, 1), 500);
        return json(await builds.listBuilds(env, url.searchParams.get('eco'), url.searchParams.get('name'), limit));
      }
      if (path === '/api/stats/install' && request.method === 'POST') return json(await trust.recordInstall(request, env, INDEXED));
      if (path === '/api/report' && request.method === 'POST') return json(await trust.report(request, env, HttpError));
      if (path === '/api/reports' && request.method === 'GET') return json(await trust.listReports(request, env, HttpError));
      const rep = path.match(/^\/api\/report\/([a-z]+)\/(.+)$/);
      if (rep && request.method === 'DELETE') return json(await trust.clearReports(request, env, rep[1], decodeURIComponent(rep[2]), HttpError));
      if (path === '/api/trending' || path === '/api/new') {
        const eco = url.searchParams.get('eco') || 'lean';
        if (!INDEXED.includes(eco)) return json({ error: `只有 ${INDEXED.join('、')}` }, 400);
        const limit = Math.min(Math.max(parseInt(url.searchParams.get('limit') || '20', 10) || 20, 1), 100);
        const results = path === '/api/new' ? await trust.newest(env, eco, limit) : await trust.trending(env, eco, limit);
        return json({ eco, results: results.map(withInstall) });
      }
      if (request.method !== 'GET') return json({ error: 'method not allowed' }, 405);
      if (path === '/api/search') {
        const q = (url.searchParams.get('q') || '').trim();
        const eco = url.searchParams.get('eco') || 'all';
        const limit = Math.min(Math.max(parseInt(url.searchParams.get('limit') || '20', 10) || 20, 1), 100);
        if (!q) return json({ error: '缺少 q' }, 400);
        const scope = url.searchParams.get('in') || 'all';
        if (!trust.SCOPES.includes(scope)) return json({ error: `in 只能是 ${trust.SCOPES.join('、')}` }, 400);
        const task = url.searchParams.get('task') || '';
        if (!validTask(task)) return json({ error: `不認得的任務 ${task}` }, 400);
        // 2.6：Rust、npm、Python 的來源：published 官方 registry、unpublished GitHub 上還沒發佈的、all 兩者；
        // 指定 eco 時預設 all，eco=all 時預設 published（避免每次都用到 GitHub 搜尋的額度）
        const src = url.searchParams.get('src') || (eco === 'all' ? 'published' : 'all');
        if (!unpub.SOURCES.includes(src)) return json({ error: `src 只能是 ${unpub.SOURCES.join('、')}` }, 400);
        // 全部：只搜 area 指定的領域（沒寫等於 all，跟 1.x 一樣搜全部領域；網站一律帶 area），
        // 而且不含轉接 GitHub 搜尋的語言（Go、Julia…），避免每次都用到 GitHub 搜尋的額度；要搜它們請指定 eco
        const area = url.searchParams.get('area') || 'all';
        if (area !== 'all' && !AREAS.includes(area)) return json({ error: `area 只能是 all、${AREAS.join('、')}` }, 400);
        const ecos = eco === 'all'
          // 軟體套件的轉接語言（Go、Julia、Ruby…）要指定才搜，避免每次都用到 GitHub 等外部搜尋的額度；硬體類的 Arduino、PlatformIO 一起搜
          ? ECOSYSTEMS.filter((e) => (area === 'all' || e.area === area) && (!(LANG[e.id] && LANG[e.id].search) || e.area !== 'lib')).map((e) => e.id)
          : [eco];
        if (ecos.some((e) => !ECOSYSTEMS.find((x) => x.id === e))) return json({ error: `不支援的 eco：${eco}` }, 400);
        const parts = await Promise.all(ecos.map((e) => search(env, e, q, limit, scope, task, src).catch((err) => ({ eco: e, error: String(err.message || err), results: [] }))));
        return json({ q, in: scope, src, ...(eco === 'all' ? { area } : {}), results: parts });
      }
      if (path === '/api/tasks') return json(TASKS);
      if (path === '/api/top') {
        const eco = url.searchParams.get('eco') || 'lean';
        if (eco === 'hf') {
          // AI 模型：Hugging Face 的熱門（trending），可用 task 過濾
          const task = url.searchParams.get('task') || '';
          return json({ eco, results: (await topHF(50, task, UA)).map(withInstall) });
        }
        if (eco === 'dataset') {
          const task = url.searchParams.get('task') || '';
          return json({ eco, results: (await topHFData(50, task, UA)).map(withInstall) });
        }
        if (LANG[eco] && LANG[eco].search && LANG[eco].area !== 'lib' && !INDEXED.includes(eco)) {
          // 硬體類的轉接語言（Arduino、PlatformIO）：registry 依熱門度排序的前 50 個
          return json({ eco, results: (await searchAdapter(env, LANG[eco], '', 50, UA)).map(withInstall) });
        }
        if (!INDEXED.includes(eco)) return json({ error: `top 只有 ${INDEXED.join('、')}` }, 400);
        const { results } = await env.DB.prepare('SELECT data FROM packages WHERE eco = ? ORDER BY stars DESC').bind(eco).all();
        return json({ eco, results: results.map((r) => JSON.parse(r.data)) });
      }
      const lv = path.match(/^\/api\/lean\/versions\/(.+)$/);
      if (lv) {
        const v = await leanVersions(env, decodeURIComponent(lv[1]));
        return v ? json(v) : json({ error: '找不到套件' }, 404);
      }
      const m = path.match(/^\/api\/pkg\/([a-z]+)\/(.+)$/);
      if (m) {
        const pkg = await info(env, m[1], decodeURIComponent(m[2]));
        return pkg ? json(pkg) : json({ error: '找不到套件' }, 404);
      }
      return json({ error: 'not found' }, 404);
    } catch (err) {
      if (err instanceof HttpError) return json({ error: err.message, ...err.extra }, err.status);
      return json({ error: String(err.message || err) }, 500);
    }
  },
};

// ---------------------------------------------------------------- D1 索引

let loaded = null; // 這個 isolate 已確認過的資料版本

async function ensureData(env) {
  if (loaded) return;
  const db = env.DB;
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS packages (eco TEXT NOT NULL, name TEXT NOT NULL, repo TEXT NOT NULL,
      description TEXT NOT NULL DEFAULT '', stars INTEGER NOT NULL DEFAULT 0, topics TEXT NOT NULL DEFAULT '',
      data TEXT NOT NULL, PRIMARY KEY (eco, name))`),
    db.prepare('CREATE INDEX IF NOT EXISTS packages_stars ON packages (eco, stars DESC)'),
    db.prepare('CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)'),
    db.prepare(`CREATE TABLE IF NOT EXISTS watch_seen (eco TEXT NOT NULL, repo TEXT NOT NULL, checked TEXT NOT NULL,
      result TEXT NOT NULL, PRIMARY KEY (eco, repo))`),
  ]);
  await db.batch([...trust.TABLES, builds.TABLE].map((t) => db.prepare(t)));
  // 使用者收錄（origin = 'user'）的欄位；舊的資料庫補上
  for (const col of ["origin TEXT NOT NULL DEFAULT 'index'", 'owner TEXT']) {
    try { await db.prepare(`ALTER TABLE packages ADD COLUMN ${col}`).run(); } catch { /* 已經有了 */ }
  }
  for (const eco of INDEXED) {
    const res = await env.ASSETS.fetch(new Request(`https://assets.local/data/${eco}.json`));
    if (!res.ok) continue;
    const doc = await res.json();
    const row = await db.prepare('SELECT value FROM meta WHERE key = ?').bind(`generated:${eco}`).first();
    if (row && row.value === doc.generated) continue;
    // 只換自動索引的部分；名稱被使用者收錄的套件佔走的就跳過（INSERT OR IGNORE）。
    // 監控加入的（origin = 'watch'）如果新的索引也有，就讓給索引
    const stmts = [db.prepare("DELETE FROM packages WHERE eco = ? AND origin = 'index'").bind(eco)];
    for (const p of doc.packages) {
      stmts.push(db.prepare("DELETE FROM packages WHERE eco = ? AND origin = 'watch' AND (lower(name) = lower(?) OR (lower(repo) = lower(?) AND coalesce(json_extract(data, '$.path'), '') = ?))")
        .bind(eco, p.name, p.repo, p.path || ''));
      stmts.push(db.prepare('INSERT OR IGNORE INTO packages (eco, name, repo, description, stars, topics, data) VALUES (?, ?, ?, ?, ?, ?, ?)')
        .bind(eco, p.name, p.repo, p.description || '', p.stars || 0, (p.topics || []).join(' '), JSON.stringify(p)));
    }
    stmts.push(db.prepare('INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)').bind(`generated:${eco}`, doc.generated));
    await db.batch(stmts);
  }
  loaded = true;
}

const searchIndex = (env, eco, q, limit, scope) => trust.searchIndex(env, eco, q, limit, withInstall, scope);

// ---------------------------------------------------------------- 官方 registry

async function getJson(url) {
  const res = await fetch(url, { headers: { 'user-agent': UA, accept: 'application/json' } });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`${new URL(url).host} 回應 ${res.status}`);
  return res.json();
}

async function search(env, eco, q, limit, scope = 'all', task = '', src = 'published') {
  if (INDEXED.includes(eco)) return { eco, results: await searchIndex(env, eco, q, limit, scope) };
  const ts = trust.terms(q);
  const n = scope === 'all' ? limit : Math.min(limit * 3, 100);
  const inScope = (r) => r.filter((p) => trust.inScope(p, ts, scope)).slice(0, limit);
  if (!unpub.ECOS.includes(eco) || src === 'published') {
    // 轉接的語言：官方 registry 的搜尋；指定範圍時多拿一些，再過濾掉範圍外的
    return { eco, results: inScope(await searchRegistry(env, eco, q, n, task)) };
  }
  // 2.6：加上 GitHub 上還沒發佈的（GitHub 失敗時只回官方 registry 的，並附上錯誤）
  const [reg, gh] = await Promise.all([
    src === 'all' ? searchRegistry(env, eco, q, n, task) : [],
    unpub.searchUnpublished(env, eco, q, Math.min(n, 30), UA).then((r) => ({ r }), (err) => ({ r: [], error: String(err.message || err) })),
  ]);
  const out = { eco, results: [...inScope(reg), ...inScope(gh.r.map(withInstall))] };
  if (gh.error) out.github_error = gh.error;
  return out;
}

async function searchRegistry(env, eco, q, limit, task = '') {
  let results = [];
  if (eco === 'hf') {
    results = (await searchHF(q, limit, task, UA)).map(withInstall);
  } else if (eco === 'dataset') {
    results = (await searchHFData(q, limit, task, UA)).map(withInstall);
  } else if (eco === 'rust') {
    const d = await getJson(`https://crates.io/api/v1/crates?q=${encodeURIComponent(q)}&per_page=${limit}`);
    results = (d?.crates || []).map(crate);
  } else if (eco === 'npm') {
    const d = await getJson(`https://registry.npmjs.org/-/v1/search?text=${encodeURIComponent(q)}&size=${limit}`);
    results = (d?.objects || []).map((o) => npmPkg(o.package, o.downloads));
  } else if (eco === 'pip') {
    // PyPI 沒有搜尋 API：查完全同名的套件（名稱正規化：大小寫、- _ . 視為相同）
    const d = await getJson(`https://pypi.org/pypi/${encodeURIComponent(q.replace(/[-_.]+/g, '-'))}/json`);
    results = d ? [pypi(d)] : [];
  } else if (LANG[eco] && LANG[eco].search) {
    results = (await searchAdapter(env, LANG[eco], q, limit, UA)).map(withInstall);
  }
  return results;
}

const crate = (c) => withInstall({
  eco: 'rust', name: c.name, description: c.description || '', version: c.max_stable_version || c.max_version || c.newest_version,
  downloads: c.downloads, homepage: c.homepage || c.documentation || '', repository: c.repository || '',
  url: `https://crates.io/crates/${c.name}`,
});

const npmPkg = (p, downloads) => withInstall({
  eco: 'npm', name: p.name, description: p.description || '', version: p.version,
  downloads: downloads?.monthly, homepage: p.links?.homepage || '', repository: p.links?.repository || '',
  url: `https://www.npmjs.com/package/${p.name}`,
});

const pypi = (d) => withInstall({
  eco: 'pip', name: d.info.name, description: d.info.summary || '', version: d.info.version,
  homepage: d.info.home_page || d.info.project_urls?.Homepage || '', repository: d.info.project_urls?.Source || '',
  license: d.info.license_expression || (d.info.license && d.info.license.length < 40 ? d.info.license : '') || '',
  url: d.info.package_url || `https://pypi.org/project/${d.info.name}/`,
});

async function info(env, eco, name) {
  if (INDEXED.includes(eco)) {
    let row = await env.DB.prepare('SELECT data FROM packages WHERE eco = ? AND (lower(name) = lower(?) OR lower(repo) = lower(?))')
      .bind(eco, name, name).first();
    if (!row && eco === 'app' && name.split('/').length > 2) {
      // owner/repo/子資料夾
      const [owner, repo, ...rest] = name.split('/');
      row = await env.DB.prepare("SELECT data FROM packages WHERE eco = 'app' AND lower(repo) = lower(?) AND json_extract(data, '$.path') = ?")
        .bind(`${owner}/${repo}`, rest.join('/')).first();
    }
    if (row) {
      const p = JSON.parse(row.data);
      const reports = await trust.reportCount(env, eco, p.name);
      return withInstall({ ...p, installs: await trust.installStats(env, eco, p.name), reports, hidden: reports >= trust.REPORT_HIDE });
    }
    if (eco === 'lean' && name.includes('/')) return reservoir(name);
    return null;
  }
  if (eco === 'hf') {
    const m = await infoHF(name, UA);
    return m && withInstall(m);
  }
  if (eco === 'dataset') {
    const d = await infoHFData(name, UA);
    return d && withInstall(d);
  }
  if (unpub.ECOS.includes(eco) && /^[\w.-]+\/[\w.-]+$/.test(name)) {
    // 2.6：owner/repo 是 GitHub 上的套件（npm 的 scope 一定是 @ 開頭，不會混淆）
    const p = await unpub.infoUnpublished(env, eco, name, UA);
    return p && withInstall(p);
  }
  if (eco === 'rust') {
    const d = await getJson(`https://crates.io/api/v1/crates/${encodeURIComponent(name)}`);
    return d && crate(d.crate);
  }
  if (eco === 'npm') {
    const d = await getJson(`https://registry.npmjs.org/${name.replace('/', '%2F')}/latest`);
    return d && npmPkg({ ...d, links: { homepage: d.homepage, repository: d.repository?.url } });
  }
  if (eco === 'pip') {
    const d = await getJson(`https://pypi.org/pypi/${encodeURIComponent(name)}/json`);
    return d && pypi(d);
  }
  if (LANG[eco]) {
    // 轉接的語言：用名稱搜尋，挑名稱完全相同的那一筆補上說明、版本等
    if (LANG[eco].search) {
      try {
        const hits = await searchAdapter(env, LANG[eco], name, 20, UA);
        const hit = hits.find((h) => h.name.toLowerCase() === name.toLowerCase());
        if (hit) return withInstall(hit);
      } catch { /* 搜尋失敗：只回名稱與安裝指令 */ }
    }
    return withInstall({ eco, name, description: '' });
  }
  return null;
}

// 不在 rupm 索引裡的 Lean 套件：查 Reservoir（owner/name）
async function reservoir(full) {
  const d = await getJson(`https://reservoir.lean-lang.org/api/v1/packages/${full.split('/').map(encodeURIComponent).join('/')}`);
  if (!d) return null;
  const src = (d.sources || []).find((s) => s.type === 'git') || {};
  return withInstall({
    eco: 'lean', name: d.name, repo: src.fullName || d.fullName, description: d.description || '', stars: d.stars || 0,
    license: d.license || '', homepage: d.homepage || '', topics: d.keywords || [], branch: src.defaultBranch || 'main',
    reservoir: true, install: { lake: d.name, scope: d.owner, git: src.gitUrl, rev: src.defaultBranch || 'main' },
  });
}

// ---------------------------------------------------------------- 安裝方式

function withInstall(p) {
  const i = p.install || {};
  let cmd = `rupm install ${p.eco}:${p.name}`;
  let snippet = '';
  let file = '';
  if (p.unpublished) {
    // 2.6：GitHub 上還沒發佈的套件，直接從 GitHub 安裝
    ({ file, snippet } = unpub.installSnippet(p.eco, p.repo || p.name, p.package));
  } else if (p.eco === 'lean') {
    file = 'lakefile.toml';
    snippet = i.scope
      ? `[[require]]\nname = "${i.lake}"\nscope = "${i.scope}"`
      : `[[require]]\nname = "${i.lake}"\ngit = "${i.git}"\nrev = "${i.rev}"${i.subDir ? `\nsubDir = "${i.subDir}"` : ''}`;
  } else if (p.eco === 'cpp') {
    if (i.conan) {
      file = 'conanfile.txt';
      snippet = `[requires]\n${i.conan}\n\n[generators]\nCMakeDeps\nCMakeToolchain`;
    } else {
      file = 'cmake/rupm-deps.cmake';
      const id = p.name.replace(/[^A-Za-z0-9_]/g, '_');
      snippet = `include(FetchContent)\nFetchContent_Declare(${id}\n  GIT_REPOSITORY ${i.git}\n  GIT_TAG ${i.tag}\n  GIT_SHALLOW TRUE${i.subdir ? `\n  SOURCE_SUBDIR ${i.subdir}` : ''})\nFetchContent_MakeAvailable(${id})`;
    }
  } else if (p.eco === 'app') {
    file = 'rucloud deploy';
    const dir = p.name;
    snippet = i.path
      ? `git clone --depth 1 --filter=blob:none --sparse ${i.git} ${dir}-src\ngit -C ${dir}-src sparse-checkout set ${i.path}\nmv ${dir}-src/${i.path} ${dir} && rm -rf ${dir}-src\n`
      : `git clone --depth 1 ${i.git} ${dir}\n`;
    snippet += `cd ${dir}\nrucloud deploy . --app ${p.name}     # 或 npx wrangler deploy（Cloudflare）`;
  } else if (p.eco === 'hf') {
    // AI 模型：hf download 到 Hugging Face 的共用快取（~/.cache/huggingface）；rupm install 另外在 rupm.lock 記下 commit
    file = 'Hugging Face 快取';
    const def = (p.gguf_files || []).find((f) => f.quant === p.gguf_default);
    snippet = def
      // GGUF：只下載一個量化版本，交給 llama.cpp
      ? `hf download ${p.name} ${def.parts > 1 ? `--include "${def.file.replace(/-00001-of-\d+\.gguf$/i, '-*.gguf')}"` : def.file}${p.sha ? ` --revision ${p.sha}` : ''}\n# llama.cpp 直接用：llama-server -hf ${p.name}:${def.quant}`
      : `hf download ${p.name}${p.sha ? ` --revision ${p.sha}` : ''}\n# 或放進專案：hf download ${p.name} --local-dir models/${String(p.name).split('/').pop()}\n# Python：from huggingface_hub import snapshot_download; snapshot_download("${p.name}")`;
  } else if (p.eco === 'dataset') {
    file = 'Hugging Face 快取';
    snippet = `hf download --repo-type dataset ${p.name}${p.sha ? ` --revision ${p.sha}` : ''}\n# Python：from datasets import load_dataset; load_dataset("${p.name}")`;
  } else if (p.eco === 'rust') {
    file = 'Cargo.toml';
    snippet = `cargo add ${p.name}`;
  } else if (p.eco === 'npm') {
    file = 'package.json';
    snippet = `npm install ${p.name}`;
  } else if (p.eco === 'pip') {
    file = 'requirements.txt';
    snippet = `pip install ${p.name}`;
  } else if (LANG[p.eco]) {
    const l = LANG[p.eco];
    const li = l.install || {};
    const git = i.git || (p.repo ? `https://github.com/${p.repo}` : '');
    const dep = l.kind === 'adapter' ? String(p.name) : String(p.name).split('/').pop();
    const fill = (t, version) => String(t).replace(/\{(\w+)\}/g, (m, k) => ({ name: dep, repo: p.repo || '', git, version, rev: version, commit: version }[k] ?? m));
    file = l.manifest;
    if (li.style === 'toml') {
      snippet = `[${li.table || 'dependencies'}]\n${dep} = ${fill(git.startsWith('https://github.com/') ? li.entry : li.entry_git || li.entry, p.version || '<版本>')}`;
    } else if (li.style === 'app') {
      // 應用：下載整個（子）資料夾，再照描述檔的 setup、hints 跑起來
      const dir = fill(li.dir || '{name}', '');
      const sub = i.subdir || p.path || '';
      snippet = sub
        ? `git clone --depth 1 --filter=blob:none --sparse ${git} ${dir}-src\ngit -C ${dir}-src sparse-checkout set ${sub}\nmv ${dir}-src/${sub} ${dir} && rm -rf ${dir}-src`
        : `git clone --depth 1 ${git} ${dir}`;
      if (li.setup && li.setup.length) snippet += `\ncd ${dir} && ${li.setup.join(' ')}`;
      const open = li.open && li.open.length ? `${dir}/${li.open[li.open.length - 1]}` : dir;
      for (const h of li.hints || []) snippet += `\n# ${h.replaceAll('{dir}', dir).replaceAll('{open}', open)}`;
      for (const [f, h] of Object.entries(li.hints_if || {})) snippet += `\n# （有 ${f} 時）${h.replaceAll('{dir}', dir)}`;
    } else if (li.style === 'vendor') {
      snippet = `git clone --depth 1 ${git} ${fill(li.dir || 'vendor/{name}', '')}`;
    } else if (li.command) {
      const c = !p.version && li.command_latest ? li.command_latest : li.command;
      snippet = c.map((x) => fill(x, p.version || li.latest || '<版本>')).map((x) => (/\s/.test(x) ? `'${x}'` : x)).join(' ');
    }
  }
  return { ...p, rupm: cmd, manifest: file, snippet };
}

// ---------------------------------------------------------------- Lean 版本相容

/** tag 的版本號：v4.20.0 → [4,20,0]；rc / nightly 等是預覽版 */
export function tagVersion(tag) {
  const m = String(tag).match(/^[A-Za-z_\-./]*?(\d+(?:\.\d+)*)(.*)$/);
  if (!m) return null;
  const nums = m[1].split('.').map(Number);
  if (nums[0] >= 1000) return null;
  const pre = /(rc|alpha|beta|pre|nightly|dev|snapshot)/i.test(tag);
  return { nums, pre };
}

function cmpVersion(a, b) {
  if (a.pre !== b.pre) return a.pre ? -1 : 1;
  for (let i = 0; i < Math.max(a.nums.length, b.nums.length); i++) {
    const d = (a.nums[i] || 0) - (b.nums[i] || 0);
    if (d) return d;
  }
  return 0;
}

const LEAN_VERSIONS_TTL = 864e5;
const LEAN_VERSIONS_MAX = 15;

async function leanVersions(env, name) {
  const row = await env.DB.prepare("SELECT data FROM packages WHERE eco = 'lean' AND lower(name) = lower(?)").bind(name).first();
  if (!row) return null;
  const p = JSON.parse(row.data);
  const sub = (p.install && p.install.subDir) || p.path || '';
  const key = `leanv:${p.repo}/${sub}`;
  const cached = await env.DB.prepare('SELECT value FROM meta WHERE key = ?').bind(key).first();
  if (cached) {
    const c = JSON.parse(cached.value);
    if (Date.now() - new Date(c.at) < LEAN_VERSIONS_TTL) return c;
  }
  const headers = { 'user-agent': UA, accept: 'application/vnd.github+json' };
  if (env.GITHUB_TOKEN) headers.authorization = `Bearer ${env.GITHUB_TOKEN}`;
  const res = await fetch(`https://api.github.com/repos/${p.repo}/tags?per_page=100`, { headers });
  const tags = res.ok ? await res.json() : [];
  const toolchain = async (ref) => {
    for (const f of sub ? [`${sub}/lean-toolchain`, 'lean-toolchain'] : ['lean-toolchain']) {
      const r = await fetch(`https://raw.githubusercontent.com/${p.repo}/${encodeURIComponent(ref)}/${f}`, { headers: { 'user-agent': UA } });
      if (r.ok) return (await r.text()).trim();
    }
    return null;
  };
  const sorted = tags
    .map((t) => ({ tag: t.name, commit: t.commit && t.commit.sha, v: tagVersion(t.name) }))
    .filter((t) => t.v)
    .sort((a, b) => cmpVersion(b.v, a.v))
    .slice(0, LEAN_VERSIONS_MAX);
  const versions = await Promise.all(sorted.map(async (t) => ({ tag: t.tag, commit: t.commit, toolchain: await toolchain(t.tag) })));
  const out = { name: p.name, repo: p.repo, subDir: sub, at: new Date().toISOString(), head: await toolchain('HEAD'), versions };
  if (res.ok) await env.DB.prepare('INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)').bind(key, JSON.stringify(out)).run();
  return out;
}
