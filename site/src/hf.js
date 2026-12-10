// AI 模型（2.2）：轉接 Hugging Face Hub 的 API（https://huggingface.co/api/models）。
// 模型不放進 rupm 索引：搜尋、熱門、模型頁都直接查 Hugging Face；rupm install 用 hf download 下載，rupm.lock 記 commit（sha）。

const HF = 'https://huggingface.co';

/** 常用的任務（pipeline_tag）；網站的任務選單用同一份 */
export const TASKS = [
  'text-generation', 'image-text-to-text', 'text-to-image', 'image-to-image', 'text-to-video', 'text-to-speech',
  'automatic-speech-recognition', 'feature-extraction', 'sentence-similarity', 'text-classification', 'token-classification',
  'translation', 'summarization', 'fill-mask', 'zero-shot-classification', 'image-classification', 'object-detection',
  'image-segmentation', 'depth-estimation', 'image-to-text', 'audio-classification',
];

const ID_RE = /^[\w.-]+(\/[\w.-]+)?$/;

async function get(path, ua) {
  const res = await fetch(`${HF}${path}`, { headers: { 'user-agent': ua, accept: 'application/json' } });
  if (res.status === 404 || res.status === 401) return null;
  if (!res.ok) throw new Error(`Hugging Face 回應 ${res.status}`);
  return res.json();
}

const license = (m) => (m.cardData && m.cardData.license) || ((m.tags || []).find((t) => t.startsWith('license:')) || '').slice(8);

/** Hugging Face 的模型資料 → rupm 的套件格式（stars 是按讚數） */
export function toModel(m) {
  const size = Array.isArray(m.siblings) && m.siblings.some((s) => s.size) ? m.siblings.reduce((n, s) => n + (s.size || 0), 0) : undefined;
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
    url: `${HF}/${m.id || m.modelId}`,
    homepage: `${HF}/${m.id || m.modelId}`,
  };
}

const taskQuery = (task) => (task && TASKS.includes(task) ? `&pipeline_tag=${encodeURIComponent(task)}` : '');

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
