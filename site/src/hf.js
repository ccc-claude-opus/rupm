// AI 模型（2.2）與資料集（2.5）：轉接 Hugging Face Hub 的 API（https://huggingface.co/api/models、/api/datasets）。
// 不放進 rupm 索引：搜尋、熱門、模型頁都直接查 Hugging Face；rupm install 用 hf download 下載，rupm.lock 記 commit（sha）。
// GGUF 模型（2.5）：rupm install 只下載一個量化版本（預設 Q4_K_M），rupm serve / rupm run 交給 llama.cpp。

const HF = 'https://huggingface.co';

/** 常用的任務（pipeline_tag）；網站的任務選單用同一份 */
export const TASKS = [
  'text-generation', 'image-text-to-text', 'text-to-image', 'image-to-image', 'text-to-video', 'text-to-speech',
  'automatic-speech-recognition', 'feature-extraction', 'sentence-similarity', 'text-classification', 'token-classification',
  'translation', 'summarization', 'fill-mask', 'zero-shot-classification', 'image-classification', 'object-detection',
  'image-segmentation', 'depth-estimation', 'image-to-text', 'audio-classification',
];

const ID_RE = /^[\w.-]+(\/[\w.-]+)?$/;

/** 「可在本機執行」：只看有 GGUF 檔的模型（跟任務一起放在任務選單） */
export const GGUF = 'gguf';
export const validTask = (t) => !t || t === GGUF || TASKS.includes(t);

// GGUF 檔案的挑法；CLI（src/hf.rs 的 pick_gguf）用同一套規則
const SPLIT_RE = /-(\d{5})-of-(\d{5})\.gguf$/i;
const QUANT_RE = /((?:UD-)?(?:IQ\d\w*|Q\d\w*|BF16|F16|F32|MXFP4\w*))$/i;
export const QUANT_ORDER = ['Q4_K_M', 'Q4_K_S', 'Q4_0', 'IQ4_XS', 'IQ4_NL', 'Q5_K_M', 'Q6_K', 'Q8_0', 'BF16', 'F16'];

/** repo 裡的 GGUF 檔：分割檔只列第一個（大小是全部加起來），不含視覺模型的 mmproj */
export function ggufFiles(siblings) {
  const out = [];
  for (const s of siblings || []) {
    const f = s.rfilename || '';
    if (!/\.gguf$/i.test(f) || /mmproj/i.test(f)) continue;
    const split = f.match(SPLIT_RE);
    if (split && split[1] !== '00001') continue;
    const prefix = split ? f.slice(0, -split[0].length) : null;
    const size = split
      ? (siblings || []).filter((x) => (x.rfilename || '').startsWith(`${prefix}-`) && SPLIT_RE.test(x.rfilename)).reduce((n, x) => n + (x.size || 0), 0)
      : s.size;
    const stem = (prefix || f.slice(0, -5)).split('/').pop();
    const q = stem.match(QUANT_RE);
    out.push({ file: f, quant: q ? q[1].toUpperCase() : stem, size: size || undefined, parts: split ? Number(split[2]) : 1 });
  }
  return out;
}

/** 預設的量化版本：照 QUANT_ORDER；都沒有就用最小的檔案 */
export function defaultGguf(files) {
  for (const q of QUANT_ORDER) {
    const hit = files.find((f) => f.quant === q);
    if (hit) return hit;
  }
  return [...files].sort((a, b) => (a.size || 0) - (b.size || 0))[0];
}

async function get(path, ua) {
  const res = await fetch(`${HF}${path}`, { headers: { 'user-agent': ua, accept: 'application/json' } });
  if (res.status === 404 || res.status === 401) return null;
  if (!res.ok) throw new Error(`Hugging Face 回應 ${res.status}`);
  return res.json();
}

const license = (m) => (m.cardData && m.cardData.license) || ((m.tags || []).find((t) => t.startsWith('license:')) || '').slice(8);

const total = (m) => (Array.isArray(m.siblings) && m.siblings.some((s) => s.size) ? m.siblings.reduce((n, s) => n + (s.size || 0), 0) : undefined);

/** Hugging Face 的模型資料 → rupm 的套件格式（stars 是按讚數） */
export function toModel(m) {
  const size = total(m);
  const gguf = (m.tags || []).includes('gguf') || (m.library_name === 'gguf');
  const files = ggufFiles(m.siblings);
  const def = files.length ? defaultGguf(files) : null;
  return {
    eco: 'hf',
    name: m.id || m.modelId,
    description: [m.pipeline_tag, m.library_name].filter(Boolean).join(' · '),
    task: m.pipeline_tag || '',
    library: m.library_name || '',
    downloads: m.downloads ?? undefined,
    stars: m.likes ?? undefined,
    updated: (m.lastModified || m.createdAt || '').slice(0, 10),
    license: license(m),
    gated: m.gated || false,
    sha: m.sha || '',
    version: m.sha ? m.sha.slice(0, 12) : '',
    params: m.safetensors && m.safetensors.total ? m.safetensors.total : undefined,
    size,
    files: Array.isArray(m.siblings) ? m.siblings.length : undefined,
    gguf: gguf || files.length > 0,
    ...(files.length ? { gguf_files: files, gguf_default: def.quant } : {}),
    url: `${HF}/${m.id || m.modelId}`,
    homepage: `${HF}/${m.id || m.modelId}`,
  };
}

const tagValues = (d, key) => (d.tags || []).filter((t) => t.startsWith(`${key}:`)).map((t) => t.slice(key.length + 1));

/** Hugging Face 的資料集 → rupm 的套件格式 */
export function toDataset(d) {
  const tasks = tagValues(d, 'task_categories');
  const sizes = tagValues(d, 'size_categories');
  return {
    eco: 'dataset',
    name: d.id,
    description: [tasks.join(', '), tagValues(d, 'modality').join(', '), sizes[0]].filter(Boolean).join(' · '),
    tasks, rows: sizes[0] || '', formats: tagValues(d, 'format'), modalities: tagValues(d, 'modality'),
    downloads: d.downloads ?? undefined,
    stars: d.likes ?? undefined,
    updated: (d.lastModified || d.createdAt || '').slice(0, 10),
    license: license(d),
    gated: d.gated || false,
    sha: d.sha || '',
    version: d.sha ? d.sha.slice(0, 12) : '',
    size: total(d),
    files: Array.isArray(d.siblings) ? d.siblings.length : undefined,
    url: `${HF}/datasets/${d.id}`,
    homepage: `${HF}/datasets/${d.id}`,
  };
}

// 模型的任務是 pipeline_tag；資料集的是 task_categories；gguf 是「可在本機執行」
const taskQuery = (task, kind = 'model') => {
  if (!task || !validTask(task)) return '';
  if (task === GGUF) return kind === 'model' ? '&filter=gguf' : '';
  return kind === 'model' ? `&pipeline_tag=${encodeURIComponent(task)}` : `&filter=task_categories:${encodeURIComponent(task)}`;
};

/** 搜尋模型（依下載數），task 是任務過濾 */
export async function searchHF(q, limit, task, ua) {
  const list = await get(`/api/models?search=${encodeURIComponent(q)}&limit=${limit}&sort=downloads&direction=-1${taskQuery(task)}`, ua);
  return (list || []).map(toModel);
}

/** 熱門模型（Hugging Face 的 trending） */
export async function topHF(limit, task, ua) {
  const list = await get(`/api/models?limit=${limit}&sort=trendingScore${taskQuery(task)}`, ua);
  return (list || []).map(toModel);
}

/** 單一模型（含檔案大小） */
export async function infoHF(id, ua) {
  if (!ID_RE.test(id)) return null;
  const m = await get(`/api/models/${id}?blobs=true`, ua);
  return m && toModel(m);
}

/** 搜尋資料集（依下載數） */
export async function searchHFData(q, limit, task, ua) {
  const list = await get(`/api/datasets?search=${encodeURIComponent(q)}&limit=${limit}&sort=downloads&direction=-1${taskQuery(task, 'dataset')}`, ua);
  return (list || []).map(toDataset);
}

/** 熱門資料集 */
export async function topHFData(limit, task, ua) {
  const list = await get(`/api/datasets?limit=${limit}&sort=trendingScore${taskQuery(task, 'dataset')}`, ua);
  return (list || []).map(toDataset);
}

/** 單一資料集（含檔案大小） */
export async function infoHFData(id, ua) {
  if (!ID_RE.test(id)) return null;
  const d = await get(`/api/datasets/${id}?blobs=true`, ua);
  return d && toDataset(d);
}
