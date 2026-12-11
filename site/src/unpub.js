// 2.6：GitHub 上還沒發佈到官方 registry 的套件（Rust、npm、Python）。
//
// 搜尋 GitHub 上該語言的 repo（依星數），讀根目錄的 manifest（Cargo.toml、package.json、pyproject.toml / setup.py）
// 取得套件名稱，再問官方 registry：
// - 同名套件存在，而且 registry 記的 repo 就是這個 repo（或沒記 repo）→ 已發佈，略過（官方搜尋本來就會列出）
// - 沒有同名套件，或同名套件是別的 repo 的 → 未發佈，可以直接從 GitHub 安裝
// manifest 不在根目錄、`private: true` 的 package.json（應用不是套件）、Cargo.toml 只有 [workspace] 或只有執行檔的都略過。
//
// 結果在記憶體快取 10 分鐘：GitHub 搜尋沒有 token 時每分鐘只有 10 次。

export const ECOS = ['rust', 'npm', 'pip'];
export const SOURCES = ['all', 'published', 'unpublished'];

const LANGS = { rust: ['Rust'], npm: ['JavaScript', 'TypeScript'], pip: ['Python'] };
const FILES = { rust: ['Cargo.toml'], npm: ['package.json'], pip: ['pyproject.toml', 'setup.py'] };

// ---------------------------------------------------------------- manifest

/** TOML 某個 table（[package]、[project]、[tool.poetry]）裡的 name */
function tomlName(text, table) {
  let inTable = false;
  for (const raw of String(text).split(/\r?\n/)) {
    const line = raw.trim();
    const h = line.match(/^\[([^\]]+)\]$/);
    if (h) { inTable = h[1].trim() === table; continue; }
    if (!inTable) continue;
    const m = line.match(/^name\s*=\s*["']([^"']+)["']/);
    if (m) return m[1];
  }
  return null;
}

export const cargoName = (t) => tomlName(t, 'package');

export function packageJsonName(t) {
  try {
    const j = JSON.parse(t);
    if (!j || j.private === true || typeof j.name !== 'string' || !j.name) return null;
    // 桌面應用（Electron）不是套件；套件會寫 exports、module、types、files 或 bin 其中之一
    if ((j.dependencies && j.dependencies.electron) || (j.devDependencies && j.devDependencies.electron)) return null;
    if (!['exports', 'module', 'types', 'typings', 'files', 'bin'].some((k) => j[k])) return null;
    return j.name;
  } catch { return null; }
}

export const pyprojectName = (t) => tomlName(t, 'project') || tomlName(t, 'tool.poetry');

export function setupPyName(t) {
  const m = String(t).match(/\bname\s*=\s*["']([A-Za-z0-9][\w.-]*)["']/);
  // pre-commit hook 的 repo 常用的佔位名稱，不是真正的套件
  return m && m[1] !== 'pre_commit_placeholder_package' ? m[1] : null;
}

const PARSE = { 'Cargo.toml': cargoName, 'package.json': packageJsonName, 'pyproject.toml': pyprojectName, 'setup.py': setupPyName };

/** 網址裡的 GitHub repo：[owner, repo]（小寫）；不是 GitHub 就回 null */
export function githubOf(url) {
  const m = String(url || '').toLowerCase().match(/github\.com[/:]([\w.-]+)\/([\w.-]+?)(?:\.git)?(?:[/#?]|$)/);
  return m ? [m[1], m[2]] : null;
}

/** registry 記的 repo 是不是這個 GitHub repo。repo 常會改名或轉移（GitHub 會自動轉址），
 *  所以擁有者相同、或 repo 名稱相同，都算同一個專案 */
export function sameRepo(url, full) {
  const g = githubOf(url);
  if (!g) return false;
  const [o, r] = full.toLowerCase().split('/');
  return g[0] === o || g[1] === r;
}

// ---------------------------------------------------------------- 安裝指令

export function installSnippet(eco, full, pkg) {
  const git = `https://github.com/${full}`;
  if (eco === 'rust') return { file: 'Cargo.toml', snippet: `cargo add --git ${git}${pkg ? ` ${pkg}` : ''}` };
  if (eco === 'npm') return { file: 'package.json', snippet: `npm install github:${full}` };
  return { file: 'requirements.txt', snippet: `pip install git+${git}\n# requirements.txt：${pkg || full.split('/')[1]} @ git+${git}` };
}

// ---------------------------------------------------------------- 搜尋

const cache = new Map();
const TTL = 10 * 60 * 1000;

function cached(key) {
  const c = cache.get(key);
  return c && Date.now() - c.t < TTL ? c.v : undefined;
}
function remember(key, v) {
  if (cache.size > 300) cache.delete(cache.keys().next().value);
  cache.set(key, { t: Date.now(), v });
  return v;
}

async function getJson(url, ua, headers = {}) {
  const res = await fetch(url, { headers: { 'user-agent': ua, accept: 'application/json', ...headers } });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`${new URL(url).host} 回應 ${res.status}`);
  return res.json();
}

async function getText(url, ua) {
  const res = await fetch(url, { headers: { 'user-agent': ua } });
  return res.ok ? res.text() : null;
}

/** 讀根目錄的 manifest，回傳套件名稱（不是套件就回 null） */
async function manifestName(eco, full, branch, ua) {
  for (const f of FILES[eco]) {
    const t = await getText(`https://raw.githubusercontent.com/${full}/${encodeURIComponent(branch || 'HEAD')}/${f}`, ua);
    if (t == null) continue;
    const name = PARSE[f](t);
    // Rust：只有執行檔（沒有 [lib]、也沒有 src/lib.rs）的不能 cargo add
    if (name && f === 'Cargo.toml' && !/^\s*\[lib\]/m.test(t)
      && (await getText(`https://raw.githubusercontent.com/${full}/${encodeURIComponent(branch || 'HEAD')}/src/lib.rs`, ua)) == null) return null;
    return name;
  }
  return null;
}

/** 這個名稱在官方 registry 上是不是這個 repo 發佈的 */
export async function isPublished(eco, name, full, ua) {
  let repos = [];
  if (eco === 'rust') {
    const d = await getJson(`https://crates.io/api/v1/crates/${encodeURIComponent(name)}`, ua);
    if (!d) return false;
    repos = [d.crate?.repository, d.crate?.homepage];
  } else if (eco === 'npm') {
    const d = await getJson(`https://registry.npmjs.org/${name.replace('/', '%2F')}/latest`, ua);
    if (!d) return false;
    repos = [typeof d.repository === 'string' ? d.repository : d.repository?.url, d.homepage];
  } else {
    const d = await getJson(`https://pypi.org/pypi/${encodeURIComponent(name)}/json`, ua);
    if (!d) return false;
    repos = [d.info?.home_page, ...Object.values(d.info?.project_urls || {})];
  }
  repos = repos.filter((u) => githubOf(u));
  // registry 沒記 GitHub repo：無從比對，當作已發佈（同名的套件裝得到）
  return repos.length === 0 || repos.some((u) => sameRepo(u, full));
}

/** GitHub 的一筆 repo → 未發佈的套件 */
export function toUnpublished(eco, item, pkg) {
  const full = item.full_name;
  return {
    eco, name: full, package: pkg, repo: full, unpublished: true, version: '',
    description: item.description || '', stars: item.stargazers_count, license: item.license?.spdx_id && item.license.spdx_id !== 'NOASSERTION' ? item.license.spdx_id : '',
    updated: String(item.pushed_at || '').slice(0, 10), homepage: item.homepage || '', url: item.html_url || `https://github.com/${full}`,
    branch: item.default_branch || '',
    ...installSnippet(eco, full, pkg),
  };
}

async function mapLimit(items, n, fn) {
  const out = new Array(items.length);
  let i = 0;
  await Promise.all(Array.from({ length: Math.min(n, items.length) }, async () => {
    while (i < items.length) {
      const k = i++;
      out[k] = await fn(items[k]).catch(() => null);
    }
  }));
  return out;
}

/** 搜尋 GitHub 上沒發佈的套件，依星數排序 */
export async function searchUnpublished(env, eco, q, limit, ua) {
  const key = `${eco}\n${q.toLowerCase()}\n${limit}`;
  const hit = cached(key);
  if (hit) return hit;
  const api = (env.GITHUB_API || 'https://api.github.com').replace(/\/$/, '');
  const headers = { accept: 'application/vnd.github+json' };
  if (env.GITHUB_TOKEN) headers.authorization = `Bearer ${env.GITHUB_TOKEN}`;
  const query = `${q} ${LANGS[eco].map((l) => `language:${l}`).join(' ')} archived:false`;
  // 星數高的多半已經發佈，多拿一些再過濾
  const per = 50;
  const d = await getJson(`${api}/search/repositories?q=${encodeURIComponent(query)}&sort=stars&order=desc&per_page=${per}`, ua, headers);
  const items = (d?.items || []).filter((x) => x && x.full_name && !x.fork);
  const found = await mapLimit(items, 8, async (item) => {
    const pkg = await manifestName(eco, item.full_name, item.default_branch, ua);
    if (!pkg) return null;
    if (await isPublished(eco, pkg, item.full_name, ua)) return null;
    return toUnpublished(eco, item, pkg);
  });
  return remember(key, found.filter(Boolean).slice(0, limit));
}

/** 單一 repo（套件頁）：owner/repo */
export async function infoUnpublished(env, eco, full, ua) {
  const key = `info\n${eco}\n${full.toLowerCase()}`;
  const hit = cached(key);
  if (hit) return hit;
  const api = (env.GITHUB_API || 'https://api.github.com').replace(/\/$/, '');
  const headers = { accept: 'application/vnd.github+json' };
  if (env.GITHUB_TOKEN) headers.authorization = `Bearer ${env.GITHUB_TOKEN}`;
  let item;
  try {
    item = await getJson(`${api}/repos/${full}`, ua, headers);
    if (!item) return null;
  } catch {
    // GitHub API 的次數用完：只用 manifest
    item = { full_name: full, html_url: `https://github.com/${full}` };
  }
  const pkg = await manifestName(eco, item.full_name, item.default_branch, ua);
  if (!pkg) return null;
  const p = toUnpublished(eco, item, pkg);
  p.unpublished = !(await isPublished(eco, pkg, item.full_name, ua).catch(() => false));
  return remember(key, p);
}
