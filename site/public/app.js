(() => {
  'use strict';
  const app = document.getElementById('app'), input = document.getElementById('search-input');
  const form = document.getElementById('search-form'), tabs = document.getElementById('ecosystem-tabs');
  const ECO = {
    lean: { label: 'Lean', manifest: 'lakefile.toml' }, cpp: { label: 'C/C++', manifest: 'conanfile.txt' },
    rust: { label: 'Rust', manifest: 'Cargo.toml' }, npm: { label: 'npm', manifest: 'package.json' },
    pip: { label: 'Python (pip)', manifest: 'requirements.txt' },
    app: { label: 'Cloudflare', manifest: 'rucloud deploy' },
  };
  for (const id of Object.keys(ECO)) ECO[id].area = id === 'app' ? 'app' : 'lib';
  const INDEXED = ['lean', 'cpp', 'app']; // /api/ecosystems 回來後補上描述檔的語言
  // 領域（2.0）：最上面的領域選單；每個領域的語言列只放常用的，其他放在「更多語言」選單（依類別分組）與語言目錄（#langs）
  const AREAS = [['lib', '軟體套件'], ['app', '應用'], ['hw', '硬體專案'], ['ai', 'AI 模型'], ['data', '資料集']];
  const AREA_LABEL = Object.fromEntries(AREAS);
  const HOT = { lib: '熱門套件', app: '熱門應用', hw: '熱門套件', ai: '熱門模型' };
  const PRIMARY = { lib: ['lean', 'cpp'], app: ['app', 'react', 'vue', 'html', 'flutter', 'ios', 'android'], hw: ['arduino', 'platformio', 'verilog', 'veryl'], ai: ['hf', 'dataset'] };
  // Hugging Face 的模型與資料集（按讚、下載數、hf download）
  const HFE = (eco) => eco === 'hf' || eco === 'dataset';
  // 不在 rupm 索引、但有熱門清單（/api/top）的來源
  const TOP_EXTRA = ['hf', 'dataset', 'arduino', 'platformio'];
  // AI 模型的任務（Hugging Face 的 pipeline_tag；跟 site/src/hf.js 的 TASKS 一致）
  const TASKS = [
    ['text-generation', '文字生成'], ['image-text-to-text', '圖文對話（多模態）'], ['text-to-image', '文字生成圖片'],
    ['image-to-image', '圖片轉圖片'], ['text-to-video', '文字生成影片'], ['text-to-speech', '文字轉語音'],
    ['automatic-speech-recognition', '語音辨識'], ['feature-extraction', '特徵擷取（嵌入）'], ['sentence-similarity', '句子相似度'],
    ['text-classification', '文字分類'], ['token-classification', '詞元分類（命名實體）'], ['translation', '翻譯'],
    ['summarization', '摘要'], ['fill-mask', '填空'], ['zero-shot-classification', '零樣本分類'],
    ['image-classification', '圖片分類'], ['object-detection', '物體偵測'], ['image-segmentation', '影像分割'],
    ['depth-estimation', '深度估計'], ['image-to-text', '圖片轉文字'], ['audio-classification', '聲音分類'],
  ];
  const TASK_LABEL = Object.fromEntries(TASKS);
  // 不是任務：只看有 GGUF 檔、可以用 rupm serve（llama.cpp）在本機執行的模型
  TASK_LABEL.gguf = '可在本機執行（GGUF）';
  const taskSelect = document.getElementById('task-select');
  let currentTask = '';
  if (taskSelect) for (const [id, label] of [['gguf', TASK_LABEL.gguf], ...TASKS]) taskSelect.append(new Option(label, id));
  // 2.6：Rust、npm、Python 的來源：官方 registry 上已發佈的、GitHub 上還沒發佈的
  const SRC_ECOS = ['rust', 'npm', 'pip'];
  const SRC_LABEL = { all: '已發佈與未發佈', published: '已發佈', unpublished: '未發佈（只在 GitHub）' };
  const REGISTRY = { rust: 'crates.io', npm: 'npm', pip: 'PyPI' };
  const srcSelect = document.getElementById('src-select');
  let currentSrc = 'all';
  const AI_CODE = `rupm search qwen --area ai                 # 搜尋模型（--task text-generation 只看某個任務）
rupm install hf:Qwen/Qwen3-0.6B            # hf download 到 Hugging Face 快取，rupm.lock 記下 commit
rupm install hf:Qwen/Qwen3-0.6B --to models/qwen   # 改放進專案的資料夾
rupm install                               # 別人 clone 專案後，照 rupm.lock 下載同一個版本
rupm serve hf:Qwen/Qwen3-0.6B              # 用 llama.cpp 在本機提供 OpenAI 相容的 API（自動找 GGUF 版本）
rupm run hf:Qwen/Qwen3-0.6B                # 在終端機直接對話
rupm install dataset:rajpurkar/squad       # 資料集`;
  const POPULAR = { lib: ['rust', 'npm', 'pip'] };
  const HERO = {
    lib: ['rupm 多語言套件搜尋', 'rupm 替 Lean（lake）與 C/C++（conan / CMake）整理 GitHub 上最重要的前 100 個套件；Rust、npm、pip、Go、Ruby 等直接轉接官方 registry。'],
    app: ['應用', '可以直接跑、部署或改寫的完整專案：Cloudflare Workers / rucloud 應用（rupm install 直接部署）、React 與 Vue 網頁應用、純前端（HTML + CSS + JavaScript）應用、iOS、Android、Flutter 與 React Native 行動應用、Electron 與 Tauri 桌面應用（rupm install 下載並告訴你怎麼跑起來）。'],
    hw: ['硬體專案', '嵌入式、晶片設計與 FPGA：Arduino 與 PlatformIO 的函式庫（rupm install 呼叫 arduino-cli、pio），以及 Verilog / SystemVerilog、Veryl 的 IP 與套件。'],
    ai: ['AI 模型', '搜尋 Hugging Face 上的模型：依任務過濾，模型頁顯示參數量、大小、授權與是否需要申請；rupm install 用 hf download 下載，並在 rupm.lock 記下版本，讓整個團隊用同一個模型。'],
  };
  const areaSelect = document.getElementById('area-select');
  const ecoButtons = document.getElementById('eco-buttons');
  let currentArea = 'lib';
  const areaOf = (eco) => (ECO[eco] && ECO[eco].area) || 'lib';
  const primary = () => PRIMARY[currentArea] || [];
  const CATEGORIES = [
    ['proof', '證明與數學'], ['systems', '系統程式'], ['web', '網頁與伺服器'], ['general', '應用程式'],
    ['functional', '函數式'], ['science', '科學計算'], ['hardware', '硬體描述'], ['mobile', '行動應用'], ['desktop', '桌面應用'], ['ml', '機器學習'], ['embedded', '嵌入式'],
  ];
  const moreLangs = document.getElementById('more-langs');
  const INSTALL_CODE = `cargo install rupm
rupm search json
rupm install lean:mathlib
rupm install cpp:fmt
rupm install app:friendbook      # 部署到 rucloud（--wrangler 改部署到 Cloudflare）`;
  const PUBLISH_CODE = `rupm login                 # 用 gh 的登入，或貼上 GitHub token
cd my-lean-lib            # 或 repo 裡的子資料夾，例如 apps/blog
rupm publish              # 自動判斷 lean / cpp / app
rupm publish --name mylib # 名稱重複時換一個
rupm publish --github     # 或用 owner/repo[/子資料夾] 當名稱`;
  let debounceTimer = 0, renderToken = 0, currentEco = 'all', lastReturnHash = '#eco=all';
  // 搜尋範圍：all 名稱與說明、name 只搜名稱、desc 只搜說明（網址的 in=）
  const SCOPES = { all: '名稱與說明', name: '只搜名稱', desc: '只搜說明' };
  const scopeSelect = document.getElementById('search-scope');
  let currentScope = 'all';
  const esc = (value) => String(value ?? '').replace(/[&<>"']/g, (char) => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  })[char]);
  const isEco = (eco) => Object.prototype.hasOwnProperty.call(ECO, eco);
  const numeric = (value) => value !== null && value !== '' && Number.isFinite(Number(value));
  const compact = (value) => {
    const number = Number(value);
    if (!Number.isFinite(number)) return String(value ?? '');
    for (const [size, suffix] of [[1e9, 'B'], [1e6, 'M'], [1e3, 'k']]) {
      if (Math.abs(number) >= size) return `${parseFloat((number / size).toFixed(1))}${suffix}`;
    }
    return String(Math.round(number));
  };
  const bytes = (n) => {
    if (!numeric(n)) return '—';
    for (const [size, unit] of [[1e12, 'TB'], [1e9, 'GB'], [1e6, 'MB'], [1e3, 'KB']]) if (n >= size) return `${(n / size).toFixed(1)} ${unit}`;
    return `${n} B`;
  };
  const exact = (value) => numeric(value) ? Number(value).toLocaleString('zh-TW') : '—';
  const safeUrl = (value) => {
    try {
      const url = new URL(String(value));
      return ['http:', 'https:'].includes(url.protocol) ? url.href : '';
    } catch { return ''; }
  };
  const pkgHref = (eco, name) => `#pkg=${encodeURIComponent(eco)}/${encodeURIComponent(name)}`;
  async function api(path) {
    const response = await fetch(path, { headers: { Accept: 'application/json' } });
    let data = {};
    try { data = await response.json(); } catch { /* 回應不是 JSON */ }
    if (!response.ok) throw new Error(data.error || `HTTP ${response.status}`);
    return data;
  }
  async function refreshEcosystems() {
    try {
      const ecosystems = await api('/api/ecosystems');
      for (const item of ecosystems) {
        const e = ECO[item.id] || (ECO[item.id] = { label: String(item.label || item.id), manifest: '' });
        if (item.manifest) e.manifest = String(item.manifest);
        e.category = String(item.category || 'general');
        e.source = String(item.source || '');
        e.tool = String(item.tool || '');
        e.indexed = !!item.indexed;
        e.area = String(item.area || 'lib');
        if (item.indexed && !INDEXED.includes(item.id)) INDEXED.push(item.id);
      }
      buildMoreMenu();
    } catch { /* 靜態備用資料仍可使用 */ }
  }
  // 「更多語言」選單：常用分頁以外的語言，依類別用 <optgroup> 分組
  function buildMoreMenu() {
    if (!moreLangs) return;
    const shown = primary().filter((id) => ECO[id]);
    if (ecoButtons) {
      ecoButtons.innerHTML = ['all', ...shown].map((id) =>
        `<button type="button" data-eco="${esc(id)}" aria-pressed="false">${id === 'all' ? '全部' : esc(ECO[id].label)}</button>`).join('');
    }
    moreLangs.length = 1;
    const popular = (POPULAR[currentArea] || []).filter((id) => ECO[id]);
    if (popular.length) {
      const group = document.createElement('optgroup');
      group.label = '常用';
      for (const id of popular) group.append(new Option(ECO[id].label, id));
      moreLangs.append(group);
    }
    for (const [cat, label] of CATEGORIES) {
      const ids = Object.keys(ECO).filter((id) => areaOf(id) === currentArea && !shown.includes(id) && !popular.includes(id) && ECO[id].category === cat)
        .sort((a, b) => ECO[a].label.localeCompare(ECO[b].label));
      if (!ids.length) continue;
      const group = document.createElement('optgroup');
      group.label = label;
      for (const id of ids) group.append(new Option(ECO[id].label, id));
      moreLangs.append(group);
    }
    moreLangs.hidden = moreLangs.length <= 1; // 這個領域沒有其他語言
    updateTabs();
  }
  function renderLangs() {
    const ids = Object.keys(ECO);
    const table = (list) => `<div class="table-wrap"><table class="langs-table"><thead><tr><th>語言（代號）</th><th>套件來源</th><th>專案檔</th><th>工具</th><th>方式</th></tr></thead><tbody>${list.map((id) => {
      const e = ECO[id];
      return `<tr><td class="lang-name"><a href="#eco=${esc(id)}">${esc(e.label)}</a> <code>${esc(id)}</code></td>
        <td data-label="套件來源">${esc(e.source || '—')}</td><td data-label="專案檔"><code>${esc(e.manifest || '—')}</code></td>
        <td data-label="工具">${esc(e.tool || '—')}</td><td data-label="方式">${e.indexed ? 'rupm 索引' : '轉接'}</td></tr>`;
    }).join('')}</tbody></table></div>`;
    // 目前的領域放最前面，其餘照 AREAS 的順序
    const order = [currentArea, ...AREAS.map(([a]) => a).filter((a) => a !== currentArea)];
    const sections = order.map((area) => {
      const inArea = ids.filter((id) => areaOf(id) === area);
      const body = inArea.length
        ? CATEGORIES.map(([cat, label]) => {
          const list = inArea.filter((id) => (ECO[id].category || 'general') === cat);
          return list.length ? `<h3 class="langs-category">${esc(label)}</h3>${table(list)}` : '';
        }).join('')
        : `<p class="muted">即將推出</p>`;
      return `<section class="section" id="area-${area}"><h2 class="section-title">${esc(AREA_LABEL[area])}<span class="result-count">（${inArea.length}）</span></h2>${body}</section>`;
    }).join('');
    app.innerHTML = `<section class="hero"><h1>語言目錄</h1><p>rupm 分成四大領域，共 ${ids.length} 種語言或來源。安裝時寫成 <code>rupm install 代號:名稱</code>；「rupm 索引」是 rupm 自己整理的套件，「轉接」直接查官方的套件庫。</p></section>${sections}`;
    document.title = 'rupm — 語言目錄';
  }
  function copyButton(command) {
    return `<button type="button" class="copy-button" data-copy="${esc(command)}">複製</button>`;
  }
  function hotItem(pkg, eco) {
    const stars = numeric(pkg.stars) ? `<span class="hot-stars">${HFE(eco) ? '♥' : '★'} ${compact(pkg.stars)}</span>` : '';
    return `<li class="hot-item">
      <div class="hot-item-header"><a class="hot-name" href="${pkgHref(eco, pkg.name)}">${esc(pkg.name)}</a>${stars}</div>
      <p class="hot-description">${esc(pkg.description || '暫無描述')}</p>
    </li>`;
  }
  function hotList(packages, eco, full = false) {
    const items = packages.length ? packages.map((pkg) => hotItem(pkg, eco)).join('') : '<li class="empty-inline">暫無套件</li>';
    return `<ul class="hot-list${full ? ' hot-list-full' : ''}">${items}</ul>`;
  }
  // 使用者用 rupm publish 收錄的套件
  function userBadge(pkg) {
    if (pkg.origin === 'watch') return '<span class="tag tag-user" title="rupm 監控 GitHub 時自動發現並加入">自動發現</span>';
    return pkg.origin === 'user' ? `<span class="tag tag-user" title="由 ${esc(pkg.publisher)} 用 rupm publish 收錄">使用者收錄 · ${esc(pkg.publisher)}</span>` : '';
  }
  function resultCard(pkg, fallbackEco) {
    const eco = isEco(pkg.eco) ? pkg.eco : fallbackEco;
    const label = ECO[eco]?.label || eco;
    const version = pkg.version ? `<span class="result-version">${esc(pkg.version)}</span>` : '';
    // AI 模型：下載數比按讚數有意義，兩個都顯示
    const metric = HFE(eco)
      ? `<span class="result-stat">↓ ${compact(pkg.downloads || 0)} 下載 · ♥ ${compact(pkg.stars || 0)}</span>`
      : numeric(pkg.stars)
      ? `<span class="result-stat">★ ${compact(pkg.stars)}</span>`
      : numeric(pkg.downloads)
        ? `<span class="result-stat">↓ ${compact(pkg.downloads)} 下載</span>` : '';
    const command = pkg.rupm || `rupm install ${eco}:${pkg.name}`;
    const by = userBadge(pkg) + (pkg.unpublished ? `<span class="tag tag-user" title="還沒發佈到 ${esc(REGISTRY[eco] || '')}，直接從 GitHub 安裝">未發佈 · GitHub</span>` : '');
    return `<li class="result-card">
      <div class="result-main">
        <div class="result-title-row"><a class="result-name" href="${pkgHref(eco, pkg.name)}">${esc(pkg.name)}</a><span class="tag tag-${eco}">${esc(label)}</span>${by}${version}</div>
        <p class="result-description">${esc(pkg.description || '暫無描述')}</p>
      </div>
      <div class="result-side">${metric}${copyButton(command)}</div>
    </li>`;
  }
  function resultGroup(group) {
    if (!isEco(group.eco)) return '';
    const results = Array.isArray(group.results) ? group.results : [];
    // 2.6：GitHub 上還沒發佈的另外列一段
    const unpub = results.filter((p) => p.unpublished);
    const error = (group.error ? `<p class="group-error" role="alert">${esc(group.error)}</p>` : '')
      + (group.github_error ? `<p class="group-error" role="alert">GitHub 搜尋失敗，只列出已發佈的：${esc(group.github_error)}</p>` : '');
    return `<section class="result-group">
      <div class="result-group-header"><h2>${esc(ECO[group.eco].label)}（${results.length}）</h2></div>
      ${error}<ul class="result-list">${results.filter((p) => !p.unpublished).map((pkg) => resultCard(pkg, group.eco)).join('')}</ul>
      ${unpub.length ? `<h3 class="result-subhead">未發佈（只在 GitHub，依星數）（${unpub.length}）</h3><ul class="result-list">${unpub.map((pkg) => resultCard(pkg, group.eco)).join('')}</ul>` : ''}
    </section>`;
  }
  function errorHtml(title, message, backHash = '') {
    const back = backHash ? `<a class="back-link" href="${esc(backHash)}">← 回到搜尋</a>` : '';
    return `<div class="error-box" role="alert"><strong>${esc(title)}</strong><p>${esc(message)}</p>${back}</div>`;
  }
  function githubUrl(pkg) {
    const repo = String(pkg.repo || '');
    if (/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(repo)) return `https://github.com/${repo}`;
    try {
      const url = new URL(String(pkg.repository || ''));
      const [owner, name] = url.pathname.split('/').filter(Boolean);
      if (url.hostname === 'github.com' && owner && name) {
        return `https://github.com/${owner}/${name.replace(/\.git$/, '')}`;
      }
    } catch { /* 不是可解析的網址 */ }
    return '';
  }
  function externalLink(value, text) {
    const url = safeUrl(value);
    return url ? `<a href="${esc(url)}" target="_blank" rel="noopener noreferrer">${esc(text || value)}</a>` : '—';
  }
  async function renderHome(token) {
    app.innerHTML = '<div class="loading" role="status">搜尋中…</div>';
    const area = currentArea;
    const [title, intro] = HERO[area];
    // 照語言列的順序（常用的在前），其餘照原本的順序
    const order = (eco) => { const i = (PRIMARY[area] || []).indexOf(eco); return i < 0 ? 99 : i; };
    const indexed = [...INDEXED, ...TOP_EXTRA].filter((eco) => areaOf(eco) === area).sort((a, b) => order(a) - order(b));
    if (!indexed.length) {
      // 這個領域還沒有收錄任何來源（AI 模型在 2.2 加入）
      app.innerHTML = `<section class="hero"><h1>${esc(title)}</h1><p>${esc(intro)}</p></section>
        <section class="section"><div class="empty-state"><h2>即將推出</h2><p>進度請看 <a href="https://github.com/ccc-claude-opus/rupm/blob/main/doc/roadmap.md" target="_blank" rel="noopener">路線圖</a></p></div></section>`;
      document.title = `rupm — ${title}`;
      return;
    }
    const tops = await Promise.all(indexed.map(async (eco) => {
      try { return { eco, data: await api(`/api/top?eco=${eco}${HFE(eco) && currentTask ? `&task=${currentTask}` : ''}`) }; }
      catch (error) { return { eco, error: error.message }; }
    }));
    const news = await Promise.all(indexed.filter((eco) => INDEXED.includes(eco)).map(async (eco) => {
      try { return { eco, data: await api(`/api/new?eco=${eco}&limit=8`) }; }
      catch (error) { return { eco, error: error.message }; }
    }));
    if (token !== renderToken) return;
    const columns = tops.map(({ eco, data, error }) => {
      const packages = Array.isArray(data?.results) ? data.results.slice(0, 20) : [];
      return `<div class="hot-column">
        <h2>${esc(ECO[eco].label)} ${HOT[areaOf(eco)] || '熱門套件'}</h2>
        ${error ? `<p class="group-error" role="alert">${esc(error)}</p>` : hotList(packages, eco)}
        <a class="see-all" href="#eco=${eco}">${TOP_EXTRA.includes(eco) ? '看更多 →' : '看全部 100 個 →'}</a>
      </div>`;
    }).join('');
    document.title = area === 'lib' ? 'rupm — 多語言套件搜尋' : `rupm — ${title}`;
    const publish = area === 'ai'
      ? `<section class="section"><h2 class="section-title">下載模型</h2><div class="install-panel">
        <p>需要先安裝 Hugging Face 的 CLI（<code>pip install -U huggingface_hub</code>）；要申請才能用的模型（例如 Llama），先在 Hugging Face 網站申請，再用 <code>hf auth login</code> 登入。rupm 不經手你的 token。</p>
        <div class="code-block"><div class="code-heading"><span>Terminal</span>${copyButton(AI_CODE)}</div><pre>${esc(AI_CODE)}</pre></div></div></section>`
      : '';
    app.innerHTML = `<section class="hero"><h1>${esc(title)}</h1><p>${esc(intro)}</p></section>${publish}${area === 'ai' ? '' : `
      <section class="section"><h2 class="section-title">收錄你的專案</h2><div class="install-panel">
        <p>你的專案（Lean、C/C++、Cloudflare、React、Vue、Flutter、iOS、Android、Electron、Tauri、Verilog……）已經放在 GitHub 上？在 repo（或它的子資料夾）裡執行下面的指令就能收錄進 rupm。rupm 用你的 GitHub 身分確認你對那個 repo 有 push 權限；名稱重複時可以換名稱，或用 GitHub 位址當名稱（<code>--github</code>）。</p>
        <div class="code-block"><div class="code-heading"><span>Terminal</span>${copyButton(PUBLISH_CODE)}</div><pre>${esc(PUBLISH_CODE)}</pre></div>
        <p>或是安裝 <a href="https://github.com/apps/rupm-index" target="_blank" rel="noopener">rupm 的 GitHub App</a>：安裝到 repo 就自動收錄，之後 push、release、tag 時索引即時更新。</p>
      </div></section>
      <section class="section"><h2 class="section-title">安裝 rupm CLI</h2><div class="install-panel">
        <p>安裝後即可跨語言搜尋與安裝套件：</p>
        <div class="code-block"><div class="code-heading"><span>Terminal</span>${copyButton(INSTALL_CODE)}</div><pre>${esc(INSTALL_CODE)}</pre></div>
      </div></section>`}
      <section class="section hot-grid">${columns}</section>
      ${news.length ? `<section class="section"><h2 class="section-title">新上架</h2><p class="muted">最近用 rupm publish 收錄、或 rupm 監控 GitHub 時自動發現的套件</p>
        <div class="hot-grid">${news.map(({ eco, data, error }) => `<div class="hot-column"><h2>${esc(ECO[eco].label)}</h2>${error ? `<p class="group-error">${esc(error)}</p>` : hotList(Array.isArray(data?.results) ? data.results : [], eco)}</div>`).join('')}</div>
      </section>` : ''}`;
  }
  async function renderHot(eco, token) {
    app.innerHTML = '<div class="loading" role="status">搜尋中…</div>';
    try {
      const data = await api(`/api/top?eco=${eco}${HFE(eco) && currentTask ? `&task=${currentTask}` : ''}`);
      if (token !== renderToken) return;
      const packages = Array.isArray(data.results) ? data.results.slice(0, 100) : [];
      app.innerHTML = `<section class="section hot-page"><div class="hot-page-header"><h1 class="section-title">${esc(ECO[eco].label)} ${HOT[areaOf(eco)] || '熱門套件'}${HFE(eco) && currentTask ? ` · ${esc(TASK_LABEL[currentTask])}` : ''}</h1><span class="result-count">共 ${packages.length} 個</span></div>${hotList(packages, eco, true)}</section>`;
    } catch (error) {
      if (token === renderToken) app.innerHTML = errorHtml('無法載入熱門套件', error.message, '#eco=all');
    }
  }
  async function renderSearch(query, eco, scope, token) {
    app.innerHTML = '<div class="loading" role="status">搜尋中…</div>';
    try {
      const data = await api(`/api/search?q=${encodeURIComponent(query)}&eco=${eco}&limit=20${scope === 'all' ? '' : `&in=${scope}`}${eco === 'all' ? `&area=${currentArea}` : ''}${currentArea === 'ai' && currentTask ? `&task=${currentTask}` : ''}${SRC_ECOS.includes(eco) ? `&src=${currentSrc}` : ''}`);
      if (token !== renderToken) return;
      const all = Array.isArray(data.results) ? data.results : [];
      // 全部語言一起搜時，只顯示有結果（或出錯）的語言
      const groups = all.length > 1 ? all.filter((g) => g.error || (g.results || []).length) : all;
      const total = groups.reduce((sum, group) => sum + (Array.isArray(group.results) ? group.results.length : 0), 0);
      const empty = total ? '' : '<div class="empty-state"><h2>找不到符合的套件</h2><p>請試著使用其他關鍵字或切換語言。</p></div>';
      app.innerHTML = `<section class="search-page"><div class="results-heading"><h1>搜尋結果</h1><span>「${esc(query)}」${eco === 'all' ? ` · ${esc(AREA_LABEL[currentArea])}` : ''}${scope === 'all' ? '' : ` · ${esc(SCOPES[scope])}`}${currentArea === 'ai' && currentTask ? ` · ${esc(TASK_LABEL[currentTask])}` : ''}${SRC_ECOS.includes(eco) && currentSrc !== 'all' ? ` · ${esc(SRC_LABEL[currentSrc])}` : ''}</span></div>${groups.map(resultGroup).join('')}${empty}</section>`;
    } catch (error) {
      if (token === renderToken) app.innerHTML = errorHtml('搜尋失敗', error.message, searchHash(query, eco, scope));
    }
  }
  // Cloudflare 應用：README 裡的第一張圖當截圖
  async function renderAppPreview(pkg, token) {
    const box = document.getElementById('app-preview');
    const branch = (pkg.install && pkg.install.branch) || pkg.branch || 'HEAD';
    const dir = pkg.path ? `${pkg.path}/` : '';
    if (!pkg.repo || !box) return;
    const base = `https://raw.githubusercontent.com/${pkg.repo}/${branch}/${dir}`;
    try {
      const res = await fetch(`${base}README.md`);
      if (!res.ok || token !== renderToken) return;
      const md = await res.text();
      const urls = [...md.matchAll(/!\[[^\]]*\]\(\s*<?([^)\s>]+)|<img[^>]+src=["']([^"']+)/gi)].map((x) => x[1] || x[2]);
      const pick = urls.find((u) => !/shields\.io|badge|button|deploy\.workers|logo|icon|avatar|\.svg(\?|$)/i.test(u));
      if (!pick) return;
      const src = new URL(pick.replace(/^\.\//, ''), base).href.replace('https://github.com/', 'https://raw.githubusercontent.com/').replace('/blob/', '/');
      if (!/^https:/.test(src)) return;
      box.insertAdjacentHTML('afterbegin', `<h2>畫面</h2><img class="app-shot" src="${esc(src)}" alt="${esc(pkg.name)} 的畫面" loading="lazy">`);
    } catch { /* 沒有 README 或讀不到：不顯示 */ }
  }
  // Lean 套件各版本用的 toolchain（rupm install 會挑跟專案的 lean-toolchain 相同的版本）
  async function renderLeanVersions(name, token) {
    const box = () => document.getElementById('lean-versions');
    try {
      const v = await api(`/api/lean/versions/${encodeURIComponent(name)}`);
      if (token !== renderToken || !box()) return;
      const rows = (v.versions || []).filter((x) => x.toolchain);
      const short = (t) => String(t || '').split(':').pop();
      const range = rows.length ? `${short(rows[rows.length - 1].toolchain)} ～ ${short(rows[0].toolchain)}` : '';
      box().innerHTML = `<h2>Lean 版本相容</h2>
        <p>${v.head ? `預設分支用 <code>${esc(short(v.head))}</code>。` : ''}${range ? `有 tag 的版本支援 Lean ${esc(range)}。` : '沒有帶版本號的 tag。'}
        rupm install 會依你專案的 <code>lean-toolchain</code> 挑 toolchain 相同的版本。</p>
        ${rows.length ? `<table class="info-table"><thead><tr><th>版本（tag）</th><th>lean-toolchain</th></tr></thead><tbody>${rows.map((x) => `<tr><td><code>${esc(x.tag)}</code></td><td>${esc(short(x.toolchain))}</td></tr>`).join('')}</tbody></table>` : ''}`;
    } catch (error) {
      if (token === renderToken && box()) box().innerHTML = `<h2>Lean 版本相容</h2><p class="muted">讀不到版本資料：${esc(error.message)}</p>`;
    }
  }
  // 徽章與回報
  function trustPanel(eco, pkg) {
    const url = `${location.origin}/badge/${eco}/${encodeURIComponent(pkg.name)}.svg`;
    const md = `[![rupm](${url})](${location.origin}/#pkg=${encodeURIComponent(`${eco}/${pkg.name}`)})`;
    return `<section class="detail-panel trust-panel"><h2>徽章</h2>
      <p><img src="${esc(url)}" alt="rupm 徽章"></p>
      <div class="code-block"><div class="code-heading"><span>貼到 README</span>${copyButton(md)}</div><pre>${esc(md)}</pre></div>
      <p class="muted">這個套件有問題（惡意程式、冒用名稱、無法使用）？<button type="button" class="link-button" data-report="${esc(eco)}/${esc(pkg.name)}">回報</button>
      <span class="report-result" role="status"></span></p></section>`;
  }
  document.addEventListener('click', async (e) => {
    const b = e.target.closest('[data-report]');
    if (!b) return;
    const [eco, ...rest] = b.dataset.report.split('/');
    const reason = window.prompt('回報的原因（例如：惡意程式、冒用其他套件的名稱、無法安裝）');
    if (!reason || !reason.trim()) return;
    const out = b.parentElement.querySelector('.report-result');
    try {
      const res = await fetch('/api/report', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ eco, name: rest.join('/'), reason }) });
      const d = await res.json();
      out.textContent = res.ok ? `已收到，謝謝（目前 ${d.reports} 個人回報${d.hidden ? '，已暫時隱藏' : ''}）` : d.error || '回報失敗';
    } catch (err) {
      out.textContent = `回報失敗：${err.message}`;
    }
  });
  async function renderDetail(eco, name, token) {
    app.innerHTML = '<div class="loading" role="status">搜尋中…</div>';
    try {
      const pkg = await api(`/api/pkg/${encodeURIComponent(eco)}/${encodeURIComponent(name)}`);
      if (token !== renderToken) return;
      const label = ECO[eco].label;
      const topics = Array.isArray(pkg.topics) ? pkg.topics : [];
      const topicHtml = topics.length ? `<span class="topic-list">${topics.map((topic) => `<span class="topic-chip">${esc(topic)}</span>`).join('')}</span>` : '—';
      const github = githubUrl(pkg);
      const manifest = pkg.manifest || ECO[eco].manifest;
      const command = pkg.rupm || `rupm install ${eco}:${pkg.name}`;
      const snippet = pkg.snippet || '（沒有提供手動安裝內容）';
      let notice = '';
      if (eco === 'lean' && pkg.reservoir === false) notice = '<p class="detail-notice">這個套件 Reservoir 沒有收錄，rupm 直接用 GitHub 的 git 位址</p>';
      if (eco === 'app') notice = `<p class="detail-notice">Cloudflare 應用：${pkg.bindings && pkg.bindings.length ? `用到 ${esc(pkg.bindings.join('、'))}；` : ''}${pkg.path ? `在 repo 的 ${esc(pkg.path)} 資料夾；` : ''}rupm install 會下載並用 rucloud deploy 部署（加 --wrangler 改用 wrangler deploy 部署到 Cloudflare）</p>`;
      if (pkg.origin === 'watch') notice += `<p class="detail-notice">rupm 監控 GitHub 時自動發現並加入（${esc((pkg.discovered || '').slice(0, 10))}）；專案維護者可以用 rupm publish 接手（改名稱、改說明），或 rupm unpublish 移除。</p>`;
      if (pkg.origin === 'user') notice += `<p class="detail-notice">由 GitHub 使用者 ${esc(pkg.publisher)} 用 rupm publish 收錄（${esc((pkg.published || '').slice(0, 10))}）；程式碼在 GitHub 上，rupm 只記錄位置。</p>`;
      if (pkg.hidden) notice = `<p class="detail-notice warn">這個套件被 ${esc(pkg.reports)} 個人回報有問題，暫時不出現在搜尋結果，等管理者確認。安裝前請先檢查原始碼。</p>` + notice;
      if (pkg.unpublished) notice += `<p class="detail-notice">還沒發佈到 ${esc(REGISTRY[eco] || '')}，只在 GitHub 上（套件名稱 <code>${esc(pkg.package || '')}</code>）。rupm install 直接從 GitHub 安裝，記下目前的 commit。</p>`;
      if (eco === 'cpp' && pkg.conan === false) notice += '<p class="detail-notice">ConanCenter 沒有這個套件，rupm 用 CMake FetchContent 取得</p>';
      app.innerHTML = `<article class="detail-page">
        <header class="detail-header"><div class="detail-title-row"><h1>${esc(pkg.name)}</h1><span class="tag tag-${eco}">${esc(label)}</span>${userBadge(pkg)}</div><p class="detail-description">${esc(pkg.description || '暫無描述')}</p></header>
        <div class="detail-grid"><section class="detail-panel"><h2>套件資訊</h2><table class="info-table"><tbody>
          <tr><th scope="row">版本</th><td>${esc(pkg.version || '—')}</td></tr>
          ${eco === 'hf' ? `<tr><th scope="row">任務</th><td>${esc(TASK_LABEL[pkg.task] || pkg.task || '—')}${pkg.task ? ` <code>${esc(pkg.task)}</code>` : ''}</td></tr>
          <tr><th scope="row">函式庫</th><td>${esc(pkg.library || '—')}</td></tr>
          <tr><th scope="row">參數量</th><td>${numeric(pkg.params) ? compact(pkg.params) : '—'}</td></tr>
          <tr><th scope="row">大小</th><td>${bytes(pkg.size)}${numeric(pkg.files) ? `（${exact(pkg.files)} 個檔案）` : ''}</td></tr>
          <tr><th scope="row">需要申請</th><td>${pkg.gated ? '<span class="warn">是：先在 Hugging Face 網站申請使用權限，再用 hf auth login 登入</span>' : '不需要'}</td></tr>` : ''}
          ${eco === 'dataset' ? `<tr><th scope="row">任務</th><td>${(pkg.tasks || []).map((t) => `${esc(TASK_LABEL[t] || t)} <code>${esc(t)}</code>`).join('、') || '—'}</td></tr>
          <tr><th scope="row">資料筆數</th><td>${esc(pkg.rows || '—')}</td></tr>
          <tr><th scope="row">格式</th><td>${esc([...(pkg.modalities || []), ...(pkg.formats || [])].join('、') || '—')}</td></tr>
          <tr><th scope="row">大小</th><td>${bytes(pkg.size)}${numeric(pkg.files) ? `（${exact(pkg.files)} 個檔案）` : ''}</td></tr>
          <tr><th scope="row">需要申請</th><td>${pkg.gated ? '<span class="warn">是：先在 Hugging Face 網站申請使用權限，再用 hf auth login 登入</span>' : '不需要'}</td></tr>` : ''}
          <tr><th scope="row">${HFE(eco) ? '按讚' : '星數'}</th><td>${numeric(pkg.stars) ? `${HFE(eco) ? '♥' : '★'} ${exact(pkg.stars)}` : '—'}</td></tr>
          <tr><th scope="row">下載數</th><td>${numeric(pkg.downloads) ? exact(pkg.downloads) : '—'}</td></tr>
          ${pkg.installs ? `<tr><th scope="row">rupm 安裝</th><td>${exact(pkg.installs.total)} 次（近 30 天 ${exact(pkg.installs.last30)} 次）</td></tr>` : ''}
          <tr><th scope="row">授權</th><td>${pkg.license && pkg.license !== 'NOASSERTION' ? esc(pkg.license) : (INDEXED.includes(eco) ? '<span class="warn">沒有標示授權，使用前請確認</span>' : '—')}</td></tr>
          ${pkg.build ? `<tr><th scope="row">建置驗證</th><td>${pkg.build.ok ? '<span class="ok">✓ 建置通過</span>' : '<span class="warn">✗ 建置失敗</span>'}（${esc(pkg.build.rev)}${pkg.build.toolchain ? `、${esc(pkg.build.toolchain.split(':').pop())}` : ''}，${esc((pkg.build.at || '').slice(0, 10))}）<a href="/api/builds?eco=${esc(eco)}&name=${encodeURIComponent(pkg.name)}&limit=5" target="_blank" rel="noopener">紀錄</a></td></tr>` : ''}
          <tr><th scope="row">最後更新</th><td>${esc(pkg.updated || '—')}</td></tr>
          ${HFE(eco) ? '' : `<tr><th scope="row">GitHub</th><td>${github ? externalLink(pkg.source || github, pkg.path ? `${pkg.repo}/${pkg.path}` : (pkg.repo || github)) : '—'}</td></tr>`}
          <tr><th scope="row">首頁</th><td>${externalLink(pkg.homepage, pkg.homepage)}</td></tr>
          <tr><th scope="row">Registry</th><td>${externalLink(pkg.url, pkg.url)}</td></tr>
          ${HFE(eco) ? '' : `<tr><th scope="row">Topics</th><td>${topicHtml}</td></tr>`}
        </tbody></table></section>
        <section class="detail-panel"><h2>安裝</h2>
          <div class="code-block"><div class="code-heading"><span>rupm 安裝指令</span>${copyButton(command)}</div><pre>${esc(command)}</pre></div>
          <div class="code-block manual-code"><div class="code-heading"><span>${eco === 'app' ? '或手動下載部署' : areaOf(eco) === 'app' ? '或手動下載' : HFE(eco) ? '或直接用 hf 下載' : `或手動加到 ${esc(manifest)}`}</span>${copyButton(snippet)}</div><pre>${esc(snippet)}</pre></div>
        </section></div>${eco === 'hf' ? localRun(pkg) : ''}${areaOf(eco) === 'app' ? `<section class="detail-panel app-preview" id="app-preview">${pkg.homepage ? `<p>線上示範：${externalLink(pkg.homepage, pkg.homepage)}</p>` : ''}</section>` : ''}${eco === 'lean' ? '<section class="detail-panel lean-versions" id="lean-versions"><h2>Lean 版本相容</h2><p class="muted">讀取各版本的 lean-toolchain…</p></section>' : ''}${notice}${INDEXED.includes(eco) ? trustPanel(eco, pkg) : ''}<a class="back-link" href="${esc(lastReturnHash)}">← 回到搜尋</a>
      </article>`;
      if (eco === 'lean') renderLeanVersions(pkg.name, token);
      if (areaOf(eco) === 'app') renderAppPreview(pkg, token);
    } catch (error) {
      if (token === renderToken) app.innerHTML = errorHtml('無法載入套件', error.message, lastReturnHash);
    }
  }
  // 模型頁的「本機執行」：GGUF 檔交給 llama.cpp（rupm serve / rupm run）；沒有 GGUF 的文字模型提示去找 GGUF 版本
  function localRun(pkg) {
    const files = Array.isArray(pkg.gguf_files) ? pkg.gguf_files : [];
    if (!files.length) {
      if (!['text-generation', 'image-text-to-text'].includes(pkg.task)) return '';
      const short = String(pkg.name).split('/').pop();
      return `<section class="detail-panel"><h2>本機執行（llama.cpp）</h2><p>這個 repo 沒有 GGUF 檔。<code>rupm serve hf:${esc(pkg.name)}</code> 會自動改用 <code>${esc(pkg.name)}-GGUF</code>（如果有的話），或是<a href="#q=${encodeURIComponent(short)}&eco=hf&area=ai&task=gguf">找它的 GGUF 版本</a>。</p></section>`;
    }
    const code = [`rupm serve hf:${pkg.name}      # OpenAI 相容的 API：http://127.0.0.1:8080/v1`, `rupm run hf:${pkg.name}        # 在終端機直接對話`].join('\n');
    const rows = files.map((f) => `<tr><td><code>${esc(f.quant)}</code>${f.quant === pkg.gguf_default ? ' <span class="ok">預設</span>' : ''}</td><td>${bytes(f.size)}${f.parts > 1 ? `（${f.parts} 個檔案）` : ''}</td><td><code>--quant ${esc(f.quant)}</code></td></tr>`).join('');
    return `<section class="detail-panel"><h2>本機執行（llama.cpp）</h2>
      <p>需要先安裝 llama.cpp（<code>brew install llama.cpp</code>）。rupm 只下載一個量化版本，記在 rupm.lock。</p>
      <div class="code-block"><div class="code-heading"><span>Terminal</span>${copyButton(code)}</div><pre>${esc(code)}</pre></div>
      <table class="info-table"><thead><tr><th>量化版本</th><th>大小</th><th>指定</th></tr></thead><tbody>${rows}</tbody></table></section>`;
  }
  function parseRoute() {
    const raw = location.hash.slice(1);
    if (raw === 'langs') return { type: 'langs', eco: 'all', q: '', area: currentArea };
    if (raw.startsWith('pkg=')) {
      try {
        const value = decodeURIComponent(raw.slice(4));
        const slash = value.indexOf('/');
        if (slash > 0) {
          const eco = value.slice(0, slash);
          const name = value.slice(slash + 1);
          if (isEco(eco) && name) return { type: 'pkg', eco, name, area: areaOf(eco) };
        }
      } catch { /* 無效的 hash */ }
      return { type: 'home', eco: 'all', q: '', area: 'lib' };
    }
    const params = new URLSearchParams(raw);
    const q = (params.get('q') || '').trim();
    const requestedEco = params.get('eco') || 'all';
    const eco = isEco(requestedEco) ? requestedEco : 'all';
    const scope = Object.prototype.hasOwnProperty.call(SCOPES, params.get('in')) ? params.get('in') : 'all';
    const area = eco !== 'all' ? areaOf(eco) : (AREA_LABEL[params.get('area')] ? params.get('area') : 'lib');
    const task = area === 'ai' && TASK_LABEL[params.get('task')] ? params.get('task') : '';
    const src = SRC_ECOS.includes(eco) && SRC_LABEL[params.get('src')] ? params.get('src') : 'all';
    return { type: q ? 'search' : 'list', q, eco, scope, area, task, src };
  }
  function updateTabs() {
    if (areaSelect) areaSelect.value = currentArea;
    for (const button of tabs.querySelectorAll('[data-eco]')) {
      button.setAttribute('aria-pressed', String(button.dataset.eco === currentEco));
    }
    if (moreLangs) {
      const other = currentEco !== 'all' && !primary().includes(currentEco);
      moreLangs.value = other ? currentEco : '';
      moreLangs.classList.toggle('active', other);
    }
  }
  function route() {
    const token = ++renderToken;
    const state = parseRoute();
    if (state.area !== currentArea) {
      currentArea = state.area;
      buildMoreMenu();
    }
    if (state.type === 'search' || state.type === 'list') {
      currentTask = state.task || '';
      currentSrc = state.src || 'all';
    }
    if (srcSelect) {
      srcSelect.hidden = !(state.type === 'search' || state.type === 'list') || !SRC_ECOS.includes(state.eco);
      srcSelect.value = currentSrc;
      srcSelect.classList.toggle('active', currentSrc !== 'all');
    }
    if (taskSelect) {
      taskSelect.hidden = currentArea !== 'ai';
      taskSelect.value = currentTask;
      taskSelect.classList.toggle('active', !!currentTask);
    }
    if (state.type === 'pkg') {
      currentEco = state.eco;
      updateTabs();
      renderDetail(state.eco, state.name, token);
      return;
    }
    if (state.type === 'langs') {
      currentEco = 'all';
      updateTabs();
      renderLangs();
      return;
    }
    currentEco = state.eco;
    lastReturnHash = location.hash || `#eco=${state.eco}`;
    updateTabs();
    if (state.type === 'search') {
      input.value = state.q;
      currentScope = state.scope;
      if (scopeSelect) scopeSelect.value = currentScope;
      renderSearch(state.q, state.eco, state.scope, token);
    } else if (INDEXED.includes(state.eco) || TOP_EXTRA.includes(state.eco)) {
      input.value = '';
      renderHot(state.eco, token);
    } else {
      input.value = '';
      renderHome(token);
    }
  }
  function go(hash) {
    const target = hash.startsWith('#') ? hash : `#${hash}`;
    if (location.hash === target) route();
    else location.hash = target;
  }
  function searchHash(query, eco, scope = 'all') {
    const area = eco === 'all' && currentArea !== 'lib' ? `&area=${currentArea}` : '';
    const task = currentArea === 'ai' && currentTask ? `&task=${currentTask}` : '';
    if (!query) return eco === 'all' && area ? `#${area.slice(1)}${task}` : `#eco=${eco}${task}`;
    const src = SRC_ECOS.includes(eco) && currentSrc !== 'all' ? `&src=${currentSrc}` : '';
    return `#q=${encodeURIComponent(query)}&eco=${eco}${area}${scope === 'all' ? '' : `&in=${scope}`}${task}${src}`;
  }
  async function copyText(text) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      const area = document.createElement('textarea');
      area.value = text;
      area.style.position = 'fixed';
      area.style.opacity = '0';
      document.body.append(area);
      area.select();
      const copied = document.execCommand('copy');
      area.remove();
      return copied;
    }
  }
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    clearTimeout(debounceTimer);
    go(searchHash(input.value.trim(), currentEco, currentScope));
  });
  input.addEventListener('input', () => {
    clearTimeout(debounceTimer);
    debounceTimer = window.setTimeout(() => go(searchHash(input.value.trim(), currentEco, currentScope)), 300);
  });
  tabs.addEventListener('click', (event) => {
    const button = event.target.closest('[data-eco]');
    if (!button) return;
    clearTimeout(debounceTimer);
    currentEco = button.dataset.eco;
    updateTabs();
    go(searchHash(input.value.trim(), currentEco, currentScope));
  });
  if (areaSelect) areaSelect.addEventListener('change', () => {
    clearTimeout(debounceTimer);
    currentArea = areaSelect.value;
    currentEco = 'all';
    buildMoreMenu();
    go(searchHash(input.value.trim(), 'all', currentScope));
  });
  if (taskSelect) taskSelect.addEventListener('change', () => {
    clearTimeout(debounceTimer);
    currentTask = taskSelect.value;
    go(searchHash(input.value.trim(), currentEco, currentScope));
  });
  if (srcSelect) srcSelect.addEventListener('change', () => {
    clearTimeout(debounceTimer);
    currentSrc = srcSelect.value;
    if (input.value.trim()) go(searchHash(input.value.trim(), currentEco, currentScope));
  });
  if (scopeSelect) scopeSelect.addEventListener('change', () => {
    currentScope = scopeSelect.value;
    clearTimeout(debounceTimer);
    if (input.value.trim()) go(searchHash(input.value.trim(), currentEco, currentScope));
  });
  if (moreLangs) moreLangs.addEventListener('change', () => {
    if (!moreLangs.value) return;
    clearTimeout(debounceTimer);
    currentEco = moreLangs.value;
    updateTabs();
    go(searchHash(input.value.trim(), currentEco, currentScope));
  });
  app.addEventListener('click', async (event) => {
    const button = event.target.closest('[data-copy]');
    if (!button) return;
    const copied = await copyText(button.dataset.copy || '');
    button.textContent = copied ? '已複製' : '複製失敗';
    button.classList.toggle('copied', copied);
    clearTimeout(button.copyTimer);
    button.copyTimer = window.setTimeout(() => {
      button.textContent = '複製';
      button.classList.remove('copied');
    }, 1500);
  });
  window.addEventListener('hashchange', route);
  // 先拿到語言清單（描述檔加的語言要先認得）再顯示
  refreshEcosystems().finally(route);
})();
