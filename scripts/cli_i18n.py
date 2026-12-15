#!/usr/bin/env python3
"""CLI 的翻譯字典：i18n/<語言>.json（繁中原文片段 → 譯文），跟網站（scripts/i18n.py）同一套做法。

  python3 scripts/cli_i18n.py               列出每個語言缺幾個、多幾個
  python3 scripts/cli_i18n.py --check       有缺、或 help 檔過期就結束碼 1（CI 用）
  python3 scripts/cli_i18n.py --missing en  印出 en 缺的片段（JSON 陣列），交給翻譯
  python3 scripts/cli_i18n.py --prune       刪掉字典裡原始碼已經沒有的片段
  python3 scripts/cli_i18n.py --zh-cn       用 OpenCC 產生 zh-CN 字典與 i18n/help.zh-CN.txt（要 opencc-python-reimplemented）

樣板的抽法：src/*.rs 裡含中文的整個字串（不含註解、#[cfg(test)] 之後的測試、說明文字 HELP），格式參數 {…} 原樣保留。
src/i18n.rs 執行時拿要印出的訊息比對樣板（格式參數的位置可以是任何文字），比對到就把格式參數的值
也照樣翻譯（訊息常常是一層包一層），再填進譯文的樣板。比對不到的（例如套件說明）原樣印出。
譯文的格式參數要跟原文一樣：有名字的（{eco}）可以換順序，沒名字的照順序。
說明文字 HELP 整段另外翻：i18n/help.en.txt（手動維護）、i18n/help.zh-CN.txt（OpenCC 產生）。
"""
import json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / 'src'
DICTS = ROOT / 'i18n'
LANGS = ['en', 'zh-CN']
CJK = re.compile(r'[一-鿿]')


def literals(text):
    """Rust 原始碼裡的字串字面值（跳過註解與字元字面值），回傳 (開始位置, 內容)"""
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith('//', i):
            i = text.find('\n', i)
            i = n if i < 0 else i
        elif text.startswith('/*', i):
            j = text.find('*/', i + 2)
            i = n if j < 0 else j + 2
        elif c == 'r' and re.match(r'r#*"', text[i:]) and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == '_')):
            m = re.match(r'r(#*)"', text[i:])
            end = '"' + m.group(1)
            j = text.find(end, i + m.end())
            yield i, text[i + m.end():j]
            i = j + len(end)
        elif c == '"':
            j, buf = i + 1, []
            while j < n and text[j] != '"':
                if text[j] == '\\':
                    e = text[j + 1]
                    if e == 'n': buf.append('\n')
                    elif e == 't': buf.append('\t')
                    elif e == 'x': buf.append(chr(int(text[j + 2:j + 4], 16))); j += 2
                    elif e == 'u':
                        k = text.index('}', j); buf.append(chr(int(text[j + 3:k], 16))); j = k - 1
                    elif e == '\n':
                        # 行尾的 \ ：跳過換行和下一行開頭的空白
                        j += 2
                        while j < n and text[j] in ' \t': j += 1
                        continue
                    else: buf.append(e)
                    j += 2
                else:
                    buf.append(text[j]); j += 1
            yield i, ''.join(buf)
            i = j + 1
        elif c == "'" and re.match(r"'(\\.|[^\\'])'", text[i:]):
            i += len(re.match(r"'(\\.|[^\\'])'", text[i:]).group(0))
        else:
            i += 1


def help_text():
    t = (SRC / 'main.rs').read_text(encoding='utf-8')
    i = t.index('const HELP: &str = ')
    for pos, s in literals(t[i:]):
        return s


PH = re.compile(r'\{\{|\}\}|\{[^{}]*\}')


def placeholders(t):
    """格式參數，依出現順序（{{ }} 是字面的括號，不算）"""
    return [m for m in PH.findall(t) if m not in ('{{', '}}')]


def ph_ok(key, val):
    """譯文的格式參數跟原文一樣：有名字的（{eco}）可以換順序，沒名字的（{}、{:<32}）照順序"""
    a, b = placeholders(key), placeholders(val)
    named = lambda xs: sorted(x for x in xs if re.match(r'\{[A-Za-z_]', x))
    anon = lambda xs: [x for x in xs if not re.match(r'\{[A-Za-z_]', x)]
    return named(a) == named(b) and anon(a) == anon(b)


def fragments():
    """樣板：src/*.rs 裡含中文的整個字串（格式參數 {…} 保留）"""
    frags = set()
    for f in sorted(SRC.glob('*.rs')):
        if f.name == 'i18n.rs':
            continue
        text = f.read_text(encoding='utf-8')
        cut = re.search(r'^#\[cfg\(test\)\]', text, re.M)
        if cut:
            text = text[:cut.start()]
        for pos, s in literals(text):
            if not CJK.search(s) or text[max(0, pos - 20):pos].endswith('const HELP: &str = '):
                continue
            frags.add(s)
    return sorted(frags, key=lambda s: (-len(s), s))


def load(lang):
    p = DICTS / f'{lang}.json'
    return json.loads(p.read_text(encoding='utf-8')) if p.exists() else {}


def save(lang, d):
    DICTS.mkdir(exist_ok=True)
    keys = fragments()
    d = {k: d[k] for k in sorted(d, key=lambda s: (-len(s), s))}
    path = DICTS / f'{lang}.json'
    # 沿用檔案原本的縮排（en.json 兩格、zh-CN.json 一格），避免整個檔案都變成 diff
    old = path.read_text(encoding='utf-8').split('\n', 2) if path.exists() else []
    indent = len(old[1]) - len(old[1].lstrip(' ')) if len(old) > 1 and old[1].strip() else 1
    path.write_text(json.dumps(d, ensure_ascii=False, indent=indent) + '\n', encoding='utf-8')


def zh_cn():
    from opencc import OpenCC
    cc = OpenCC('tw2sp')
    # OpenCC 各版本的詞彙表不同：常見的幾個詞固定成大陸慣用的說法
    fix = {'缺省': '默认', '运行档': '可执行文件', '原代码': '源代码'}

    def conv(s):
        s = cc.convert(s.replace('軟體套件', '軟體包')).replace('套件', '软件包')
        for a, b in fix.items():
            s = s.replace(a, b)
        return s
    save('zh-CN', {k: conv(k) for k in fragments()})
    (DICTS / 'help.zh-CN.txt').write_text(conv(help_text()), encoding='utf-8')


def main():
    args = sys.argv[1:]
    keys = fragments()
    if args[:1] == ['--missing']:
        d = load(args[1])
        print(json.dumps([k for k in keys if k not in d], ensure_ascii=False, indent=1))
        return 0
    if args[:1] == ['--prune']:
        for lang in LANGS:
            d = load(lang)
            save(lang, {k: v for k, v in d.items() if k in set(keys)})
        return 0
    if args[:1] == ['--zh-cn']:
        zh_cn()
        return 0
    bad = False
    for lang in LANGS:
        d = load(lang)
        miss = [k for k in keys if k not in d]
        extra = [k for k in d if k not in set(keys)]
        wrong = [k for k in keys if k in d and not ph_ok(k, d[k])]
        print(f'{lang}: {len(keys) - len(miss)}/{len(keys)}' + (f'，多 {len(extra)} 個' if extra else '') + (f'，格式參數不對 {len(wrong)} 個' if wrong else ''))
        for k in wrong[:5]:
            print('  ', json.dumps(k, ensure_ascii=False), '→', json.dumps(d[k], ensure_ascii=False))
        bad |= bool(miss) or bool(wrong)
    if not (DICTS / 'help.en.txt').exists():
        print('缺 i18n/help.en.txt'); bad = True
    zh = DICTS / 'help.zh-CN.txt'
    if not zh.exists() or zh.read_text(encoding='utf-8').count('\n') != help_text().count('\n'):
        print('i18n/help.zh-CN.txt 過期：python3 scripts/cli_i18n.py --zh-cn'); bad = True
    return 1 if bad and '--check' in args else 0


if __name__ == '__main__':
    sys.exit(main())
