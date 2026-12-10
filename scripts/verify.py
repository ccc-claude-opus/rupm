#!/usr/bin/env python3
"""建置驗證：實際建置 rupm 索引裡的套件，把結果送回網站（GitHub Actions 每週執行，見 .github/workflows/verify.yml）。

    python3 scripts/verify.py --eco lean --top 15            # 建置 Lean 前 15 名，印出結果
    python3 scripts/verify.py --eco cpp --only fmt,stb       # 只建置指定的套件
    RUPM_VERIFY_TOKEN=... python3 scripts/verify.py --eco app --post   # 結果送到 POST /api/builds

各語言的建置方式（都用套件最新的穩定版 tag，沒有 tag 就用預設分支）：
    lean  git clone → lake build（elan 依套件自己的 lean-toolchain 選 toolchain）
    cpp   git clone → cmake -S . -B build -DBUILD_TESTING=OFF → cmake --build build
    app   git clone（子資料夾）→ npm install → npm run build（有的話）→ npx wrangler deploy --dry-run
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

UA = "rupm-verify (https://rupm.rucloud.cc)"


def get_json(url):
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)


def version_key(tag):
    m = re.match(r"^[A-Za-z_\-./]*?(\d+(?:\.\d+)*)(.*)$", tag)
    if not m:
        return None
    nums = [int(x) for x in m.group(1).split(".")]
    if nums[0] >= 1000:
        return None
    pre = bool(re.search(r"(rc|alpha|beta|pre|nightly|dev|snapshot)", tag, re.I))
    return (not pre, nums)


def latest_ref(git):
    """最新的穩定版 tag；沒有 tag 就回傳 None（用預設分支）"""
    out = subprocess.run(["git", "ls-remote", "--tags", git], capture_output=True, text=True, timeout=120)
    tags = {line.split("refs/tags/")[1].removesuffix("^{}") for line in out.stdout.splitlines() if "refs/tags/" in line}
    keyed = [(version_key(t), t) for t in tags if version_key(t)]
    return max(keyed)[1] if keyed else None


def run(cmd, cwd, timeout, log):
    log.append(f"$ {' '.join(cmd)}")
    try:
        p = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        log.append(f"逾時（{timeout} 秒）")
        return False
    except FileNotFoundError:
        log.append(f"找不到 {cmd[0]}")
        return False
    log.append((p.stdout + p.stderr)[-3000:])
    return p.returncode == 0


def clone(git, ref, dest, subdir, log):
    args = ["git", "clone", "-q", "--depth", "1"] + (["--branch", ref] if ref else [])
    if subdir:
        args += ["--filter=blob:none", "--sparse"]
    if not run(args + [git, dest], None, 600, log):
        return False
    if subdir and not run(["git", "-C", dest, "sparse-checkout", "set", subdir], None, 300, log):
        return False
    return True


def verify(pkg, eco, timeout):
    i = pkg.get("install") or {}
    git = i.get("git") or f"https://github.com/{pkg['repo']}"
    subdir = i.get("subDir") or i.get("subdir") or i.get("path") or pkg.get("path") or ""
    ref = latest_ref(git)
    log = []
    tmp = tempfile.mkdtemp(prefix="rupm-verify-")
    t0 = time.time()
    toolchain = ""
    try:
        src = os.path.join(tmp, "src")
        ok = clone(git, ref, src, subdir, log)
        work = os.path.join(src, subdir) if subdir else src
        if ok and eco == "lean":
            for f in (os.path.join(work, "lean-toolchain"), os.path.join(src, "lean-toolchain")):
                if os.path.exists(f):
                    toolchain = open(f).read().strip()
                    break
            ok = run(["lake", "build"], work, timeout, log)
        elif ok and eco == "cpp":
            ok = run(["cmake", "-S", ".", "-B", "build", "-DCMAKE_BUILD_TYPE=Release", "-DBUILD_TESTING=OFF"], work, timeout, log) and run(
                ["cmake", "--build", "build", "-j", str(os.cpu_count() or 2)], work, timeout, log
            )
        elif ok and eco == "app":
            pj = os.path.join(work, "package.json")
            if os.path.exists(pj):
                ok = run(["npm", "install", "--no-audit", "--no-fund"], work, timeout, log)
                if ok and "build" in (json.load(open(pj)).get("scripts") or {}):
                    ok = run(["npm", "run", "build"], work, timeout, log)
            if ok:
                ok = run(["npx", "--yes", "wrangler", "deploy", "--dry-run", "--outdir", os.path.join(tmp, "out")], work, timeout, log)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    return {
        "eco": eco,
        "name": pkg["name"],
        "rev": ref or "HEAD",
        "ok": bool(ok),
        "toolchain": toolchain,
        "seconds": round(time.time() - t0),
        "log": "\n".join(log)[-4000:],
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--eco", required=True, choices=["lean", "cpp", "app"])
    ap.add_argument("--top", type=int, default=15, help="依星數取前幾名（預設 15）")
    ap.add_argument("--only", default="", help="只建置這些套件（逗號分隔）")
    ap.add_argument("--timeout", type=int, default=1200, help="每個步驟的時限（秒）")
    ap.add_argument("--registry", default=os.environ.get("RUPM_REGISTRY", "https://rupm.rucloud.cc"))
    ap.add_argument("--post", action="store_true", help="把結果送到網站（需要環境變數 RUPM_VERIFY_TOKEN）")
    a = ap.parse_args()
    reg = a.registry.rstrip("/")
    pkgs = get_json(f"{reg}/api/top?eco={a.eco}")["results"]
    if a.only:
        want = {n.strip().lower() for n in a.only.split(",")}
        pkgs = [p for p in pkgs if p["name"].lower() in want]
    else:
        pkgs = pkgs[: a.top]
    results = []
    for p in pkgs:
        r = verify(p, a.eco, a.timeout)
        results.append(r)
        print(f"{'✓' if r['ok'] else '✗'} {a.eco}:{r['name']} @ {r['rev']}  {r['seconds']}s {r['toolchain']}", flush=True)
    if a.post:
        token = os.environ.get("RUPM_VERIFY_TOKEN")
        if not token:
            sys.exit("要送出結果需要 RUPM_VERIFY_TOKEN")
        req = urllib.request.Request(
            f"{reg}/api/builds",
            data=json.dumps({"results": results}).encode(),
            headers={"User-Agent": UA, "Content-Type": "application/json", "Authorization": f"Bearer {token}"},
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=60) as r:
            print(r.read().decode())
    ok = sum(r["ok"] for r in results)
    print(f"{ok}/{len(results)} 建置成功")


if __name__ == "__main__":
    main()
