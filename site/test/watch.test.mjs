// 監控 GitHub（src/watch.js）的單元測試：不連外網、不用開網站
//   node --test test/watch.test.mjs
// D1 用 node:sqlite 模擬，GitHub API 與 raw.githubusercontent.com 用假的 fetch。
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { watch, watchStatus } from '../src/watch.js';

/** 最小的 D1 介面 */
function d1() {
  const db = new DatabaseSync(':memory:');
  db.exec(readFileSync(new URL('../schema.sql', import.meta.url), 'utf8'));
  const stmt = (sql, args = []) => ({
    bind: (...a) => stmt(sql, a),
    first: async () => db.prepare(sql).get(...args) ?? null,
    run: async () => db.prepare(sql).run(...args),
    all: async () => ({ results: db.prepare(sql).all(...args) }),
  });
  return { sqlite: db, prepare: (sql) => stmt(sql), batch: async (list) => { for (const s of list) await s.run(); } };
}

const repo = (full, stars, extra = {}) => ({
  full_name: full, name: full.split('/')[1], description: `${full} 的說明`, stargazers_count: stars,
  default_branch: 'main', topics: [], pushed_at: '2026-12-01T00:00:00Z', private: false, fork: false, archived: false, ...extra,
});

/** 假的 GitHub：search 依查詢字串的開頭回傳，raw 依 repo/檔名回傳 */
function fakeFetch(search, files) {
  const calls = [];
  const f = async (url) => {
    url = String(url);
    calls.push(url);
    const u = new URL(url);
    if (u.host === 'api.github.com' && u.pathname === '/search/repositories') {
      const q = u.searchParams.get('q');
      const key = Object.keys(search).find((k) => q.startsWith(k));
      return Response.json({ items: key ? search[key] : [] });
    }
    if (u.host === 'raw.githubusercontent.com') {
      const [, owner, name, , ...rest] = decodeURIComponent(u.pathname).split('/');
      const body = files[`${owner}/${name}/${rest.join('/')}`];
      return body === undefined ? new Response('404', { status: 404 }) : new Response(body);
    }
    return new Response('?', { status: 500 });
  };
  f.calls = calls;
  return f;
}

test('lean：有 lakefile 的加入、沒有的記下不合格、名稱重複改用 owner/repo', async (t) => {
  const DB = d1();
  DB.sqlite.prepare("INSERT INTO packages (eco, name, repo, data) VALUES ('lean', 'mathlib', 'leanprover-community/mathlib4', '{}')").run();
  DB.sqlite.prepare("INSERT INTO packages (eco, name, repo, data) VALUES ('lean', 'batteries', 'leanprover-community/batteries', '{}')").run();
  t.mock.method(globalThis, 'fetch', fakeFetch(
    { 'language:Lean': [repo('a/foo', 50), repo('b/nolake', 40), repo('c/mathlib-fork', 30), repo('leanprover-community/batteries', 900)] },
    {
      'a/foo/lakefile.toml': 'name = "Foo"\n',
      'c/mathlib-fork/lakefile.lean': 'import Lake\npackage mathlib where\n',
    },
  ));
  const r = await watch({ DB }, 'test', 'lean');
  assert.deepEqual(r.added, ['lean:Foo', 'lean:c/mathlib-fork']);
  assert.equal(r.checked, 3); // batteries 已經在索引裡，不檢查
  assert.match(r.rejected[0], /^b\/nolake：.*lakefile/);
  const foo = JSON.parse(DB.sqlite.prepare("SELECT data FROM packages WHERE eco = 'lean' AND name = 'Foo'").get().data);
  assert.equal(foo.origin, 'watch');
  assert.equal(foo.install.git, 'https://github.com/a/foo');
  assert.equal(foo.install.lake, 'Foo');
  assert.equal(foo.stars, 50);

  // 第二輪：不合格的不再檢查，已加入的更新星數
  t.mock.method(globalThis, 'fetch', fakeFetch({ 'language:Lean': [repo('a/foo', 77), repo('b/nolake', 40)] }, {}));
  const r2 = await watch({ DB }, 'test', 'lean');
  assert.equal(r2.checked, 0);
  assert.equal(r2.refreshed, 1);
  assert.equal(DB.sqlite.prepare("SELECT stars FROM packages WHERE eco = 'lean' AND name = 'Foo'").get().stars, 77);

  const s = await watchStatus({ DB });
  assert.equal(s.total, 2);
  assert.equal(s.last.lean.eco, 'lean');
});

test('cpp：要有 CMakeLists.txt、排除教學類；app：讀 wrangler 設定', async (t) => {
  const DB = d1();
  t.mock.method(globalThis, 'fetch', fakeFetch(
    {
      'topic:cpp-library': [repo('x/fastjson', 500), repo('y/cpp-tutorial', 400), repo('z/nocmake', 300)],
      'topic:header-only': [repo('x/fastjson', 500)],
      'topic:cloudflare-workers': [repo('w/todo', 12), repo('w/plain', 10)],
    },
    {
      'x/fastjson/CMakeLists.txt': 'project(fastjson)\n',
      'y/cpp-tutorial/CMakeLists.txt': 'project(t)\n',
      'w/todo/wrangler.jsonc': '{ // 設定\n "name": "todo-app", "d1_databases": [{ "binding": "DB" }] }',
    },
  ));
  const cpp = await watch({ DB }, 'test', 'cpp');
  assert.deepEqual(cpp.added, ['cpp:fastjson']);
  assert.equal(cpp.searched, 3); // 兩個查詢都搜到 fastjson，只算一次
  assert.ok(cpp.rejected.some((x) => x.startsWith('y/cpp-tutorial：看起來不是函式庫')));
  const app = await watch({ DB }, 'test', 'app');
  assert.deepEqual(app.added, ['app:todo']);
  const todo = JSON.parse(DB.sqlite.prepare("SELECT data FROM packages WHERE eco = 'app' AND name = 'todo'").get().data);
  assert.deepEqual(todo.bindings, ['D1']);
  assert.equal(todo.install.app, 'todo-app');
});

test('WATCH_MAX 限制每輪檢查數；沒指定語言時 lean → cpp → app 輪流', async (t) => {
  const DB = d1();
  const many = Array.from({ length: 8 }, (_, i) => repo(`m/p${i}`, 100 - i));
  t.mock.method(globalThis, 'fetch', fakeFetch({ 'language:Lean': many }, {}));
  const r = await watch({ DB, WATCH_MAX: '3' }, 'test');
  assert.equal(r.eco, 'lean');
  assert.equal(r.checked, 3);
  assert.deepEqual(r.rejected.map((x) => x.split('：')[0]), ['m/p0', 'm/p1', 'm/p2']); // 星數多的先
  assert.equal((await watch({ DB, WATCH_MAX: '3' }, 'test')).eco, 'cpp');
  assert.equal((await watch({ DB, WATCH_MAX: '3' }, 'test')).eco, 'app');
  const again = await watch({ DB, WATCH_MAX: '3' }, 'test');
  assert.equal(again.eco, 'lean');
  assert.deepEqual(again.rejected.map((x) => x.split('：')[0]), ['m/p3', 'm/p4', 'm/p5']); // 上一輪沒輪到的
});

test('GitHub 搜尋失敗時記錄錯誤、不中斷', async (t) => {
  const DB = d1();
  t.mock.method(globalThis, 'fetch', async () => new Response('rate limited', { status: 403 }));
  const r = await watch({ DB }, 'test', 'app');
  assert.equal(r.errors.length, 3);
  assert.match(r.errors[0], /403/);
  assert.equal(r.checked, 0);
});

test('維護者 rupm publish 接手自動加入的套件；unpublish 後不再自動加入', async (t) => {
  const { publish, unpublish } = await import('../src/publish.js');
  const DB = d1();
  const files = { 'a/foo/lakefile.toml': 'name = "Foo"\n' };
  t.mock.method(globalThis, 'fetch', fakeFetch({ 'language:Lean': [repo('a/foo', 50)] }, files));
  assert.deepEqual((await watch({ DB }, 'test', 'lean')).added, ['lean:Foo']);

  // 假的 GitHub：/user 與 /repos/a/foo（有 push 權限）
  const gh = fakeFetch({}, files);
  t.mock.method(globalThis, 'fetch', async (url) => {
    const u = new URL(String(url));
    if (u.pathname === '/user') return Response.json({ login: 'alice' });
    if (u.pathname === '/repos/a/foo') return Response.json({ ...repo('a/foo', 50), permissions: { push: true } });
    return gh(url);
  });
  const req = (method, body) => new Request('https://rupm.test/api/publish', {
    method, headers: { authorization: 'Bearer t', 'content-type': 'application/json' }, body: body && JSON.stringify(body),
  });
  const r = await publish(req('POST', { eco: 'lean', repo: 'a/foo', name: 'foo-lean' }), { DB }, 'test');
  assert.equal(r.claimed, 'Foo');
  const rows = DB.sqlite.prepare("SELECT name, origin, owner FROM packages WHERE eco = 'lean'").all().map((x) => ({ ...x }));
  assert.deepEqual(rows, [{ name: 'foo-lean', origin: 'user', owner: 'alice' }]);

  // 再自動加入一個，維護者 unpublish；之後監控不再加入它
  t.mock.method(globalThis, 'fetch', fakeFetch({ 'language:Lean': [repo('a/bar', 9)] }, { 'a/bar/lakefile.toml': 'name = "Bar"\n' }));
  assert.deepEqual((await watch({ DB }, 'test', 'lean')).added, ['lean:Bar']);
  t.mock.method(globalThis, 'fetch', async (url) => {
    const u = new URL(String(url));
    if (u.pathname === '/user') return Response.json({ login: 'bob' });
    if (u.pathname === '/repos/a/bar') return Response.json({ ...repo('a/bar', 9), permissions: { push: true } });
    return new Response('?', { status: 500 });
  });
  assert.equal((await unpublish(req('DELETE'), { DB }, 'lean', 'Bar', 'test')).removed, 'lean:Bar');
  t.mock.method(globalThis, 'fetch', fakeFetch({ 'language:Lean': [repo('a/bar', 9)] }, { 'a/bar/lakefile.toml': 'name = "Bar"\n' }));
  const again = await watch({ DB }, 'test', 'lean');
  assert.equal(again.checked, 0);
  assert.deepEqual(again.added, []);
});
