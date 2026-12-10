// 可信的索引（src/trust.js）的單元測試：不用開網站、不連外網
//   node --test test/trust.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { d1 } from './d1.mjs';
import * as trust from '../src/trust.js';
import { publish } from '../src/publish.js';
import { HttpError } from '../src/publish.js';

const add = (DB, eco, name, repo, stars, extra = {}) => {
  const p = { eco, name, repo, stars, description: '', topics: [], ...extra };
  DB.sqlite.prepare('INSERT INTO packages (eco, name, repo, description, stars, topics, data) VALUES (?, ?, ?, ?, ?, ?, ?)')
    .run(eco, name, repo, p.description, stars, p.topics.join(' '), JSON.stringify(p));
};
const req = (body, ip = '1.2.3.4', headers = {}) => new Request('https://rupm.test/api', {
  method: 'POST', headers: { 'content-type': 'application/json', 'cf-connecting-ip': ip, ...headers }, body: JSON.stringify(body),
});
const id = (p) => p;

test('搜尋：名稱相符排前面、每個詞都要出現、星數與安裝次數加分', async () => {
  const DB = d1();
  add(DB, 'cpp', 'json', 'nlohmann/json', 40000, { description: 'JSON for Modern C++' });
  add(DB, 'cpp', 'simdjson', 'simdjson/simdjson', 20000, { description: 'Parsing gigabytes of JSON per second' });
  add(DB, 'cpp', 'rapidjson', 'Tencent/rapidjson', 14000, { description: 'A fast JSON parser/generator for C++' });
  add(DB, 'cpp', 'fmt', 'fmtlib/fmt', 20000, { description: 'A modern formatting library' });
  add(DB, 'cpp', 'tiny', 'x/tiny', 5, { description: 'tiny json thing', topics: ['json'] });
  const r = await trust.searchIndex({ DB }, 'cpp', 'json', 10, id);
  assert.equal(r[0].name, 'json');
  assert.ok(!r.some((p) => p.name === 'fmt'));
  // 兩個詞都要相符
  const r2 = await trust.searchIndex({ DB }, 'cpp', 'json fast', 10, id);
  assert.deepEqual(r2.map((p) => p.name), ['rapidjson']);
  // 安裝次數讓 tiny 往前
  const before = (await trust.searchIndex({ DB }, 'cpp', 'json', 10, id)).findIndex((p) => p.name === 'tiny');
  DB.sqlite.prepare("INSERT INTO installs (eco, name, day, n) VALUES ('cpp', 'tiny', ?, 100000)").run(new Date().toISOString().slice(0, 10));
  const after = (await trust.searchIndex({ DB }, 'cpp', 'json', 10, id)).findIndex((p) => p.name === 'tiny');
  assert.ok(after < before, `${before} → ${after}`);
});

test('安裝次數：同一個 IP 同一天只算一次；熱門依近 30 天安裝排序', async () => {
  const DB = d1();
  add(DB, 'lean', 'foo', 'a/foo', 10);
  add(DB, 'lean', 'bar', 'a/bar', 99);
  const env = { DB };
  assert.equal((await trust.recordInstall(req({ eco: 'lean', name: 'FOO' }), env, ['lean'])).counted, true);
  assert.equal((await trust.recordInstall(req({ eco: 'lean', name: 'foo' }), env, ['lean'])).counted, false);
  assert.equal((await trust.recordInstall(req({ eco: 'lean', name: 'foo' }, '5.6.7.8'), env, ['lean'])).counted, true);
  assert.equal((await trust.recordInstall(req({ eco: 'lean', name: 'nope' }), env, ['lean'])).ok, false);
  assert.equal((await trust.recordInstall(req({ eco: 'npm', name: 'foo' }), env, ['lean'])).ok, false);
  assert.deepEqual(await trust.installStats(env, 'lean', 'foo'), { total: 2, last30: 2 });
  assert.deepEqual((await trust.trending(env, 'lean', 10)).map((p) => p.name), ['foo', 'bar']);
  const svg = await (await trust.badge(env, 'lean', 'foo')).text();
  assert.match(svg, /lean:foo · 2 installs/);
  assert.equal((await trust.badge(env, 'lean', 'nope')).status, 404);
});

test('回報：不同的人回報 3 次就從搜尋與熱門隱藏；管理者可以清除', async () => {
  const DB = d1();
  add(DB, 'app', 'evil', 'x/evil', 50, { description: 'todo app' });
  const env = { DB, ADMIN_TOKEN: 'adm' };
  await assert.rejects(trust.report(req({ eco: 'app', name: 'evil', reason: '' }), env, HttpError), /原因/);
  for (const ip of ['1.1.1.1', '1.1.1.1', '2.2.2.2']) await trust.report(req({ eco: 'app', name: 'evil', reason: '惡意程式' }, ip), env, HttpError);
  assert.equal(await trust.reportCount(env, 'app', 'evil'), 2, '同一個人只算一次');
  assert.equal((await trust.searchIndex(env, 'app', 'todo', 10, id)).length, 1);
  const r = await trust.report(req({ eco: 'app', name: 'evil', reason: '惡意程式' }, '3.3.3.3'), env, HttpError);
  assert.equal(r.hidden, true);
  assert.equal((await trust.searchIndex(env, 'app', 'todo', 10, id)).length, 0);
  assert.equal((await trust.trending(env, 'app', 10)).length, 0);
  const admin = (t) => new Request('https://rupm.test/', { method: 'DELETE', headers: { authorization: `Bearer ${t}` } });
  await assert.rejects(trust.clearReports(admin('bad'), env, 'app', 'evil', HttpError), /管理者/);
  assert.equal((await trust.listReports(admin('adm'), env, HttpError)).reports[0].n, 3);
  await trust.clearReports(admin('adm'), env, 'app', 'evil', HttpError);
  assert.equal((await trust.searchIndex(env, 'app', 'todo', 10, id)).length, 1);
});

test('名稱仿冒：跟熱門套件只差一個字就擋下', async () => {
  assert.ok(trust.withinOne('mathlib', 'mathllb'));
  assert.ok(trust.withinOne('mathlib', 'mathib'));
  assert.ok(trust.withinOne('mathlib', 'amthlib'));
  assert.ok(!trust.withinOne('mathlib', 'mathlib4x'));
  assert.equal(trust.normName('Std_Lib-x.y'), 'stdlibxy');
  const DB = d1();
  add(DB, 'lean', 'mathlib', 'leanprover-community/mathlib4', 5000);
  add(DB, 'lean', 'fmt', 'x/fmt', 5000);
  assert.equal((await trust.lookalike(DB, 'lean', 'mathllb', 'evil/m')).name, 'mathlib');
  assert.equal((await trust.lookalike(DB, 'lean', 'math-lib', 'evil/m')).name, 'mathlib');
  assert.equal(await trust.lookalike(DB, 'lean', 'mathllb', 'leanprover-community/mathlib4'), null, '同一個 repo 不算');
  assert.equal(await trust.lookalike(DB, 'lean', 'fmx', 'evil/f'), null, '短名稱只看完全相同');
  assert.equal(await trust.lookalike(DB, 'lean', 'physlib', 'a/physlib'), null);
});

test('rupm publish 擋下仿冒名稱（--github 可以）', async (t) => {
  const DB = d1();
  add(DB, 'lean', 'mathlib', 'leanprover-community/mathlib4', 5000);
  const repoInfo = { full_name: 'evil/m', name: 'm', description: '', stargazers_count: 0, default_branch: 'main', topics: [], private: false, permissions: { push: true } };
  t.mock.method(globalThis, 'fetch', async (url) => {
    const u = new URL(String(url));
    if (u.pathname === '/user') return Response.json({ login: 'evil' });
    if (u.pathname === '/repos/evil/m') return Response.json(repoInfo);
    if (u.host === 'raw.githubusercontent.com' && u.pathname.endsWith('/lakefile.toml')) return new Response('name = "mathllb"\n');
    return new Response('', { status: 404 });
  });
  const r = (body) => new Request('https://rupm.test/api/publish', { method: 'POST', headers: { authorization: 'Bearer t', 'content-type': 'application/json' }, body: JSON.stringify(body) });
  await assert.rejects(publish(r({ eco: 'lean', repo: 'evil/m' }), { DB }, 'test'), (e) => e.status === 409 && /太像/.test(e.message) && e.extra.suggestion === 'evil/m');
  const ok = await publish(r({ eco: 'lean', repo: 'evil/m', github: true }), { DB }, 'test');
  assert.equal(ok.package.name, 'evil/m');
});

test('搜尋範圍：name 只看名稱與 repo 名稱（不含擁有者），desc 只看說明與 topics', () => {
  const leanai = { name: 'leanai', repo: 'ccc-lean/leanai', description: 'making Lean a general-purpose language', topics: ['lean4'] };
  const other = { name: 'ten-proofs', repo: 'some-ai-lab/ten-proofs', description: 'AI-assisted proofs', topics: [] };
  // 預設（all）：名稱、repo（含擁有者）、說明都算
  assert.ok(trust.termScore(leanai, 'ai') > 0);
  assert.ok(trust.termScore(other, 'ai') > 0);
  // name：leanai 的名稱有 ai；ten-proofs 只有擁有者與說明有 ai，不算
  assert.ok(trust.termScore(leanai, 'ai', 'name') > 0);
  assert.equal(trust.termScore(other, 'ai', 'name'), 0);
  // desc：ten-proofs 的說明有 ai；leanai 的說明沒有（名稱有也不算）
  assert.ok(trust.termScore(other, 'ai', 'desc') > 0);
  assert.equal(trust.termScore(leanai, 'ai', 'desc'), 0);
  assert.ok(trust.termScore(leanai, 'lean4', 'desc') > 0, 'topics 算在說明裡');
  // inScope：每個詞都要在範圍內
  assert.ok(trust.inScope(leanai, ['lean', 'ai'], 'name'));
  assert.ok(!trust.inScope(leanai, ['lean', 'proofs'], 'name'));
  assert.ok(trust.inScope(leanai, ['anything'], 'all'));
});
