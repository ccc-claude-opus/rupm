// 2.1 應用類（iOS、Android、React）：收錄時的判斷（markers 與內容）
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { LANG } from '../src/langs.js';
import { markerOk } from '../src/publish.js';

test('應用描述檔：area = app、style = app、沒有 manifest', () => {
  for (const id of ['ios', 'android', 'react']) {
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

test('iOS 與 Android 的內容判斷', () => {
  assert.ok(markerOk(LANG.ios, 'buildSettings = { SDKROOT = iphoneos; };'));
  assert.ok(markerOk(LANG.ios, "platform :ios, '15.0'"));
  assert.ok(!markerOk(LANG.ios, 'SDKROOT = macosx;'), 'macOS 應用');
  assert.ok(markerOk(LANG.android, 'plugins { id("com.android.application") }'));
  assert.ok(markerOk(LANG.android, 'plugins { alias(libs.plugins.android.application) }'));
  assert.ok(markerOk(LANG.android, 'defaultConfig { applicationId = "io.element.android.x" }'));
  assert.ok(!markerOk(LANG.android, 'plugins { id("com.android.library") }'), '函式庫模組');
});
