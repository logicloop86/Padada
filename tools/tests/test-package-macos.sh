#!/usr/bin/env bash
# macOS 打包脚本的静态断言 + 干跑校验。
#
# 可在 Windows(Git Bash)/Linux 上运行：不调用 cargo / lipo / codesign / hdiutil，
# 只检查脚本语法、架构解析、产物命名与 CI 配置是否包含 universal 必需步骤。
#
# 用法（仓库根目录）：bash tools/tests/test-package-macos.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

fail() { echo "FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }

assert_contains() {
  local haystack="$1" needle="$2" label="$3"
  case "$haystack" in
    *"$needle"*) ok "$label" ;;
    *) fail "$label（缺少：$needle）" ;;
  esac
}

assert_not_contains() {
  local haystack="$1" needle="$2" label="$3"
  case "$haystack" in
    *"$needle"*) fail "$label（不应出现：$needle）" ;;
    *) ok "$label" ;;
  esac
}

plan() {
  # $@ = package-macos.sh 的参数；stdout 为计划行。
  bash tools/package-macos.sh --dry-run "$@"
}

# 1. 语法检查（macOS 自带 bash 3.2 也要通过）。
for f in tools/package-macos.sh tools/release-macos.sh tools/gen_app_icns.sh \
         tools/tests/test-package-macos.sh; do
  bash -n "$f" || fail "bash -n $f"
  ok "syntax $f"
done

# 2. x86_64 单架构：只构建一个 target，产物名带 macos-x86_64。
X64="$(plan x86_64)"
assert_contains "$X64" "cargo build --release -p padada-app --locked --target x86_64-apple-darwin" "x86_64 build target"
assert_contains "$X64" "macos-x86_64.zip" "x86_64 zip name"
assert_contains "$X64" "macos-x86_64.dmg" "x86_64 dmg name"
assert_not_contains "$X64" "lipo -create" "x86_64 has no lipo step"

# 3. arm64：aarch64-apple-darwin target，产物名归一化为 macos-arm64。
ARM="$(plan arm64)"
assert_contains "$ARM" "cargo build --release -p padada-app --locked --target aarch64-apple-darwin" "arm64 build target"
assert_contains "$ARM" "macos-arm64.zip" "arm64 zip name"
assert_contains "$ARM" "macos-arm64.dmg" "arm64 dmg name"
assert_not_contains "$ARM" "lipo -create" "arm64 has no lipo step"

# 4. universal：两个 target 都构建，lipo 合并并用 lipo -info 验证。
UNI="$(plan universal)"
assert_contains "$UNI" "--target x86_64-apple-darwin" "universal builds x86_64"
assert_contains "$UNI" "--target aarch64-apple-darwin" "universal builds arm64"
assert_contains "$UNI" "lipo -create -output" "universal lipo create"
assert_contains "$UNI" "lipo -info" "universal lipo verify"
assert_contains "$UNI" "macos-universal.zip" "universal zip name"
assert_contains "$UNI" "macos-universal.dmg" "universal dmg name"

# 5. 环境变量与位置参数的优先级。
ENV_PLAN="$(PADADA_ARCH=universal bash tools/package-macos.sh --dry-run)"
assert_contains "$ENV_PLAN" "macos-universal.zip" "PADADA_ARCH=universal"

ENV_WITH_POSITIONAL="$(PADADA_ARCH=universal bash tools/package-macos.sh --dry-run arm64)"
assert_contains "$ENV_WITH_POSITIONAL" "macos-arm64.zip" "positional overrides PADADA_ARCH"
assert_not_contains "$ENV_WITH_POSITIONAL" "macos-universal.zip" "positional overrides env (no universal)"

# native 解析（用 PADADA_HOST_ARCH 模拟两类宿主机）。
NATIVE_ARM="$(PADADA_HOST_ARCH=arm64 bash tools/package-macos.sh --dry-run)"
assert_contains "$NATIVE_ARM" "macos-arm64.zip" "native on arm64"
NATIVE_X64="$(PADADA_HOST_ARCH=x86_64 bash tools/package-macos.sh --dry-run)"
assert_contains "$NATIVE_X64" "macos-x86_64.zip" "native on x86_64"

# 非法架构必须拒绝。
if bash tools/package-macos.sh --dry-run bogus >/dev/null 2>&1; then
  fail "非法架构未被拒绝"
fi
ok "invalid arch rejected"

# 6. Info.plist 必须架构无关，且仍用 __VERSION__ 占位。
PLIST="$(cat tools/packaging/Info.plist)"
assert_contains "$PLIST" "<key>CFBundleExecutable</key><string>padada</string>" "Info.plist executable"
assert_contains "$PLIST" "__VERSION__" "Info.plist version placeholder"
assert_not_contains "$PLIST" "LSArchitecturePriority" "Info.plist has no arch priority"
assert_not_contains "$PLIST" "x86_64" "Info.plist is arch-neutral (x86_64)"
assert_not_contains "$PLIST" "arm64" "Info.plist is arch-neutral (arm64)"

# 7. CI：同 job 在 macos-15-intel 上构建 x86_64 + universal 并验证 lipo。
WF="$(cat .github/workflows/macos-build.yml)"
assert_contains "$WF" "runs-on: macos-15-intel" "CI runner macos-15-intel"
assert_contains "$WF" "rustup target add aarch64-apple-darwin" "CI adds arm64 target"
assert_contains "$WF" "PADADA_ARCH: x86_64" "CI builds x86_64"
assert_contains "$WF" "PADADA_ARCH: universal" "CI builds universal"
assert_contains "$WF" "lipo -info" "CI verifies universal with lipo"
assert_contains "$WF" "dist/*.dmg" "CI uploads dmg"
assert_contains "$WF" "dist/*.zip" "CI uploads zip"
assert_not_contains "$WF" "runs-on: macos-14" "CI no longer runs on retired macos-14"
assert_not_contains "$WF" "os: [macos-14]" "CI matrix no longer uses macos-14"

# 8. 发布脚本：macOS 支持 universal，Windows 脚本可按架构写 macos-<arch> 键。
REL_SH="$(cat tools/release-macos.sh)"
assert_contains "$REL_SH" "x86_64|arm64|universal" "release-macos accepts universal"
assert_contains "$REL_SH" 'KEY="macos-$ARCH"' "release-macos builds asset key"

REL_PS="$(cat tools/release.ps1)"
assert_contains "$REL_PS" '[string]$MacArch' "release.ps1 has MacArch parameter"
assert_contains "$REL_PS" '"macos-$MacArch"' "release.ps1 builds asset key from MacArch"
assert_contains "$REL_PS" 'universal' "release.ps1 mentions universal"

# 9. 文档：universal 与签名/公证方案已落盘。
assert_contains "$(cat docs/PACKAGING.md)" "universal" "PACKAGING mentions universal"
assert_contains "$(cat docs/RELEASE_NOTES.md)" "universal" "RELEASE_NOTES mentions universal"
SIGN="$(cat docs/MACOS-SIGNING.md)"
for token in "Developer ID" "notarytool" "stapler" "entitlements"; do
  assert_contains "$SIGN" "$token" "MACOS-SIGNING contains $token"
done

# 10. 签名模板必须能解析成 plist，且不引入沙盒（沙盒会挡抓屏/全局热键）。
ENT="$(cat tools/packaging/padada.entitlements)"
assert_contains "$ENT" "<plist version=\"1.0\">" "entitlements plist header"
assert_not_contains "$ENT" "<key>com.apple.security.app-sandbox</key>" "entitlements not sandboxed"

echo "all package-macos static checks passed"
