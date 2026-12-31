#!/usr/bin/env bash
# 拉取 MosDNS sidecar 二进制到 src-tauri/binaries/（macOS arm64 / amd64）
#
# 用法：
#   bash scripts/fetch_mosdns.sh                 # 自动识别当前架构
#   MOSDNS_VERSION=v5.3.4 bash scripts/fetch_mosdns.sh
#   ARCH=arm64 bash scripts/fetch_mosdns.sh      # 强制指定架构（arm64 | amd64）
set -euo pipefail

VERSION="${MOSDNS_VERSION:-v5.3.4}"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="$REPO_ROOT/src-tauri/binaries"
mkdir -p "$OUT_DIR"

# 目标三元组映射（Tauri v2 externalBin 约定）
host_os="$(uname -s)"
if [[ "$host_os" != "Darwin" ]]; then
  echo "此脚本用于 macOS；Linux 请手动下载 mosdns-linux-amd64.zip。" >&2
  exit 1
fi

arch="${ARCH:-$(uname -m)}"
case "$arch" in
  arm64) asset="mosdns-darwin-arm64.zip"; triple="aarch64-apple-darwin" ;;
  x86_64|amd64) asset="mosdns-darwin-amd64.zip"; triple="x86_64-apple-darwin" ;;
  *) echo "不支持的架构: $arch" >&2; exit 1 ;;
esac

url="https://github.com/IrineSistiana/mosdns/releases/download/${VERSION}/${asset}"
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

echo "下载 $url"
curl -fL --retry 3 --retry-delay 2 -o "$tmp_dir/$asset" "$url"
unzip -q -o "$tmp_dir/$asset" -d "$tmp_dir"

bin_path="$(find "$tmp_dir" -type f -name mosdns | head -n 1)"
if [[ -z "$bin_path" ]]; then
  echo "解压后未找到 mosdns 可执行文件（$asset）" >&2
  exit 1
fi

target="$OUT_DIR/mosdns-${triple}"
cp "$bin_path" "$target"
chmod +x "$target"

echo "已就位: $target"
"$target" version 2>&1 | head -n 1 || true
