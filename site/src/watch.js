// 監控 GitHub：定時（wrangler 的 triggers.crons）搜尋最近有更新的 Lean、C/C++、Cloudflare 應用專案，
// 確認結構（lakefile / CMakeLists.txt / wrangler 設定）後自動加入 rupm 索引（origin = 'watch'）。
//
// - 每次執行只處理一種語言（lean → cpp → app 輪流），每次最多檢查 WATCH_MAX 個新 repo，
//   這樣一次執行的對外請求（subrequest）不會超過 Cloudflare 免費方案的 50 個。
// - 檢查過的 repo 記在 watch_seen，不合格的 WATCH_RECHECK_DAYS 天內不再檢查。
// - 已經收錄的（自動索引、使用者收錄、先前監控加入的）不重複加入；監控加入的會順便更新星數與說明。
// - 名稱被佔走時改用 GitHub 位址（owner/repo）當名稱，跟 rupm publish --github 一樣。
// - 專案的維護者之後用 rupm publish 收錄，會接手這筆記錄（origin 改成 user）。
//
// 設定（wrangler vars / secrets，都可省略）：
//   GITHUB_TOKEN        GitHub token（沒有也能跑，但搜尋 API 每分鐘只有 10 次）
//   WATCH               設成 off 就停用
//   WATCH_MAX           每次最多檢查幾個新 repo（預設 10）
//   WATCH_DAYS          只看最近幾天有 push 的 repo（預設 30）
//   WATCH_RECHECK_DAYS  不合格的 repo 幾天後再檢查（預設 30）
//   GITHUB_API          GitHub API 位址（測試用）

import { inspect, NAME_RE } from './publish.js';
import { lookalike } from './trust.js';
import { LANGS } from './langs.js';

const WATCHED_LANGS = LANGS.filter((l) => l.kind === 'indexed' && l.watch);
export const WATCH_ECOS = ['lean', 'cpp', 'app', ...WATCHED_LANGS.map((l) => l.id)];

// 每種語言的 GitHub 搜尋條件（{since} 換成日期）與最低星數
export const QUERIES = {
  lean: { stars: 3, q: ['language:Lean pushed:>={since}'] },
  cpp: {
    stars: 30,
    q: [
      'topic:cpp-library pushed:>={since}',
      'topic:header-only pushed:>={since}',
      'topic:c-library pushed:>={since}',
    ],
  },
  app: {
    stars: 2,
    q: [
      'topic:cloudflare-workers pushed:>={since}',
      'topic:rucloud pushed:>={since}',
      'topic:cloudflare-worker pushed:>={since}',
    ],
  },
};

// 描述檔語言的 [watch]
for (const l of WATCHED_LANGS) QUERIES[l.id] = { stars: l.watch.stars || 1, q: l.watch.queries || [] };

// 不是函式庫的 C/C++ 專案（教學、清單…）
const NOT_LIB = /\b(awesome|tutorial|interview|leetcode|course|book|examples?)\b/i;

const num = (v, d) => {
  const n = parseInt(v, 10);
  return Number.isFinite(n) && n > 0 ? n : d;
};

async function ghSearch(env, q, ua) {
  const api = (env.GITHUB_API || 'https://api.github.com').replace(/\/$/, '');
  const headers = { 'user-agent': ua, accept: 'application/vnd.github+json' };
  if (env.GITHUB_TOKEN) headers.authorization = `Bearer ${env.GITHUB_TOKEN}`;
  const res = await fetch(`${api}/search/repositories?q=${encodeURIComponent(q)}&sort=updated&order=desc&per_page=50`, { headers });
  if (!res.ok) throw new Error(`GitHub 搜尋回應 ${res.status}：${q}`);
  return (await res.json()).items || [];
}

async function ensureTables(db) {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS watch_seen (eco TEXT NOT NULL, repo TEXT NOT NULL, checked TEXT NOT NULL,
      result TEXT NOT NULL, PRIMARY KEY (eco, repo))`),
    db.prepare('CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)'),
  ]);
}

const getMeta = async (db, key) => (await db.prepare('SELECT value FROM meta WHERE key = ?').bind(key).first())?.value ?? null;
const setMeta = (db, key, value) => db.prepare('INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)').bind(key, value).run();

/** 下一個要處理的語言 */
async function nextEco(db) {
  const last = await getMeta(db, 'watch:next');
  const i = Math.max(WATCH_ECOS.indexOf(last), 0);
  await setMeta(db, 'watch:next', WATCH_ECOS[(i + 1) % WATCH_ECOS.length]);
  return WATCH_ECOS[i];
}

/** 選名稱：預設名稱沒被用就用它，否則用 owner/repo */
async function chooseName(db, eco, rec) {
  const want = rec.defaultName;
  if (want && NAME_RE.test(want) && !(await lookalike(db, eco, want, rec.repo))) {
    const taken = await db.prepare('SELECT 1 FROM packages WHERE eco = ? AND lower(name) = lower(?)').bind(eco, want).first();
    if (!taken) return want;
  }
  const taken = await db.prepare('SELECT 1 FROM packages WHERE eco = ? AND lower(name) = lower(?)').bind(eco, rec.repo).first();
  return taken ? null : rec.repo;
}

/**
 * 跑一輪監控。eco 省略就輪到誰做誰。回傳這一輪的摘要（也存在 meta 的 watch:last:<eco>）。
 */
export async function watch(env, ua, eco) {
  const db = env.DB;
  await ensureTables(db);
  eco = eco || (await nextEco(db));
  const cfg = QUERIES[eco];
  if (!cfg) throw new Error(`不能監控 ${eco}`);
  const max = num(env.WATCH_MAX, 10);
  const days = num(env.WATCH_DAYS, 30);
  const recheck = num(env.WATCH_RECHECK_DAYS, 30);
  const now = new Date();
  const since = new Date(now - days * 864e5).toISOString().slice(0, 10);
  const report = { eco, at: now.toISOString(), searched: 0, refreshed: 0, checked: 0, added: [], rejected: [], errors: [] };

  // 1. 搜尋候選（各個查詢合併、去重）
  const found = new Map();
  for (const tpl of cfg.q) {
    const q = `${tpl.replaceAll('{since}', since)} stars:>=${cfg.stars} fork:false archived:false`;
    try {
      for (const r of await ghSearch(env, q, ua)) if (!found.has(r.full_name.toLowerCase())) found.set(r.full_name.toLowerCase(), r);
    } catch (err) {
      report.errors.push(String(err.message || err));
    }
  }
  report.searched = found.size;

  // 2. 已經在索引裡的：監控加入的就更新星數、說明；其他略過
  const candidates = [];
  for (const r of found.values()) {
    const row = await db.prepare("SELECT name, origin, data FROM packages WHERE eco = ? AND lower(repo) = lower(?) AND coalesce(json_extract(data, '$.path'), '') = ''")
      .bind(eco, r.full_name).first();
    if (row) {
      if (row.origin === 'watch') {
        const data = { ...JSON.parse(row.data), stars: r.stargazers_count || 0, description: (r.description || '').trim(), topics: r.topics || [], updated: (r.pushed_at || '').slice(0, 10) };
        await db.prepare('UPDATE packages SET stars = ?, description = ?, topics = ?, data = ? WHERE eco = ? AND name = ?')
          .bind(data.stars, data.description, data.topics.join(' '), JSON.stringify(data), eco, row.name).run();
        report.refreshed++;
      }
      continue;
    }
    const seen = await db.prepare('SELECT checked FROM watch_seen WHERE eco = ? AND lower(repo) = lower(?)').bind(eco, r.full_name).first();
    if (seen && now - new Date(seen.checked) < recheck * 864e5) continue;
    candidates.push(r);
  }

  // 3. 檢查候選（星數多的先），合格就加入
  candidates.sort((a, b) => (b.stargazers_count || 0) - (a.stargazers_count || 0));
  for (const r of candidates.slice(0, max)) {
    report.checked++;
    let result;
    try {
      if (r.private || r.fork || r.archived) throw new Error('私有、fork 或已封存');
      if (eco === 'cpp' && (NOT_LIB.test(r.name) || NOT_LIB.test(r.description || ''))) throw new Error('看起來不是函式庫');
      const branch = r.default_branch || 'main';
      const rec = await inspect(eco, r.full_name, r, branch, '', ua);
      const name = await chooseName(db, eco, rec);
      if (!name) throw new Error('名稱與 GitHub 位址都已被使用');
      delete rec.defaultName;
      const data = { ...rec, name, origin: 'watch', discovered: now.toISOString() };
      await db.prepare('INSERT INTO packages (eco, name, repo, description, stars, topics, data, origin, owner) VALUES (?, ?, ?, ?, ?, ?, ?, ?, NULL)')
        .bind(eco, name, rec.repo, rec.description || '', rec.stars || 0, (rec.topics || []).join(' '), JSON.stringify(data), 'watch').run();
      report.added.push(`${eco}:${name}`);
      result = 'added';
    } catch (err) {
      result = String(err.message || err).slice(0, 200);
      report.rejected.push(`${r.full_name}：${result}`);
    }
    await db.prepare('INSERT OR REPLACE INTO watch_seen (eco, repo, checked, result) VALUES (?, ?, ?, ?)')
      .bind(eco, r.full_name, now.toISOString(), result).run();
  }

  await setMeta(db, `watch:last:${eco}`, JSON.stringify(report));
  return report;
}

/** GET /api/watch：各語言最近一輪的摘要，以及最近自動加入的套件 */
export async function watchStatus(env) {
  const db = env.DB;
  await ensureTables(db);
  const last = {};
  for (const eco of WATCH_ECOS) {
    const v = await getMeta(db, `watch:last:${eco}`);
    last[eco] = v ? JSON.parse(v) : null;
  }
  const { results } = await db.prepare("SELECT eco, name, repo, stars, json_extract(data, '$.discovered') AS discovered FROM packages WHERE origin = 'watch' ORDER BY discovered DESC LIMIT 50").all();
  const count = await db.prepare("SELECT count(*) AS n FROM packages WHERE origin = 'watch'").first();
  return { enabled: env.WATCH !== 'off', total: count ? count.n : 0, last, recent: results };
}
