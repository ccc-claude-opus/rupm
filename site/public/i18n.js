// 網站的英文介面：瀏覽器語言不是中文時（或網址加 ?lang=en），把畫面上的中文換成英文。
// 做法：app.js 不動，翻譯畫面上的文字（字典是 app.js、index.html 裡的中文片段 → 英文，長的先換）；
// 套件的說明（使用者的內容）、使用者輸入不翻譯。?lang=zh 或 ?lang=en 可以切換並記住。
(() => {
  'use strict';
  const params = new URLSearchParams(location.search);
  if (params.get('lang')) localStorage.setItem('rupm-lang', params.get('lang'));
  const pref = (params.get('lang') || localStorage.getItem('rupm-lang') || navigator.language || 'en').toLowerCase();
  const lang = pref.startsWith('zh') ? 'zh' : 'en';
  window.RUPM_LANG = lang;
  document.documentElement.lang = lang === 'zh' ? 'zh-Hant' : 'en';

  // 頁首的語言切換
  const addToggle = () => {
    const header = document.querySelector('.header-main');
    if (!header || document.getElementById('lang-toggle')) return;
    const a = document.createElement('a');
    a.id = 'lang-toggle';
    a.className = 'lang-toggle';
    a.dataset.noi18n = '';
    a.href = `?lang=${lang === 'zh' ? 'en' : 'zh'}${location.hash}`;
    a.textContent = lang === 'zh' ? 'English' : '中文';
    header.appendChild(a);
  };
  if (lang === 'zh') {
    document.addEventListener('DOMContentLoaded', addToggle);
    return;
  }

  const DICT = {
  "或是安裝 ": "Or install ",
  "rupm 的 GitHub App": "the rupm GitHub App",
  "：安裝到 repo 就自動收錄，之後 push、release、tag 時索引即時更新。": ": installing it on a repo adds it to rupm, and pushes, releases and tags update the index right away.",
  "rupm 替 Lean（lake）、C/C++（conan / CMake）與 Cloudflare Workers / rucloud 應用整理 GitHub 上最重要的前 100 個套件（應用可以在 repo 的子資料夾裡）；Rust、npm、pip 直接轉接官方 registry。": "rupm curates the 100 most important packages on GitHub for Lean (lake), C/C++ (conan / CMake), and Cloudflare Workers / rucloud apps (apps can be in repo subdirectories); Rust, npm, and pip link directly to their official registries.",
  "Lean、C/C++ 或 Cloudflare 應用已經放在 GitHub 上？在 repo（或它的子資料夾）裡執行下面的指令就能收錄進 rupm。rupm 用你的 GitHub 身分確認你對那個 repo 有 push 權限；名稱重複時可以換名稱，或用 GitHub 位址當名稱（": "Do you already have a Lean, C/C++, or Cloudflare app on GitHub? Run the command below in the repo (or one of its subdirectories) to add it to rupm. rupm uses your GitHub identity to verify that you have push access to the repo; if the name is already taken, choose another one or use the GitHub URL as the name (",
  "rupm · 跑在 rucloud 上 · 資料來源：Reservoir、GitHub、ConanCenter、crates.io、npm、PyPI、cloudflare/templates": "rupm · Runs on rucloud · Data sources: Reservoir, GitHub, ConanCenter, crates.io, npm, PyPI, cloudflare/templates",
  "rupm install 會下載並用 rucloud deploy 部署（加 --wrangler 改用 wrangler deploy 部署到 Cloudflare）": "rupm install downloads and deploys it with rucloud deploy (add --wrangler to deploy to Cloudflare with wrangler deploy instead)",
  "rupm install app:friendbook      # 部署到 rucloud（--wrangler 改部署到 Cloudflare）": "rupm install app:friendbook      # Deploy to rucloud (use --wrangler to deploy to Cloudflare instead)",
  "）；專案維護者可以用 rupm publish 接手（改名稱、改說明），或 rupm unpublish 移除。": "); project maintainers can take over with rupm publish (rename it or update the description), or remove it with rupm unpublish.",
  "cd my-lean-lib            # 或 repo 裡的子資料夾，例如 apps/blog": "cd my-lean-lib            # Or a subdirectory in the repo, e.g. apps/blog",
  "rupm login                 # 用 gh 的登入，或貼上 GitHub token": "rupm login                 # Log in with gh, or paste a GitHub token",
  "rupm publish --github     # 或用 owner/repo[/子資料夾] 當名稱": "rupm publish --github     # Or use owner/repo[/subdirectory] as the name",
  "rupm publish              # 自動判斷 lean / cpp / app": "rupm publish              # Automatically detect lean / cpp / app",
  "ConanCenter 沒有這個套件，rupm 用 CMake FetchContent 取得": "ConanCenter does not have this package, so rupm fetches it using CMake FetchContent",
  "最近用 rupm publish 收錄、或 rupm 監控 GitHub 時自動發現的套件": "Packages recently added with rupm publish or automatically discovered while rupm monitors GitHub",
  "這個套件 Reservoir 沒有收錄，rupm 直接用 GitHub 的 git 位址": "This package is not listed in Reservoir, so rupm uses the GitHub git URL directly",
  "個人回報有問題，暫時不出現在搜尋結果，等管理者確認。安裝前請先檢查原始碼。": " people and is temporarily hidden from search results until an admin reviews it. Check the source code before installing.",
  "rupm publish --name mylib # 名稱重複時換一個": "rupm publish --name mylib # Use another name if this one is taken",
  "回報的原因（例如：惡意程式、冒用其他套件的名稱、無法安裝）": "Reason for the report (e.g. malicious code, impersonating another package, or unable to install)",
  "）；程式碼在 GitHub 上，rupm 只記錄位置。": "); the code is on GitHub, so rupm only records its location.",
  "此網站需要啟用 JavaScript 才能搜尋套件。": "This site requires JavaScript to search for packages.",
  "搜尋套件，例如 json、mathlib、fmt…": "Search for packages, e.g. json, mathlib, fmt...",
  "這個套件有問題（惡意程式、冒用名稱、無法使用）？": "Does this package have a problem (malicious code, name impersonation, or being unusable)?",
  "rupm 監控 GitHub 時自動發現並加入（": "Automatically discovered and added while rupm monitors GitHub (",
  "rupm 監控 GitHub 時自動發現並加入": "Automatically discovered and added while rupm monitors GitHub",
  "讀取各版本的 lean-toolchain…": "Reading each version's lean-toolchain...",
  "rupm install 會依你專案的": "rupm install uses your project's ",
  "挑 toolchain 相同的版本。": "to select a version with a matching toolchain.",
  "用 rupm publish 收錄（": "Added with rupm publish (",
  "用 rupm publish 收錄": "Added with rupm publish",
  "有 tag 的版本支援 Lean": "Tagged versions support Lean",
  "請試著使用其他關鍵字或切換語言。": "Try another keyword or switch languages.",
  "安裝後即可跨語言搜尋與安裝套件：": "After installation, you can search for and install packages across languages: ",
  "Cloudflare 應用：": "Cloudflare apps: ",
  "rupm — 多語言套件搜尋": "rupm — Multilingual package search",
  "沒有標示授權，使用前請確認": "No license specified; verify before use",
  "Cloudflare 應用": "Cloudflare apps",
  "（沒有提供手動安裝內容）": " (No manual installation instructions provided)",
  "沒有帶版本號的 tag。": "No version-numbered tag.",
  "rupm 多語言套件搜尋": "rupm multilingual package search",
  "由 GitHub 使用者": "by GitHub user ",
  "看全部 100 個 →": "View all 100 →",
  "安裝 rupm CLI": "Install rupm CLI",
  "rupm 安裝指令": "rupm install command",
  "貼到 README": "Paste into README",
  "Lean 版本相容": "Lean version compatibility",
  "已收到，謝謝（目前": "Thanks, received (now ",
  "無法載入熱門套件": "Could not load popular packages",
  "找不到符合的套件": "No matching packages found",
  "次（近 30 天": " times (last 30 days",
  "在 repo 的": "in the repo's ",
  "讀不到版本資料：": "Could not read version data: ",
  "或手動下載部署": " or manually download and deploy",
  "rupm 首頁": "rupm home",
  "版本（tag）": "Version (tag)",
  "多語言套件搜尋": "Multilingual package search",
  "使用者收錄 ·": "User-submitted · ",
  "rupm 安裝": "Install with rupm",
  "rupm 徽章": "rupm badge",
  "✓ 建置通過": "✓ Build passed",
  "✗ 建置失敗": "✗ Build failed",
  "無法載入套件": "Could not load packages",
  "，已暫時隱藏": ", temporarily hidden",
  "← 回到搜尋": "← Back to search",
  "收錄你的專案": "Add your project",
  "或手動加到": " or manually add it to ",
  "這個套件被": "This package was reported by ",
  "預設分支用": "Default branch: ",
  "線上示範：": "Live demo: ",
  "回報失敗：": "Report failed: ",
  "搜尋結果": "Search results",
  "資料夾；": " folder;",
  "自動發現": "Auto-discovered",
  "暫無描述": "No description available",
  "最後更新": "Last updated",
  "套件語言": "Language",
  "複製失敗": "Copy failed",
  "套件資訊": "Package information",
  "個人回報": " people reported it",
  "熱門套件": "Popular packages",
  "暫無套件": "No packages yet",
  "建置驗證": "Build verification",
  "搜尋失敗": "Search failed",
  "搜尋套件": "Search packages",
  "搜尋中…": "Searching...",
  "回報失敗": "Report failed",
  "的畫面": " screenshot",
  "新上架": "New",
  "下載數": "Downloads",
  "已複製": "Copied",
  "畫面": "Screenshot",
  "回報": "Report",
  "紀錄": "History",
  "星數": "Stars",
  "搜尋": "Search",
  "授權": "License",
  "全部": "All",
  "用到": "Uses ",
  "複製": "Copy",
  "徽章": "Badge",
  "首頁": "Home",
  "下載": "Download",
  "安裝": "Install",
  "次）": " times)",
  "版本": "Version",
  "由": "by ",
  "個": " ",
  "共": ""
};
  const KEYS = Object.keys(DICT).sort((a, b) => b.length - a.length);
  const PUNCT = [['（', ' ('], ['）', ')'], ['：', ': '], ['、', ', '], ['，', ', '], ['。', '. '], ['；', '; '], ['？', '? '], ['…', '...']];
  const CJK = /[\u4e00-\u9fff（）：、，。；？]/;
  // 使用者的內容：只翻譯整段剛好是介面文字的（例如「暫無描述」）
  const SKIP = '.detail-description, .hot-description, .result-description, textarea, script, style, [data-noi18n]';
  const tr = (s) => {
    if (!CJK.test(s)) return s;
    for (const k of KEYS) if (s.includes(k)) s = s.split(k).join(DICT[k]);
    for (const [a, b] of PUNCT) s = s.split(a).join(b);
    return s.replace(/\( /g, '(').replace(/ \)/g, ')');
  };
  const ATTRS = ['placeholder', 'title', 'aria-label', 'alt'];
  const skip = (el) => el && el.closest && el.closest(SKIP);
  function walk(node) {
    if (node.nodeType === Node.TEXT_NODE) {
      const v = node.nodeValue.trim();
      if (skip(node.parentElement)) {
        if (DICT[v] !== undefined) node.nodeValue = DICT[v];
      } else {
        const t = tr(node.nodeValue);
        if (t !== node.nodeValue) node.nodeValue = t;
      }
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE || skip(node)) return;
    for (const a of ATTRS) {
      const v = node.getAttribute(a);
      if (v && CJK.test(v)) node.setAttribute(a, tr(v));
    }
    for (const c of node.childNodes) walk(c);
  }
  const start = () => {
    addToggle();
    document.title = tr(document.title);
    walk(document.body);
    new MutationObserver((list) => {
      for (const m of list) {
        if (m.type === 'characterData') walk(m.target);
        else for (const n of m.addedNodes) walk(n);
      }
    }).observe(document.body, { childList: true, subtree: true, characterData: true });
    // prompt() 的提示
    const p = window.prompt.bind(window);
    window.prompt = (msg, def) => p(tr(String(msg ?? '')), def);
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
  else start();
})();
