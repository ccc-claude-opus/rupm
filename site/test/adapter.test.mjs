// 轉接搜尋的欄位對應（不連外網：用 langs.js 的描述檔與假的 registry 回應）
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { LANG } from '../src/langs.js';
import { toPackage } from '../src/adapter.js';

test('RubyGems：整個回應就是陣列，fields 對應欄位', () => {
  assert.equal(LANG.ruby.search.items, '');
  const p = toPackage(LANG.ruby, { name: 'rails', info: 'Full-stack web framework', version: '8.0.1', downloads: 600000000, homepage_uri: 'https://rubyonrails.org', project_uri: 'https://rubygems.org/gems/rails' });
  assert.deepEqual([p.name, p.description, p.version, p.downloads, p.url], ['rails', 'Full-stack web framework', '8.0.1', 600000000, 'https://rubygems.org/gems/rails']);
});

test('Hex（Gleam）：多層欄位 meta.description、downloads.all', () => {
  const p = toPackage(LANG.gleam, { name: 'lustre', meta: { description: 'A web framework', links: { GitHub: 'https://github.com/lustre-labs/lustre' } }, downloads: { all: 12345 }, latest_stable_version: '5.0.0', html_url: 'https://hex.pm/packages/lustre', updated_at: '2026-01-02T03:04:05Z' });
  assert.equal(p.description, 'A web framework');
  assert.equal(p.downloads, 12345);
  assert.equal(p.homepage, 'https://github.com/lustre-labs/lustre');
  assert.equal(p.updated, '2026-01-02');
});

test('JSR（Deno）與 NuGet（C#）：名稱與網址是樣板', () => {
  const d = toPackage(LANG.deno, { scope: 'std', name: 'path', description: 'paths', latestVersion: '1.0.0' });
  assert.equal(d.name, '@std/path');
  assert.equal(d.url, 'https://jsr.io/@std/path');
  const n = toPackage(LANG.csharp, { id: 'Newtonsoft.Json', description: 'Json.NET', version: '13.0.4', totalDownloads: 5 });
  assert.equal(n.url, 'https://www.nuget.org/packages/Newtonsoft.Json');
  assert.equal(n.stars, undefined);
});

test('沒寫 fields 的（Go）用 GitHub 搜尋的欄位', () => {
  const p = toPackage(LANG.go, { full_name: 'gin-gonic/gin', description: 'web', stargazers_count: 80000, license: { spdx_id: 'MIT' }, html_url: 'https://github.com/gin-gonic/gin', pushed_at: '2026-01-01T00:00:00Z' });
  assert.deepEqual([p.name, p.stars, p.license, p.repo], ['github.com/gin-gonic/gin', 80000, 'MIT', 'gin-gonic/gin']);
});

test('每個語言都有類別', () => {
  for (const l of Object.values(LANG)) assert.ok(['proof', 'systems', 'web', 'general', 'functional', 'science', 'hardware', 'mobile', 'embedded', 'desktop'].includes(l.category), l.id);
});

test('PlatformIO / Arduino：PlatformIO Registry 的結果（名稱、版本、星數、網址）', () => {
  const item = { name: 'DHT sensor library', owner: { username: 'adafruit' }, description: 'DHT11', stars_count: 2118, license: 'MIT', updated_at: '2024-01-02T00:00:00Z', version: { name: '1.4.7' } };
  const p = toPackage(LANG.platformio, item);
  assert.equal(p.name, 'adafruit/DHT sensor library');
  assert.equal(p.version, '1.4.7');
  assert.equal(p.stars, 2118);
  assert.equal(p.updated, '2024-01-02');
  assert.equal(p.url, 'https://registry.platformio.org/libraries/adafruit/DHT sensor library');
  assert.equal(toPackage(LANG.arduino, item).name, 'DHT sensor library', 'Arduino 用函式庫名稱（arduino-cli lib install 的寫法）');
  assert.match(LANG.arduino.search.url, /framework:arduino/);
  assert.equal(LANG.arduino.area, 'hw');
});
