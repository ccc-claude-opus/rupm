// rupm 網站 API 測試：先在另一個終端機跑起網站，再執行
//   node --test test/*.test.mjs
// RUPM_URL 預設 http://localhost:8787；設 RUPM_OFFLINE=1 可跳過需要連外網的 Rust / npm / pip 測試。
import test from 'node:test';
import assert from 'node:assert/strict';

const BASE = (process.env.RUPM_URL || 'http://localhost:8787').replace(/\/$/, '');
const online = !process.env.RUPM_OFFLINE;
const get = async (path) => {
  const res = await fetch(BASE + path);
  return { status: res.status, body: await res.json() };
};

test('ecosystems：內建的八種語言加上描述檔的語言', async () => {
  const { status, body } = await get('/api/ecosystems');
  assert.equal(status, 200);
  assert.deepEqual(body.map((e) => e.id), ['lean', 'cpp', 'rust', 'npm', 'pip', 'app', 'hf', 'dataset', 'android', 'arduino', 'csharp', 'dart', 'deno', 'docker', 'electron', 'flutter', 'gleam', 'go', 'html', 'ios', 'julia', 'php', 'platformio', 'r', 'react', 'reactnative', 'ruby', 'tauri', 'verilog', 'veryl', 'vue', 'zig']);
  assert.ok(body.every((e) => e.category), '每個語言都有類別');
  assert.deepEqual(body.filter((e) => e.indexed).map((e) => e.id), ['lean', 'cpp', 'app', 'android', 'docker', 'electron', 'flutter', 'html', 'ios', 'react', 'reactnative', 'tauri', 'verilog', 'veryl', 'vue', 'zig']);
});

test('領域 area：ecosystems 帶 area、可過濾；search 的 eco=all 只搜一個領域（沒寫等於全部）', async () => {
  const all = (await get('/api/ecosystems')).body;
  assert.ok(all.every((e) => ['lib', 'app', 'hw', 'ai'].includes(e.area)), '每個語言都有領域');
  assert.equal(all.find((e) => e.id === 'app').area, 'app');
  assert.deepEqual((await get('/api/ecosystems?area=hw')).body.map((e) => e.id), ['arduino', 'platformio', 'verilog', 'veryl']);
  assert.deepEqual((await get('/api/ecosystems?area=ai')).body.map((e) => e.id), ['hf', 'dataset']);
  assert.equal((await get('/api/search?q=x&eco=hf&task=nope')).status, 400, '不認得的任務');
  assert.ok((await get('/api/tasks')).body.includes('text-generation'));
  assert.equal((await get('/api/ecosystems?area=x')).status, 400);
  const ecos = async (q) => (await get(`/api/search?q=json${q}`)).body.results.map((g) => g.eco);
  const lib = await ecos('&area=lib');
  assert.ok(lib.includes('cpp') && !lib.includes('app') && !lib.includes('verilog'), 'lib 只搜軟體套件');
  assert.deepEqual(await ecos(''), await ecos('&area=all'), '沒寫 area 跟 1.x 一樣搜全部領域');
  assert.deepEqual(await ecos('&area=app'), ['app', 'android', 'docker', 'electron', 'flutter', 'html', 'ios', 'react', 'reactnative', 'tauri', 'vue']);
  assert.deepEqual(await ecos('&area=hw'), ['arduino', 'platformio', 'verilog', 'veryl'], '硬體類的轉接語言一起搜');
  assert.ok((await ecos('&area=all')).includes('app'));
  assert.equal((await get('/api/search?q=json&area=x')).status, 400);
});

test('search 的範圍 in=name / in=desc；其他值回 400', async () => {
  const name = await get('/api/search?q=mathlib&eco=lean&in=name');
  assert.equal(name.status, 200);
  assert.equal(name.body.in, 'name');
  assert.ok(name.body.results[0].results.every((p) => (p.name + ' ' + (p.repo || '').split('/').pop()).toLowerCase().includes('mathlib')));
  const desc = await get('/api/search?q=mathlib&eco=lean&in=desc');
  assert.ok(desc.body.results[0].results.every((p) => (p.description + ' ' + (p.topics || []).join(' ')).toLowerCase().includes('mathlib')));
  assert.equal((await get('/api/search?q=x&in=title')).status, 400);
});

test('/api/v1 跟 /api 是同一組 API', async () => {
  const a = await get('/api/v1/pkg/cpp/fmt');
  const b = await get('/api/pkg/cpp/fmt');
  assert.equal(a.status, 200);
  assert.deepEqual(a.body, b.body);
});

test('管理與建置驗證的 API 沒有 token 就拒絕', async () => {
  for (const [path, method] of [['/api/reports', 'GET'], ['/api/builds', 'POST']]) {
    const r = await fetch(BASE + path, { method, headers: { authorization: 'Bearer wrong' }, body: method === 'POST' ? '{}' : undefined });
    assert.equal(r.status, 403, path);
  }
});

test('top：Lean、C/C++、應用索引各約 100 個、依星數排序', async () => {
  for (const eco of ['lean', 'cpp', 'app']) {
    const { status, body } = await get(`/api/top?eco=${eco}`);
    assert.equal(status, 200);
    assert.ok(body.results.length >= 90, `${eco} 只有 ${body.results.length} 個`);
    const stars = body.results.map((p) => p.stars);
    // lean / cpp 的 extra 收錄的（星數少）排在最後；app 全部依星數排序
    assert.deepEqual(stars.slice(0, 90), [...stars.slice(0, 90)].sort((a, b) => b - a));
  }
  assert.equal((await get('/api/top?eco=rust')).status, 400);
});

test('search lean：mathlib 名稱完全相符排第一', async () => {
  const { body } = await get('/api/search?q=mathlib&eco=lean');
  const r = body.results[0];
  assert.equal(r.eco, 'lean');
  assert.equal(r.results[0].name, 'mathlib');
  assert.equal(r.results[0].rupm, 'rupm install lean:mathlib');
  assert.match(r.results[0].snippet, /scope = "leanprover-community"/);
});

test('pkg lean：Reservoir 沒收錄的 leanai 用 git 位址', async () => {
  const { status, body } = await get('/api/pkg/lean/leanai');
  assert.equal(status, 200);
  assert.equal(body.reservoir, false);
  assert.match(body.snippet, /git = "https:\/\/github.com\/ccc-lean\/leanai"/);
  // 用 owner/repo 也查得到
  assert.equal((await get('/api/pkg/lean/ccc-lean%2Fleanai')).body.name, 'leanai');
});

test('pkg cpp：fmt 走 conan', async () => {
  const { status, body } = await get('/api/pkg/cpp/fmt');
  assert.equal(status, 200);
  assert.match(body.install.conan, /^fmt\/\d/);
  assert.equal(body.manifest, 'conanfile.txt');
});

test('錯誤處理', async () => {
  assert.equal((await get('/api/search?q=')).status, 400);
  assert.equal((await get('/api/search?q=x&eco=cobol')).status, 400);
  assert.equal((await get('/api/pkg/cpp/no-such-package-xyz')).status, 404);
  assert.equal((await get('/api/nope')).status, 404);
});

test('search 特殊字元不會變成萬用字元', async () => {
  const { body } = await get('/api/search?q=%25&eco=cpp');
  assert.equal(body.results[0].results.length, 0);
});

test('Rust / npm / pip 轉接官方 registry', { skip: !online }, async () => {
  const { body } = await get('/api/search?q=serde&eco=all&limit=5');
  const by = Object.fromEntries(body.results.map((r) => [r.eco, r]));
  assert.equal(by.rust.results[0].name, 'serde');
  assert.equal(by.rust.results[0].rupm, 'rupm install rust:serde');
  assert.ok(by.npm.results.length > 0);
  const pip = await get('/api/pkg/pip/requests');
  assert.equal(pip.body.name, 'requests');
  assert.equal(pip.body.snippet, 'pip install requests');
  const npm = await get('/api/pkg/npm/react');
  assert.equal(npm.body.name, 'react');
  assert.equal((await get('/api/pkg/rust/no-such-crate-rupm-xyz')).status, 404);
});

test('app：rucloud 子資料夾裡的應用', async () => {
  const { status, body } = await get('/api/pkg/app/friendbook');
  assert.equal(status, 200);
  assert.equal(body.repo, 'ccc-claude-opus/rucloud');
  assert.equal(body.path, 'apps/friendbook');
  assert.ok(body.bindings.includes('D1'));
  assert.equal(body.rupm, 'rupm install app:friendbook');
  assert.match(body.snippet, /sparse-checkout set apps\/friendbook/);
  assert.match(body.snippet, /rucloud deploy/);
  // owner/repo/子資料夾 也查得到
  assert.equal((await get('/api/pkg/app/ccc-claude-opus%2Frucloud%2Fapps%2Ffriendbook')).body.name, 'friendbook');
  const s = await get('/api/search?q=d1&eco=app');
  assert.ok(s.body.results[0].results.length > 0);
});

// ---------------------------------------------------------------- 使用者收錄（需要真的 GitHub token）
// RUPM_TEST_TOKEN=$(gh auth token) node --test test/*.test.mjs
// 會在 ccc-claude-opus/rupm 的 site/ 收錄一個測試用的應用，測完刪掉（帳號要對該 repo 有 push 權限）。
const TOKEN = process.env.RUPM_TEST_TOKEN;
const send = async (method, path, body, token = TOKEN) => {
  const res = await fetch(BASE + path, {
    method,
    headers: { 'content-type': 'application/json', ...(token ? { authorization: `Bearer ${token}` } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  return { status: res.status, body: await res.json() };
};

test('publish：沒登入、不支援的語言', async () => {
  assert.equal((await send('POST', '/api/publish', { eco: 'app', repo: 'a/b' }, null)).status, 401);
  assert.equal((await send('DELETE', '/api/publish/app/friendbook', null, null)).status, 401);
  assert.equal((await send('POST', '/api/publish', { eco: 'app', repo: 'a/b' }, 'bad-token')).status, 401);
});

test('publish：收錄、名稱衝突、用 GitHub 位址、更新、移除', { skip: !TOKEN || !online }, async () => {
  const repo = 'ccc-claude-opus/rupm';
  assert.equal((await send('POST', '/api/publish', { eco: 'rust', repo })).status, 400);
  // 已經在索引裡的不必收錄；自動索引的不能 unpublish
  let r = await send('POST', '/api/publish', { eco: 'app', repo: 'ccc-claude-opus/rucloud', path: 'apps/friendbook' });
  assert.equal(r.status, 409, JSON.stringify(r.body));
  assert.equal(r.body.existing, 'friendbook');
  assert.equal((await send('DELETE', '/api/publish/app/friendbook')).status, 403);
  // 沒有 wrangler 設定的資料夾
  assert.equal((await send('POST', '/api/publish', { eco: 'app', repo, path: 'src' })).status, 400);
  // 名稱被佔：提示用 GitHub 位址
  r = await send('POST', '/api/publish', { eco: 'app', repo, path: 'site', name: 'friendbook' });
  assert.equal(r.status, 409);
  assert.equal(r.body.suggestion, `${repo}/site`);
  r = await send('POST', '/api/publish', { eco: 'app', repo, path: 'site', github: true });
  assert.equal(r.status, 200, JSON.stringify(r.body));
  assert.equal(r.body.package.name, `${repo}/site`);
  assert.equal((await get(`/api/pkg/app/${encodeURIComponent(`${repo}/site`)}`)).body.origin, 'user');
  assert.equal((await send('DELETE', `/api/publish/app/${encodeURIComponent(`${repo}/site`)}`)).status, 200);
  // 自己取名
  r = await send('POST', '/api/publish', { eco: 'app', repo, path: 'site', name: 'rupm-site-test' });
  assert.equal(r.status, 200, JSON.stringify(r.body));
  assert.equal(r.body.updated, false);
  const pkg = (await get('/api/pkg/app/rupm-site-test')).body;
  assert.equal(pkg.origin, 'user');
  assert.ok(pkg.publisher);
  assert.ok(pkg.bindings.includes('D1'));
  assert.match(pkg.snippet, /sparse-checkout set site/);
  assert.equal((await send('POST', '/api/publish', { eco: 'app', repo, path: 'site', name: 'rupm-site-test' })).body.updated, true);
  // 同一個資料夾不能用第二個名稱收錄
  assert.equal((await send('POST', '/api/publish', { eco: 'app', repo, path: 'site', name: 'another-name' })).status, 409);
  const me = (await send('GET', '/api/whoami')).body;
  assert.ok(me.published.some((p) => p.name === 'rupm-site-test'));
  assert.equal((await send('DELETE', '/api/publish/app/rupm-site-test')).status, 200);
  assert.equal((await get('/api/pkg/app/rupm-site-test')).status, 404);
});

test('src：Rust、npm、Python 加上 GitHub 上還沒發佈的（2.6）', async () => {
  assert.equal((await get('/api/search?q=json&eco=npm&src=nope')).status, 400);
  assert.equal((await get('/api/search?q=json&area=lib')).body.src, 'published', '全部語言一起搜時只搜官方 registry');
  assert.equal((await get('/api/search?q=json&eco=cpp')).body.src, 'all', '指定語言時預設 all');
  if (!online) return;
  const r = (await get('/api/search?q=lean&eco=rust&src=unpublished&limit=5')).body.results[0];
  if (r.github_error) return; // GitHub 搜尋的次數用完
  assert.ok(r.results.every((p) => p.unpublished && p.name.includes('/') && p.package && p.snippet.startsWith('cargo add --git')));
  const p = (await get('/api/pkg/rust/ammkrn/nanoda_lib')).body;
  assert.equal(p.package, 'nanoda_lib');
  assert.equal(p.rupm, 'rupm install rust:ammkrn/nanoda_lib');
});
