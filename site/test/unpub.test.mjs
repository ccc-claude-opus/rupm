// 2.6：GitHub 上還沒發佈的套件（不連網的部分）
import test from 'node:test';
import assert from 'node:assert/strict';
import { cargoName, packageJsonName, pyprojectName, setupPyName, githubOf, sameRepo, installSnippet, toUnpublished } from '../src/unpub.js';

test('manifest 的套件名稱', () => {
  assert.equal(cargoName('[workspace]\nmembers = ["a"]\n\n[package]\nname = "nanoda_lib"\nversion = "0.4.33"\n'), 'nanoda_lib');
  assert.equal(cargoName('[workspace]\nmembers = ["a", "b"]\n'), null, '只有 workspace');
  assert.equal(cargoName('[dependencies]\nname = "x"\n'), null, '別的 table 的 name 不算');
  assert.equal(packageJsonName('{"name":"twinspark","main":"dist/twinspark.js","files":["dist"]}'), 'twinspark');
  assert.equal(packageJsonName('{"name":"my-app","private":true,"exports":"./a.js"}'), null, 'private 是應用');
  assert.equal(packageJsonName('{"name":"desk","main":"main.js","devDependencies":{"electron":"^30"},"files":["x"]}'), null, 'Electron 應用');
  assert.equal(packageJsonName('{"name":"site","scripts":{"dev":"vite"}}'), null, '沒有 exports/module/types/files/bin');
  assert.equal(packageJsonName('not json'), null);
  assert.equal(pyprojectName('[build-system]\nrequires = ["hatchling"]\n[project]\nname = "ugrd"\n'), 'ugrd');
  assert.equal(pyprojectName('[tool.poetry]\nname = "poetry-pkg"\n'), 'poetry-pkg');
  assert.equal(setupPyName('from setuptools import setup\nsetup(name="itsdangerous", version="2.2")'), 'itsdangerous');
  assert.equal(setupPyName('setup(name="pre_commit_placeholder_package")'), null, 'pre-commit 的佔位名稱');
});

test('registry 記的 repo：改名或轉移的也算同一個專案', () => {
  assert.deepEqual(githubOf('git+https://github.com/mweststrate/use-immer.git'), ['mweststrate', 'use-immer']);
  assert.deepEqual(githubOf('git@github.com:a/b.git'), ['a', 'b']);
  assert.deepEqual(githubOf('https://github.com/tox-dev/toml-fmt/tree/main/pyproject-fmt'), ['tox-dev', 'toml-fmt']);
  assert.equal(githubOf('https://gitlab.com/a/b'), null);
  assert.ok(sameRepo('git+https://github.com/mweststrate/use-immer.git', 'immerjs/use-immer'), '轉移（同名）');
  assert.ok(sameRepo('https://github.com/JohannesKlauss/react-keymap-hook', 'JohannesKlauss/react-hotkeys-hook'), '改名（同擁有者）');
  assert.ok(!sameRepo('https://github.com/other/thing', 'a/b'), '別人的同名套件');
});

test('安裝指令與套件格式', () => {
  assert.equal(installSnippet('rust', 'a/b', 'b-core').snippet, 'cargo add --git https://github.com/a/b b-core');
  assert.equal(installSnippet('npm', 'a/b', 'b').snippet, 'npm install github:a/b');
  assert.match(installSnippet('pip', 'a/b', 'b_py').snippet, /^pip install git\+https:\/\/github\.com\/a\/b\n# requirements\.txt：b_py @ git\+https:\/\/github\.com\/a\/b$/);
  const p = toUnpublished('npm', { full_name: 'a/b', description: 'd', stargazers_count: 5, pushed_at: '2026-01-02T00:00:00Z', license: { spdx_id: 'MIT' }, html_url: 'https://github.com/a/b', default_branch: 'main' }, 'b');
  assert.equal(p.name, 'a/b');
  assert.equal(p.package, 'b');
  assert.equal(p.unpublished, true);
  assert.equal(p.stars, 5);
  assert.equal(p.updated, '2026-01-02');
  assert.equal(p.license, 'MIT');
});
