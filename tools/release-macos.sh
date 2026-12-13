#!/usr/bin/env bash
# 生成/追加 macOS 更新资产并重新签名 updates/latest.json。
#
# 与 Windows 的 tools/release.ps1 字段完全一致：
#   assets.<key> = { urls: [gitee, github], sha256, size }
# 区别：本脚本会**保留已有 assets**（例如 windows-x64），只新增/替换当前架构项，
# 这样同一份 latest.json 可以同时服务两个平台。
#
# 用法：
#   tools/release-macos.sh \
#     --version 0.2.0 \
#     --gitee-url  https://gitee.com/<owner>/<repo>/releases/download/v0.2.0/padada-0.2.0-macos-x86_64.zip \
#     --github-url https://github.com/<owner>/<repo>/releases/download/v0.2.0/padada-0.2.0-macos-x86_64.zip \
#     --signing-key /path/to/padada-update-ed25519.pem \
#     [--notes "..."] [--arch x86_64|arm64|universal] [--format zip|dmg] \
#     [--feed updates/latest.json] [--no-build]
#
# 产物默认由 tools/package-macos.sh 构建（文件名带架构标签）。
# universal 由 `.github/workflows/macos-build.yml` 在同一 macos-15-intel job 产出
# （x86_64 + arm64 交叉编译后 lipo 合并），可直接用 --arch universal 生成清单条目；
# 手工构建 arm64/universal 时同样先跑 `bash tools/package-macos.sh universal`。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VERSION=""
GITEE_URL=""
GITHUB_URL=""
NOTES=""
SIGNING_KEY=""
ARCH=""
FORMAT="zip"
FEED="$ROOT/updates/latest.json"
DO_BUILD=1

usage() {
  sed -n '2,21p' "$0" | sed 's/^# \{0,1\}//'
  exit "${1:-0}"
}

die() { echo "release-macos: $*" >&2; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="$2"; shift 2 ;;
    --gitee-url) GITEE_URL="$2"; shift 2 ;;
    --github-url) GITHUB_URL="$2"; shift 2 ;;
    --notes) NOTES="$2"; shift 2 ;;
    --signing-key) SIGNING_KEY="$2"; shift 2 ;;
    --arch) ARCH="$2"; shift 2 ;;
    --format) FORMAT="$2"; shift 2 ;;
    --feed) FEED="$2"; shift 2 ;;
    --no-build) DO_BUILD=0; shift ;;
    -h|--help) usage 0 ;;
    *) die "未知参数：$1（--help 查看用法）" ;;
  esac
done

[ -n "$VERSION" ] || die "缺少 --version"
[ -n "$GITEE_URL" ] || die "缺少 --gitee-url"
[ -n "$GITHUB_URL" ] || die "缺少 --github-url"
[ -n "$SIGNING_KEY" ] || die "缺少 --signing-key（私钥必须离线保存，不能提交仓库）"

case "$GITEE_URL" in https://*) ;; *) die "Gitee 地址必须是 HTTPS" ;; esac
case "$GITHUB_URL" in https://*) ;; *) die "GitHub 地址必须是 HTTPS" ;; esac
case "$FORMAT" in zip|dmg) ;; *) die "--format 只能是 zip 或 dmg" ;; esac

if [ -z "$ARCH" ]; then
  ARCH="$(uname -m)"
fi
case "$ARCH" in
  x86_64|arm64|universal) ;;
  *) die "--arch 只能是 x86_64 / arm64 / universal（当前 $ARCH）" ;;
esac

if [ "$DO_BUILD" -eq 1 ]; then
  # 让 App/zip/dmg 的版本号、架构与清单一致；不设版本时 package-macos.sh 仍读 Cargo.toml。
  PADADA_VERSION="$VERSION" PADADA_ARCH="$ARCH" bash "$ROOT/tools/package-macos.sh"
fi

ARTIFACT="$ROOT/dist/padada-$VERSION-macos-$ARCH.$FORMAT"
[ -f "$ARTIFACT" ] || die "找不到产物 $ARTIFACT（先用 PADADA_ARCH=$ARCH 构建：bash tools/package-macos.sh $ARCH）"

HASH="$(shasum -a 256 "$ARTIFACT" | awk '{print $1}')"
SIZE="$(stat -f%z "$ARTIFACT")"
KEY="macos-$ARCH"

mkdir -p "$(dirname "$FEED")"
# 用 Python 合并：保留原有 assets（windows-x64 等），只覆盖本次的 key。
python3 - "$FEED" "$VERSION" "$NOTES" "$KEY" "$GITEE_URL" "$GITHUB_URL" "$HASH" "$SIZE" <<'PY'
import datetime
import json
import pathlib
import sys

feed, version, notes, key, gitee, github, sha, size = sys.argv[1:]
path = pathlib.Path(feed)
data = {}
if path.is_file():
    try:
        data = json.loads(path.read_text(encoding="utf-8-sig"))
    except json.JSONDecodeError:
        data = {}
assets = data.get("assets") if isinstance(data.get("assets"), dict) else {}
assets[key] = {"urls": [gitee, github], "sha256": sha, "size": int(size)}
out = {
    "version": version,
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "notes": notes,
    "assets": assets,
}
path.write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print(f"asset {key}: {sha} ({size} bytes)")
PY

python3 "$ROOT/tools/sign_update.py" "$FEED" "$SIGNING_KEY"
cargo run -q -p padada-core --example verify_update -- "$FEED" >/dev/null

echo "artifact: $ARTIFACT"
echo "sha256:   $HASH ($SIZE bytes)"
echo "feed:     $FEED"
