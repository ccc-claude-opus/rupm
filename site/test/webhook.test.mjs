// GitHub App webhook（src/webhook.js）與建置驗證結果（src/builds.js）的單元測試
//   node --test test/webhook.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHmac } from 'node:crypto';
import { d1 } from './d1.mjs';
import { webhook, verifySignature } from '../src/webhook.js';
import { postBuilds, listBuilds, TABLE } from '../src/builds.js';

const SECRET = 'whsec';
const repo = (full, stars, extra = {}) => ({ full_name: full, name: full.split('/')[1], description: `${full} 說明`, stargazers_count: stars, default_branch: 'main', topics: [], private: false, pushed_at: '2026-12-01T00:00:00Z', ...extra });

function hook(event, payload, secret = SECRET) {
  const body = JSON.stringify(payload);
  const sig = 'sha256=' + createHmac('sha256', secret).update(body).digest('hex');
  return new Request('https://rupm.test/api/github/webhook', { method: 'POST', headers: { 'x-github-event': event, 'x-hub-signature-256': sig }, body });
}

function github(repos, files) {
  return async (url) => {
    const u = new URL(String(url));
    if (u.host === 'api.github.com' && u.pathname.startsWith('/repos/')) {
      const r = repos[u.pathname.slice(7)];
      return r ? Response.json(r) : new Response('', { status: 404 });
    }
    if (u.host === 'raw.githubusercontent.com') {
      const [, owner, name, , ...rest] = decodeURIComponent(u.pathname).split('/');
      const t = files[`${owner}/${name}/${rest.join('/')}`];
      return t === undefined ? new Response('', { status: 404 }) : new Response(t);
    }
    return new Response('', { status: 500 });
  };
}

test('簽章：沒有 secret、簽章錯誤都拒絕', async () => {
  assert.equal(await verifySignature('', 'x', 'sha256=00'), false);
  const env = { DB: d1(), GITHUB_WEBHOOK_SECRET: SECRET };
  await assert.rejects(webhook(hook('ping', {}, 'wrong'), env, 'test'), (e) => e.status === 401);
  await assert.rejects(webhook(hook('ping', {}), { DB: env.DB }, 'test'), (e) => e.status === 401);
  assert.equal((await webhook(hook('ping', {}), env, 'test')).pong, true);
});

test('安裝 App：收錄 repo（自動判斷語言，名稱被佔走用 owner/repo）；push 更新；非預設分支忽略', async (t) => {
  const DB = d1();
  DB.sqlite.prepare("INSERT INTO packages (eco, name, repo, data) VALUES ('lean', 'taken', 'z/taken', '{}')").run();
  const env = { DB, GITHUB_WEBHOOK_SECRET: SECRET };
  t.mock.method(globalThis, 'fetch', github(
    { 'alice/leanlib': repo('alice/leanlib', 3), 'alice/other': repo('alice/other', 1), 'alice/mixed': repo('alice/mixed', 9),
      'alice/vl': repo('alice/vl', 2), 'alice/uart': repo('alice/uart', 5, { language: 'SystemVerilog' }) },
    {
      'alice/leanlib/lakefile.toml': 'name = "taken"\n',
      'alice/mixed/CMakeLists.txt': 'project(m)\n',
      'alice/mixed/wrangler.toml': 'name = "mixed-app"\n',
      'alice/vl/Veryl.toml': '[project]\nname = "vcore"\nversion = "0.1.0"\n',
    },
  ));
  const r = await webhook(hook('installation', { action: 'created', sender: { login: 'alice' }, repositories: [{ full_name: 'alice/leanlib' }, { full_name: 'alice/other' }, { full_name: 'alice/mixed' }, { full_name: 'alice/vl' }, { full_name: 'alice/uart' }] }), env, 'test');
  // 描述檔的語言：Veryl 名稱從 Veryl.toml 讀；Verilog 看 repo 的主要語言
  assert.deepEqual(r.added.sort(), ['app:mixed', 'cpp:mixed', 'lean:alice/leanlib', 'verilog:uart', 'veryl:vcore']);
  const row = DB.sqlite.prepare("SELECT origin, owner, data FROM packages WHERE eco = 'lean' AND name = 'alice/leanlib'").get();
  assert.equal(row.origin, 'user');
  assert.equal(row.owner, 'alice');
  assert.equal(JSON.parse(row.data).via, 'github-app');

  // push 到預設分支：更新星數與說明
  const pushed = await webhook(hook('push', { ref: 'refs/heads/main', repository: repo('alice/mixed', 42, { description: '新的說明' }) }), env, 'test');
  assert.deepEqual(pushed.updated.sort(), ['app:mixed', 'cpp:mixed']);
  const cpp = JSON.parse(DB.sqlite.prepare("SELECT data FROM packages WHERE eco = 'cpp' AND name = 'mixed'").get().data);
  assert.equal(cpp.stars, 42);
  assert.equal(cpp.description, '新的說明');
  const other = await webhook(hook('push', { ref: 'refs/heads/dev', repository: repo('alice/mixed', 50) }), env, 'test');
  assert.ok(other.ignored);
  // 新的 tag：也會更新
  const tag = await webhook(hook('create', { ref_type: 'tag', ref: 'v1.0', repository: repo('alice/mixed', 43) }), env, 'test');
  assert.equal(tag.updated.length, 2);
});

test('建置驗證：要 VERIFY_TOKEN；結果寫進套件記錄與歷史', async () => {
  const DB = d1();
  DB.sqlite.exec(TABLE);
  DB.sqlite.prepare("INSERT INTO packages (eco, name, repo, data) VALUES ('lean', 'foo', 'a/foo', '{\"name\":\"foo\"}')").run();
  const req = (token, body) => new Request('https://rupm.test/api/builds', { method: 'POST', headers: { authorization: `Bearer ${token}` }, body: JSON.stringify(body) });
  const env = { DB, VERIFY_TOKEN: 'vt' };
  await assert.rejects(postBuilds(req('bad', { results: [] }), env), (e) => e.status === 403);
  const r = await postBuilds(req('vt', { results: [{ eco: 'lean', name: 'FOO', rev: 'v1.0', ok: true, toolchain: 'leanprover/lean4:v4.20.0', seconds: 12.3, log: 'ok' }, { eco: 'lean', name: 'nope', ok: false }] }), env);
  assert.equal(r.saved, 1);
  const data = JSON.parse(DB.sqlite.prepare("SELECT data FROM packages WHERE name = 'foo'").get().data);
  assert.equal(data.build.ok, true);
  assert.equal(data.build.seconds, 12);
  const list = await listBuilds(env, 'lean', 'foo', 10);
  assert.equal(list.results[0].log, 'ok');
  assert.equal((await listBuilds(env, 'lean', null, 10)).results[0].log, '', '列表不帶 log');
});
