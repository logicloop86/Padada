#!/usr/bin/env bash
# 在 macOS 上从定稿 PNG 生成 AppIcon.icns（本机 Windows 无法验证）。
# 用法（仓库根目录）：bash tools/gen_app_icns.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$ROOT/assets/brand"
OUT="$ROOT/assets/brand/AppIcon.iconset"
rm -rf "$OUT"; mkdir -p "$OUT"
cp "$SRC/icon-16.png"   "$OUT/icon_16x16.png"
cp "$SRC/icon-32.png"   "$OUT/icon_16x16@2x.png"
cp "$SRC/icon-32.png"   "$OUT/icon_32x32.png"
cp "$SRC/icon-64.png"   "$OUT/icon_32x32@2x.png"
cp "$SRC/icon-128.png"  "$OUT/icon_128x128.png"
cp "$SRC/icon-256.png"  "$OUT/icon_128x128@2x.png"
cp "$SRC/icon-256.png"  "$OUT/icon_256x256.png"
cp "$SRC/icon-512.png"  "$OUT/icon_256x256@2x.png"
cp "$SRC/icon-512.png"  "$OUT/icon_512x512.png"
cp "$SRC/icon-1024.png" "$OUT/icon_512x512@2x.png"
iconutil -c icns "$OUT" -o "$ROOT/assets/brand/AppIcon.icns"
echo "已生成 assets/brand/AppIcon.icns；打包时用 iconutil/sips 的结果替换 app bundle 图标。"
