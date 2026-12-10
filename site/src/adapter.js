// 描述檔的轉接搜尋（langs/*.toml 的 [search]）：官方 registry 或 GitHub 搜尋的 JSON → rupm 的套件格式。
//   url     搜尋網址，{q}、{limit} 會換掉
//   items   結果陣列在回應裡的欄位（可以多層 a.b）；空字串表示整個回應就是陣列；預設 items
//   name    套件名稱：樣板，{a.b} 換成結果的欄位
//   fields  其他欄位的對應：值是欄位路徑（a.b），含 {…} 的是樣板；沒寫 fields 時用 GitHub 搜尋的欄位
const GITHUB_FIELDS = {
  description: 'description', stars: 'stargazers_count', repo: 'full_name', homepage: 'homepage',
  license: 'license.spdx_id', updated: 'pushed_at', url: 'html_url',
};

const pick = (obj, path) => path.split('.').reduce((o, k) => (o == null ? undefined : o[k]), obj);
const resolve = (obj, spec) => (spec.includes('{')
  ? spec.replace(/\{([\w.]+)\}/g, (_, k) => String(pick(obj, k) ?? ''))
  : pick(obj, spec));

/** 把一筆搜尋結果轉成套件（沒有安裝指令；worker 再補） */
export function toPackage(l, item) {
  const s = l.search, f = s.fields || GITHUB_FIELDS;
  const str = (k) => { const v = f[k] && resolve(item, f[k]); return v == null ? '' : String(v); };
  const num = (k) => { const v = str(k); return v !== '' && Number.isFinite(Number(v)) ? Number(v) : undefined; };
  let name = String(resolve(item, s.name || '{name}') ?? '');
  if (s.strip_suffix && name.endsWith(s.strip_suffix)) name = name.slice(0, -s.strip_suffix.length);
  const url = str('url');
  return {
    eco: l.id, name, description: str('description'), version: str('version') || undefined,
    stars: num('stars'), downloads: num('downloads'), repo: str('repo'), homepage: str('homepage'),
    license: str('license'), updated: str('updated').slice(0, 10), url, source: url,
  };
}

export async function searchAdapter(env, l, q, limit, ua) {
  const s = l.search;
  const url = s.url.replace('{q}', encodeURIComponent(q)).replace('{limit}', String(limit));
  const headers = { 'user-agent': ua, accept: 'application/json' };
  if (env.GITHUB_TOKEN && url.startsWith('https://api.github.com/')) headers.authorization = `Bearer ${env.GITHUB_TOKEN}`;
  const res = await fetch(url, { headers });
  if (!res.ok) throw new Error(`${new URL(url).host} 回應 ${res.status}`);
  const d = await res.json();
  const items = s.items === '' ? d : pick(d, s.items || 'items');
  return (Array.isArray(items) ? items : []).filter((x) => x && typeof x === 'object').slice(0, limit).map((x) => toPackage(l, x));
}
