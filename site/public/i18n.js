// 網站的多國語言介面。原文是繁體中文（app.js、index.html），其他語言用字典把畫面上的文字換掉：
//   字典：/i18n/<語言>.json（繁中片段 → 譯文，長的先換），scripts/i18n.py 抽片段、檢查缺漏。
//   語言：網址 ?lang= > 選單選過的（localStorage）> 瀏覽器語言 > English。
//   套件的說明（使用者的內容）、使用者輸入不翻譯。
// 這個檔案在 <head> 同步執行：先把頁面藏起來，字典載入、翻完再顯示，避免先閃一下中文。
(() => {
  'use strict';
  const LANGS = [
    ['zh-TW', '繁體中文', 'zh-Hant'], ['zh-CN', '简体中文', 'zh-Hans'], ['en', 'English', 'en'],
    ['fr', 'Français', 'fr'], ['de', 'Deutsch', 'de'], ['es', 'Español', 'es'],
    ['ja', '日本語', 'ja'], ['ko', '한국어', 'ko'],
  ];
  const CODES = LANGS.map((l) => l[0]);
  // 瀏覽器或網址的語言代碼 → 支援的語言（zh、zh-Hant、zh-HK → 繁中；zh-Hans、zh-SG → 簡中）
  const pick = (code) => {
    if (!code) return null;
    const c = String(code).toLowerCase();
    if (c === 'zh' || c.startsWith('zh-tw') || c.startsWith('zh-hk') || c.startsWith('zh-mo') || c.startsWith('zh-hant')) return 'zh-TW';
    if (c.startsWith('zh')) return 'zh-CN';
    return CODES.find((x) => x.toLowerCase() === c || x.toLowerCase() === c.split('-')[0]) || null;
  };
  const params = new URLSearchParams(location.search);
  const fromUrl = pick(params.get('lang'));
  if (fromUrl) localStorage.setItem('rupm-lang', fromUrl);
  const lang = fromUrl || pick(localStorage.getItem('rupm-lang'))
    || (navigator.languages || [navigator.language]).map(pick).find(Boolean) || 'en';
  window.RUPM_LANG = lang;
  document.documentElement.lang = LANGS.find((l) => l[0] === lang)[2];

  // 頁首的語言選單
  const addMenu = () => {
    const header = document.querySelector('.header-main');
    if (!header || document.getElementById('lang-select')) return;
    const select = document.createElement('select');
    select.id = 'lang-select';
    select.className = 'lang-select';
    select.dataset.noi18n = '';
    select.setAttribute('aria-label', 'Language / 語言');
    for (const [code, label] of LANGS) select.add(new Option(label, code, false, code === lang));
    select.addEventListener('change', () => {
      localStorage.setItem('rupm-lang', select.value);
      const u = new URL(location.href);
      u.searchParams.set('lang', select.value);
      location.href = u.href; // 重新載入：翻譯是單向的（中文 → 譯文），換語言從原文重來
    });
    header.appendChild(select);
  };
  const ready = (f) => (document.readyState === 'loading' ? document.addEventListener('DOMContentLoaded', f) : f());
  if (lang === 'zh-TW') {
    ready(addMenu);
    return;
  }

  const root = document.documentElement;
  root.classList.add('i18n-pending');
  const reveal = () => root.classList.remove('i18n-pending');
  setTimeout(reveal, 2500); // 字典載不到也不要讓頁面一直空白

  // 中日文的譯文保留全形標點；其他語言把剩下的全形標點換成半形
  const KEEP_FULLWIDTH = lang === 'zh-CN' || lang === 'ja';
  const PUNCT = [['（', ' ('], ['）', ')'], ['：', ': '], ['、', ', '], ['，', ', '], ['。', '. '], ['；', '; '], ['？', '? '], ['…', '...']];
  const CJK = /[一-鿿（）：、，。；？]/;
  const SKIP = '.detail-description, .hot-description, .result-description, textarea, script, style, [data-noi18n]';
  const ATTRS = ['placeholder', 'title', 'aria-label', 'alt', 'label', 'data-label'];
  let DICT = {}, KEYS = [];
  const tr = (s) => {
    if (!CJK.test(s)) return s;
    for (const k of KEYS) if (s.includes(k)) s = s.split(k).join(DICT[k]);
    if (KEEP_FULLWIDTH) return s;
    for (const [a, b] of PUNCT) s = s.split(a).join(b);
    return s.replace(/\( /g, '(').replace(/ \)/g, ')');
  };
  const skip = (el) => el && el.closest && el.closest(SKIP);
  function walk(node) {
    if (node.nodeType === Node.TEXT_NODE) {
      const v = node.nodeValue.trim();
      if (skip(node.parentElement)) {
        // 使用者的內容：只翻譯整段剛好是介面文字的（例如「暫無描述」）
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
  const dict = fetch(`/i18n/${lang}.json`).then((r) => (r.ok ? r.json() : {})).catch(() => ({}));
  ready(async () => {
    addMenu();
    DICT = await dict;
    KEYS = Object.keys(DICT).sort((a, b) => b.length - a.length);
    document.title = tr(document.title);
    // app.js 換頁時會改 document.title
    const title = document.querySelector('title');
    if (title) new MutationObserver(() => { const t = tr(document.title); if (t !== document.title) document.title = t; })
      .observe(title, { childList: true, characterData: true, subtree: true });
    const meta = document.querySelector('meta[name="description"]');
    if (meta) meta.content = tr(meta.content);
    walk(document.body);
    new MutationObserver((list) => {
      for (const m of list) {
        if (m.type === 'characterData') walk(m.target);
        else for (const n of m.addedNodes) walk(n);
      }
    }).observe(document.body, { childList: true, subtree: true, characterData: true });
    const p = window.prompt.bind(window);
    window.prompt = (msg, def) => p(tr(String(msg ?? '')), def);
    reveal();
  });
})();
