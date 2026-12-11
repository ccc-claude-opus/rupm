// 2.1 應用類（iOS、Android、React）：收錄時的判斷（markers 與內容）
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { LANG } from '../src/langs.js';
import { markerOk } from '../src/publish.js';

test('應用描述檔：area = app、style = app、沒有 manifest', () => {
  for (const id of ['ios', 'android', 'react', 'vue', 'html']) {
    const l = LANG[id];
    assert.equal(l.area, 'app', id);
    assert.equal(l.install.style, 'app', id);
    assert.equal(l.manifest, '', id);
    assert.ok(l.markers.length && l.marker_match.length && l.watch, id);
  }
  assert.ok(LANG.ios.markers.includes('{folder}.xcodeproj/project.pbxproj'));
  assert.equal(LANG.ios.install.hints_if.Podfile.includes('pod install'), true);
});

test('React：react-dom 加建置工具才算；函式庫（main、exports、peerDependencies）不算', () => {
  const l = LANG.react;
  assert.ok(markerOk(l, '{"private":true,"dependencies":{"react":"19","react-dom":"19"},"devDependencies":{"vite":"6"}}'));
  assert.ok(markerOk(l, '{"dependencies":{"next":"15","react-dom":"19"}}'));
  assert.ok(!markerOk(l, '{"dependencies":{"react-dom":"19"}}'), '沒有建置工具');
  assert.ok(!markerOk(l, '{"main":"dist/index.js","devDependencies":{"vite":"6","react-dom":"19"}}'), '函式庫');
  assert.ok(!markerOk(l, '{"peerDependencies":{"react-dom":"19"},"devDependencies":{"vite":"6"}}'), '函式庫');
});

test('Vue：vue 加建置工具才算，函式庫不算；React 應用不會被當成 Vue', () => {
  const l = LANG.vue;
  assert.ok(markerOk(l, '{"dependencies":{"vue":"3"},"devDependencies":{"vite":"6"}}'));
  assert.ok(markerOk(l, '{"dependencies":{"vue":"2"},"devDependencies":{"@vue/cli-service":"5"}}'));
  assert.ok(markerOk(l, '{"devDependencies":{"nuxt":"3","vue":"3"}}'));
  assert.ok(!markerOk(l, '{"main":"dist/index.js","peerDependencies":{"vue":"3"},"devDependencies":{"vite":"6"}}'), '函式庫');
  assert.ok(!markerOk(l, '{"dependencies":{"react-dom":"19"},"devDependencies":{"vite":"6"}}'), 'React');
});

test('純前端（html）：index.html 有 script；有 package.json 的不算', () => {
  const l = LANG.html;
  assert.ok(markerOk(l, '<!DOCTYPE html><html><body><script src="app.js"></script></body></html>'));
  assert.ok(!markerOk(l, '<!DOCTYPE html><html><body>只有文字</body></html>'), '沒有 JavaScript');
  assert.ok(l.exclude_markers.includes('package.json'));
});

test('iOS 與 Android 的內容判斷', () => {
  assert.ok(markerOk(LANG.ios, 'buildSettings = { SDKROOT = iphoneos; };'));
  assert.ok(markerOk(LANG.ios, "platform :ios, '15.0'"));
  assert.ok(!markerOk(LANG.ios, 'SDKROOT = macosx;'), 'macOS 應用');
  assert.ok(markerOk(LANG.android, 'plugins { id("com.android.application") }'));
  assert.ok(markerOk(LANG.android, 'plugins { alias(libs.plugins.android.application) }'));
  assert.ok(markerOk(LANG.android, 'defaultConfig { applicationId = "io.element.android.x" }'));
  assert.ok(!markerOk(LANG.android, 'plugins { id("com.android.library") }'), '函式庫模組');
});

test('Flutter、React Native、Electron、Tauri 的判斷（2.4）', () => {
  assert.ok(markerOk(LANG.flutter, "void main() {\n  runApp(const MyApp());\n}"));
  assert.ok(!markerOk(LANG.flutter, 'library fl_chart;'), '套件');
  assert.ok(markerOk(LANG.reactnative, '{"expo":{"name":"My App","slug":"my-app"}}'));
  assert.ok(markerOk(LANG.reactnative, '{"name":"Rainbow","displayName":"Rainbow"}'));
  assert.ok(markerOk(LANG.reactnative, 'module.exports = () => ({ expo: { name: "Bluesky" } })'), 'app.config.js');
  assert.ok(!markerOk(LANG.reactnative, '{"name":"something"}'));
  assert.ok(markerOk(LANG.electron, '{"main":"main.js","devDependencies":{"electron":"33"}}'));
  assert.ok(markerOk(LANG.electron, '{"devDependencies":{"electron":"33","electron-vite":"3"}}'), '沒有 main 但有打包工具');
  assert.ok(!markerOk(LANG.electron, '{"main":"index.js","types":"index.d.ts","devDependencies":{"electron":"33"}}'), '函式庫');
  assert.ok(!markerOk(LANG.electron, '{"dependencies":{"electron":"33"}}'), '只有 electron');
  assert.ok(LANG.tauri.markers.includes('src-tauri/tauri.conf.json'));
  for (const id of ['react', 'vue']) assert.ok(LANG[id].exclude_markers.includes('src-tauri/tauri.conf.json'), `${id} 不收 Tauri 應用`);
});
