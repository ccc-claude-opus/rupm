// AI 模型（2.2）：Hugging Face 的資料轉成 rupm 的格式（不連網）
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { toModel, TASKS } from '../src/hf.js';

test('toModel：按讚當星數、任務、授權、大小、參數量、需要申請', () => {
  const m = toModel({
    id: 'Qwen/Qwen3-0.6B', pipeline_tag: 'text-generation', library_name: 'transformers', downloads: 12, likes: 3,
    lastModified: '2025-07-26T03:46:27.000Z', sha: 'c1899de289a04d12100db370d81485cdf75e47ca', gated: false,
    cardData: { license: 'apache-2.0' }, safetensors: { total: 751632384 }, siblings: [{ size: 10 }, { size: 32 }],
  });
  assert.equal(m.eco, 'hf');
  assert.equal(m.name, 'Qwen/Qwen3-0.6B');
  assert.equal(m.stars, 3);
  assert.equal(m.task, 'text-generation');
  assert.equal(m.description, 'text-generation · transformers');
  assert.equal(m.license, 'apache-2.0');
  assert.equal(m.version, 'c1899de289a0');
  assert.equal(m.size, 42);
  assert.equal(m.files, 2);
  assert.equal(m.params, 751632384);
  assert.equal(m.updated, '2025-07-26');
  assert.equal(m.url, 'https://huggingface.co/Qwen/Qwen3-0.6B');
  // 搜尋結果沒有 cardData：授權從 tags 拿；沒有檔案大小
  const s = toModel({ id: 'meta-llama/Llama-3.2-1B', tags: ['license:llama3.2'], gated: 'manual', siblings: [{ rfilename: 'a' }] });
  assert.equal(s.license, 'llama3.2');
  assert.equal(s.gated, 'manual');
  assert.equal(s.size, undefined);
});

test('任務清單跟網站的選單一致', async () => {
  const src = await import('node:fs').then((fs) => fs.readFileSync(new URL('../public/app.js', import.meta.url), 'utf8'));
  const ids = [...src.slice(src.indexOf('const TASKS = ['), src.indexOf('const TASK_LABEL')).matchAll(/\['([a-z-]+)', '/g)].map((m) => m[1]);
  assert.deepEqual(ids, TASKS);
});
