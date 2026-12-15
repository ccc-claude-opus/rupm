#!/usr/bin/env bash
# 把 rupm 網站（site/）部署到 https://rupm.rucloud.cc/ 。在哪個資料夾執行都可以：
#
#   ./deploy.sh            檢查後部署
#   ./deploy.sh --index    先重新產生索引（Lean、C/C++、應用；清掉 .cache 抓最新資料，要 gh 已登入），再部署
#
# 實際上傳用 rucloud repo 的 deploy/upload-site.sh（預設在 ../rucloud；用 RUCLOUD_DIR 指定）。
# 部署前會：
#   - 語言描述檔改過就重新產生 site/src/langs.js
#   - 檢查網站的翻譯字典（有缺只提醒，不擋部署）
set -euo pipefail

die() { printf '錯誤：%s\n' "$*" >&2; exit 1; }
say() { printf '\033[1m==> %s\033[0m\n' "$*"; }

cd "$(dirname "$0")"
RUCLOUD_DIR="${RUCLOUD_DIR:-../rucloud}"
UPLOAD="$RUCLOUD_DIR/deploy/upload-site.sh"
[ -x "$UPLOAD" ] || die "找不到 ${UPLOAD}（rucloud repo 不在 ../rucloud 時，用 RUCLOUD_DIR 指定）"

case "${1:-}" in
  "") ;;
  --index)
    command -v gh >/dev/null || die "--index 需要 gh（GitHub CLI）並已登入"
    say "重新產生索引（清掉 .cache）"
    rm -rf .cache
    python3 scripts/build_index.py
    ;;
  -h|--help) sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
  *) die "不認得的參數 $1（./deploy.sh --help）" ;;
esac

if ! python3 scripts/langs.py --check >/dev/null 2>&1; then
  say "語言描述檔改過：重新產生 site/src/langs.js"
  python3 scripts/langs.py
fi
if ! python3 scripts/i18n.py --check >/dev/null; then
  # 缺翻譯不擋部署：那些字在其他語言的介面會顯示中文
  printf '提醒：網站的翻譯字典有缺（%s），缺的字會顯示中文；用 python3 scripts/i18n.py --missing <語言> 補上\n' "$(python3 scripts/i18n.py | tr '\n' ' ')"
fi

say "部署 site/ → https://rupm.rucloud.cc/"
"$UPLOAD" site rupm

if [ -n "$(git status --porcelain -- site 2>/dev/null)" ]; then
  printf '\n提醒：site/ 有還沒 commit 的修改（例如重新產生的索引），記得 commit。\n'
fi
