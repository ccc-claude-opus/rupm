#!/usr/bin/env python3
"""網站介面的翻譯字典：site/public/i18n/<語言>.json（繁中原文片段 → 譯文）。

  python3 scripts/i18n.py               列出每個語言缺幾個、多幾個
  python3 scripts/i18n.py --check       有缺就結束碼 1（CI 用）
  python3 scripts/i18n.py --missing fr  印出 fr 缺的片段（JSON 陣列），交給翻譯
  python3 scripts/i18n.py --prune       刪掉字典裡原始碼已經沒有的片段

片段的抽法：app.js、index.html 裡含中文的字串（不含註解），以 '"`<>{}$ 與換行切開。
i18n.js 執行時把畫面上的文字按片段（長的先換）換成譯文。
"""
import json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / 'site' / 'public'
SOURCES = [ROOT / 'app.js', ROOT / 'index.html']
DICTS = ROOT / 'i18n'
CJK = re.compile(r'[一-鿿]')


def strip_comments(text, js):
    if not js:
        return re.sub(r'<!--.*?-->', '', text, flags=re.S)
    text = re.sub(r'/\*.*?\*/', '', text, flags=re.S)
    out = []
    for line in text.split('\n'):
        if line.lstrip().startswith('//'):
            continue
        # 行尾註解：// 前面是程式（; , { ( ) 結尾），不是字串裡的 //
        m = re.match(r'^(.*?[;,{()\]])\s+//.*$', line)
        out.append(m.group(1) if m and line.count('`') % 2 == 0 else line)
    return '\n'.join(out)


# 網站 API 回給畫面的文字：錯誤訊息 HttpError(…, '…')、new Error('…')、{ error: '…' }，語言清單的 label、source
API = sorted((ROOT.parent / 'src').glob('*.js'))
API_MSG = re.compile(r"""(?:HttpError\(\s*\d+\s*,\s*|new Error\(\s*|error:\s*|"?source"?:\s*|label:\s*)(['"`])((?:(?!\1).)*[\u4e00-\u9fff](?:(?!\1).)*)\1""")


def fragments():
    frags = set()
    for f in API:
        for m in API_MSG.finditer(f.read_text(encoding='utf-8')):
            for t in re.split(r"\$\{[^}]*\}", m.group(2)):
                t = t.split('${')[0].strip().strip('=,;:+?() ')
                # 太短的片段（「是」「的」）會把畫面上別的字也換掉，只收 4 個字以上的
                if CJK.search(t) and len(t) >= 4:
                    frags.add(t)
    for f in SOURCES:
        text = strip_comments(f.read_text(encoding='utf-8'), f.suffix == '.js')
        for m in re.finditer(r"[^'\"`<>{}$\n]*[一-鿿][^'\"`<>{}$\n]*", text):
            t = m.group(0).strip().strip('=,;:+?() ')
            if CJK.search(t):
                frags.add(t)
    return sorted(frags, key=lambda s: (-len(s), s))


def load(lang):
    p = DICTS / f'{lang}.json'
    return json.loads(p.read_text(encoding='utf-8')) if p.exists() else {}


def save(lang, d):
    (DICTS / f'{lang}.json').write_text(json.dumps(dict(sorted(d.items(), key=lambda kv: (-len(kv[0]), kv[0]))), ensure_ascii=False, indent=1) + '\n', encoding='utf-8')


def main(argv):
    src = fragments()
    langs = sorted(p.stem for p in DICTS.glob('*.json'))
    if '--missing' in argv:
        lang = argv[argv.index('--missing') + 1]
        d = load(lang)
        print(json.dumps([k for k in src if k not in d], ensure_ascii=False, indent=0))
        return 0
    if '--prune' in argv:
        for lang in langs:
            d = load(lang)
            save(lang, {k: v for k, v in d.items() if k in src})
    bad = 0
    for lang in langs:
        d = load(lang)
        missing = [k for k in src if k not in d]
        extra = [k for k in d if k not in src]
        print(f'{lang}: {len(src) - len(missing)}/{len(src)}' + (f'，缺 {len(missing)}：{missing[:5]}' if missing else '') + (f'，多 {len(extra)}' if extra else ''))
        bad += len(missing)
    return 1 if bad and '--check' in argv else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
