#!/bin/sh
# rupm 安裝腳本：curl -fsSL https://rupm.rucloud.cc/install.sh | sh
# 從 GitHub Releases 下載對應平台的執行檔，裝到 $RUPM_INSTALL（預設 ~/.local/bin）。
# 指定版本：curl -fsSL https://rupm.rucloud.cc/install.sh | RUPM_VERSION=v0.3.0 sh
set -eu
repo=ccc-claude-opus/rupm
dir=${RUPM_INSTALL:-$HOME/.local/bin}
version=${RUPM_VERSION:-latest}

case "$(uname -s)" in
  Linux) os=unknown-linux-musl ;;
  Darwin) os=apple-darwin ;;
  *) echo "rupm：不支援的作業系統 $(uname -s)；Windows 請到 https://github.com/$repo/releases 下載，或 cargo install rupm" >&2; exit 1 ;;
esac
case "$(uname -m)" in
  x86_64 | amd64) arch=x86_64 ;;
  arm64 | aarch64) arch=aarch64 ;;
  *) echo "rupm：不支援的 CPU $(uname -m)；請用 cargo install rupm" >&2; exit 1 ;;
esac
target=$arch-$os
if [ "$version" = latest ]; then
  url=https://github.com/$repo/releases/latest/download/rupm-$target.tar.gz
else
  url=https://github.com/$repo/releases/download/$version/rupm-$target.tar.gz
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
echo "下載 $url"
curl -fsSL "$url" -o "$tmp/rupm.tar.gz"
tar xzf "$tmp/rupm.tar.gz" -C "$tmp"
mkdir -p "$dir"
mv "$tmp/rupm-$target/rupm" "$dir/rupm"
chmod +x "$dir/rupm"
echo "已安裝 $("$dir/rupm" --version) → $dir/rupm"
case ":$PATH:" in
  *":$dir:"*) ;;
  *) echo "把 $dir 加到 PATH，例如：echo 'export PATH=\"$dir:\$PATH\"' >> ~/.profile" ;;
esac
