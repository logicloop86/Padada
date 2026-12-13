#!/usr/bin/env bash
# 在 macOS 上构建 Padada.app、dmg、zip；Windows/Linux 不执行。
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
# 发布脚本可用 PADADA_VERSION 覆盖；默认仍取 Cargo.toml，行为与原来一致。
VERSION="${PADADA_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)}"
ARCH=$(uname -m)
DIST="$ROOT/dist"
APP="$DIST/Padada.app"
cargo build --release -p padada-app --locked
rm -rf "$APP" "$DIST"/*.dmg "$DIST"/*.zip
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/padada "$APP/Contents/MacOS/padada"
sed "s/__VERSION__/$VERSION/g" tools/packaging/Info.plist > "$APP/Contents/Info.plist"
if [ -f assets/brand/icon-16.png ]; then
  bash tools/gen_app_icns.sh
  cp assets/brand/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
fi
# Ad-hoc 签名让本地/下载包能启动；正式发布仍需 Developer ID + notarize。
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
ZIP="$DIST/padada-$VERSION-macos-$ARCH.zip"
ditto -c -k --keepParent "$APP" "$ZIP"
DMG="$DIST/padada-$VERSION-macos-$ARCH.dmg"
hdiutil create -volname "Padada $VERSION" -srcfolder "$APP" -ov -format UDZO "$DMG" >/dev/null
shasum -a 256 "$ZIP" "$DMG" > "$DIST/SHA256.txt"
cat "$DIST/SHA256.txt"
ls -lh "$ZIP" "$DMG"
