#!/usr/bin/env bash
# 在 macOS 上构建 Padada.app、dmg、zip（支持 Intel / Apple Silicon / Universal）。
#
# 架构选择（优先级：位置参数 > --arch > 环境变量 PADADA_ARCH > native）：
#   native     本机架构（默认）；产物名 macos-<uname -m>
#   x86_64     Intel；产物名 macos-x86_64
#   arm64      或 aarch64；产物名 macos-arm64
#   universal  同时构建 x86_64 + arm64，用 lipo 合并；产物名 macos-universal
#
# 用法：
#   bash tools/package-macos.sh                      # 本机架构
#   bash tools/package-macos.sh universal            # 通用包
#   PADADA_ARCH=universal bash tools/package-macos.sh
#   bash tools/package-macos.sh --arch universal
#   bash tools/package-macos.sh --arch universal --dry-run   # 只打印计划，不构建
#
# Windows/Linux 上无法真正打包；--dry-run 仅用于校验命令与产物命名。
# 版本号可用 PADADA_VERSION 覆盖；默认取根 Cargo.toml 的 [workspace.package] version。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

die() { echo "package-macos: $*" >&2; exit 1; }

DRY_RUN=0
ARCH_REQUEST="${PADADA_ARCH:-}"
POSITIONAL=()
while [ $# -gt 0 ]; do
  case "$1" in
    --arch)
      [ $# -ge 2 ] || die "--arch 需要参数（native|x86_64|arm64|universal）"
      ARCH_REQUEST="$2"; shift 2 ;;
    --arch=*) ARCH_REQUEST="${1#*=}"; shift ;;
    --dry-run|--print-plan) DRY_RUN=1; shift ;;
    -h|--help) sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) die "未知参数：$1（--help 查看用法）" ;;
    *) POSITIONAL+=("$1"); shift ;;
  esac
done
if [ ${#POSITIONAL[@]} -gt 0 ]; then
  [ ${#POSITIONAL[@]} -eq 1 ] || die "最多只能有一个位置参数（架构）"
  ARCH_REQUEST="${POSITIONAL[0]}"
fi
[ -n "$ARCH_REQUEST" ] || ARCH_REQUEST=native

# 宿主架构可显式覆盖，便于在非 macOS 上校验 native 的解析结果。
HOST_ARCH="${PADADA_HOST_ARCH:-$(uname -m)}"

# 归一化架构 → 产物标签与 cargo target。标签与更新清单键一致：
# x86_64 / arm64 / universal（arm64 对应 aarch64-apple-darwin）。
case "$ARCH_REQUEST" in
  native)
    case "$HOST_ARCH" in
      x86_64|amd64) LABEL=x86_64; TARGETS=(x86_64-apple-darwin) ;;
      arm64|aarch64) LABEL=arm64; TARGETS=(aarch64-apple-darwin) ;;
      *) die "不支持的宿主架构：$HOST_ARCH" ;;
    esac ;;
  x86_64|amd64|x64) LABEL=x86_64; TARGETS=(x86_64-apple-darwin) ;;
  arm64|aarch64) LABEL=arm64; TARGETS=(aarch64-apple-darwin) ;;
  universal) LABEL=universal; TARGETS=(x86_64-apple-darwin aarch64-apple-darwin) ;;
  *) die "未知架构：$ARCH_REQUEST（native|x86_64|arm64|universal）" ;;
esac

VERSION="${PADADA_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)}"
[ -n "$VERSION" ] || die "无法从 Cargo.toml 读取版本号"

DIST="$ROOT/dist"
APP="$DIST/Padada.app"
BIN="$APP/Contents/MacOS/padada"
ZIP="$DIST/padada-$VERSION-macos-$LABEL.zip"
DMG="$DIST/padada-$VERSION-macos-$LABEL.dmg"

if [ "$DRY_RUN" -eq 1 ]; then
  echo "arch:        $LABEL"
  echo "version:     $VERSION"
  for triple in "${TARGETS[@]}"; do
    echo "build:       cargo build --release -p padada-app --locked --target $triple"
  done
  if [ "$LABEL" = universal ]; then
    echo "lipo:        lipo -create -output $BIN $(for t in "${TARGETS[@]}"; do printf 'target/%s/release/padada ' "$t"; done)"
    echo "verify:      lipo -info $BIN"
  else
    echo "copy:        cp target/${TARGETS[0]}/release/padada $BIN"
  fi
  echo "zip:         $ZIP"
  echo "dmg:         $DMG"
  echo "sha256:      $DIST/SHA256.txt"
  exit 0
fi

[ "$(uname -s)" = Darwin ] || die "只能在 macOS 上真正打包（--dry-run 可在其它平台查看计划）"

# 每个 target 单独构建；rustup 存在时确保 std 已安装（CI 也会显式 add）。
for triple in "${TARGETS[@]}"; do
  if command -v rustup >/dev/null 2>&1; then
    rustup target add "$triple" >/dev/null 2>&1 || true
  fi
  cargo build --release -p padada-app --locked --target "$triple"
done

# 只清掉本次架构的产物，保留同目录下其它架构（CI 先 x86_64 再 universal）。
rm -rf "$APP"
rm -f "$ZIP" "$DMG"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

if [ "$LABEL" = universal ]; then
  lipo -create -output "$BIN" \
    "target/x86_64-apple-darwin/release/padada" \
    "target/aarch64-apple-darwin/release/padada"
  # lipo -info 是架构闸门：缺任一架构立即失败，不产出半成品。
  LIPO_INFO="$(lipo -info "$BIN")"
  echo "$LIPO_INFO"
  case "$LIPO_INFO" in *x86_64*) ;; *) die "universal 二进制缺少 x86_64 架构" ;; esac
  case "$LIPO_INFO" in *arm64*) ;; *) die "universal 二进制缺少 arm64 架构" ;; esac
else
  cp "target/${TARGETS[0]}/release/padada" "$BIN"
  file "$BIN" || true
fi

# Info.plist 不随架构变化，只替换版本号。
sed "s/__VERSION__/$VERSION/g" tools/packaging/Info.plist > "$APP/Contents/Info.plist"
if [ -f assets/brand/icon-16.png ]; then
  bash tools/gen_app_icns.sh
  cp assets/brand/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
fi
# Ad-hoc 签名让本地/下载包能启动；正式发布仍需 Developer ID + notarize
# （见 docs/MACOS-SIGNING.md）。必须先 lipo 再签名，否则签名会失效。
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

ditto -c -k --keepParent "$APP" "$ZIP"
hdiutil create -volname "Padada $VERSION" -srcfolder "$APP" -ov -format UDZO "$DMG" >/dev/null

# 重新汇总 dist 下全部 zip/dmg，方便 CI 同时产出 x86_64 与 universal。
shasum -a 256 "$DIST"/*.zip "$DIST"/*.dmg > "$DIST/SHA256.txt"
cat "$DIST/SHA256.txt"
ls -lh "$ZIP" "$DMG"
