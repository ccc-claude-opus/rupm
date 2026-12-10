#!/usr/bin/env python3
"""把 langs/*.toml（語言描述檔）轉成網站用的 site/src/langs.js。改了描述檔就執行一次：

    python3 scripts/langs.py          # 產生 site/src/langs.js
    python3 scripts/langs.py --check  # 檢查 site/src/langs.js 是不是最新的（CI 用）
"""
import json
import pathlib
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "site" / "src" / "langs.js"


def load():
    langs = []
    for f in sorted((ROOT / "langs").glob("*.toml")):
        d = tomllib.loads(f.read_text())
        i = d.get("install", {})
        manifest = d.get("manifest", "")
        langs.append({
            "id": d["id"],
            "label": d["label"],
            "kind": d["kind"],
            "aliases": d.get("aliases", []),
            "manifest": manifest,
            "tool": d.get("tool", ""),
            "category": d.get("category", ""),
            # 領域：lib 軟體套件、app 應用、hw 硬體專案、ai AI 模型（沒寫等於 lib）
            "area": d.get("area", "lib"),
            "source": d.get("source", "rupm 索引（GitHub）" if d["kind"] == "indexed" else ""),
            "languages": d.get("languages", []),
            # 收錄時用來確認語言的檔案（預設是 manifest）
            "markers": d.get("markers", [manifest] if manifest and "/" not in manifest else []),
            "exclude_markers": d.get("exclude_markers", []),
            # 收錄時 marker 檔案的內容：marker_match 都要符合、marker_reject 都不能符合（正規表示式）
            "marker_match": d.get("marker_match", []),
            "marker_reject": d.get("marker_reject", []),
            "name": (d.get("name") or {}).get("pattern", ""),
            "install": {k: i[k] for k in ("style", "table", "entry", "entry_git", "command", "command_latest", "latest", "dir", "filelist", "setup", "hints", "hints_if", "open") if k in i},
            "search": d.get("search"),
            "watch": d.get("watch"),
        })
    return langs


def render(langs):
    return (
        "// 由 scripts/langs.py 從 langs/*.toml 產生，請不要手動修改\n"
        f"export const LANGS = {json.dumps(langs, ensure_ascii=False, indent=2)};\n"
        "export const LANG = Object.fromEntries(LANGS.map((l) => [l.id, l]));\n"
    )


if __name__ == "__main__":
    text = render(load())
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text() != text:
            sys.exit("site/src/langs.js 不是最新的：python3 scripts/langs.py")
        print("site/src/langs.js 是最新的")
    else:
        OUT.write_text(text)
        print(f"已產生 {OUT.relative_to(ROOT)}（{len(load())} 種語言）")
