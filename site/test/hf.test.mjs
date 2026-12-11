// AI 模型（2.2）：Hugging Face 的資料轉成 rupm 的格式（不連網）
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { toModel, toDataset, ggufFiles, defaultGguf, validTask, TASKS } from '../src/hf.js';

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

test('GGUF：只列 .gguf（不含 mmproj），分割檔算一個，預設 Q4_K_M（2.5）', () => {
  const sib = [
    { rfilename: 'README.md', size: 1 }, { rfilename: 'Qwen3-0.6B-Q8_0.gguf', size: 639 }, { rfilename: 'Qwen3-0.6B-Q4_K_M.gguf', size: 397 },
    { rfilename: 'Qwen3-0.6B-UD-Q4_K_XL.gguf', size: 405 }, { rfilename: 'mmproj-F16.gguf', size: 100 },
    { rfilename: 'BF16/Big-BF16-00001-of-00002.gguf', size: 600 }, { rfilename: 'BF16/Big-BF16-00002-of-00002.gguf', size: 500 },
  ];
  const f = ggufFiles(sib);
  assert.deepEqual(f.map((x) => x.quant), ['Q8_0', 'Q4_K_M', 'UD-Q4_K_XL', 'BF16']);
  assert.deepEqual(f.find((x) => x.quant === 'BF16'), { file: 'BF16/Big-BF16-00001-of-00002.gguf', quant: 'BF16', size: 1100, parts: 2 });
  assert.equal(defaultGguf(f).quant, 'Q4_K_M');
  assert.equal(defaultGguf(ggufFiles([{ rfilename: 'smollm2-360m-instruct-q8_0.gguf', size: 386 }])).quant, 'Q8_0');
  const m = toModel({ id: 'Qwen/Qwen3-0.6B-GGUF', tags: ['gguf'], siblings: sib });
  assert.equal(m.gguf, true);
  assert.equal(m.gguf_default, 'Q4_K_M');
  assert.equal(toModel({ id: 'a/b', siblings: [{ rfilename: 'model.safetensors' }] }).gguf, false);
  assert.ok(validTask('gguf') && validTask('') && !validTask('nope'));
});

test('toDataset：任務、資料筆數、格式（2.5）', () => {
  const d = toDataset({ id: 'rajpurkar/squad', likes: 5, downloads: 9, sha: '7b6d24c440a36b6815f21b70d25016731768db1f',
    tags: ['task_categories:question-answering', 'license:cc-by-sa-4.0', 'size_categories:10K<n<100K', 'format:parquet', 'modality:text'],
    siblings: [{ size: 10 }, { size: 6 }] });
  assert.equal(d.eco, 'dataset');
  assert.deepEqual(d.tasks, ['question-answering']);
  assert.equal(d.rows, '10K<n<100K');
  assert.deepEqual(d.formats, ['parquet']);
  assert.equal(d.license, 'cc-by-sa-4.0');
  assert.equal(d.size, 16);
  assert.equal(d.url, 'https://huggingface.co/datasets/rajpurkar/squad');
  assert.equal(d.description, 'question-answering · text · 10K<n<100K');
});
