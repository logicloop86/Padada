# macOS Developer ID 签名与公证（方案）

> 状态：**方案文档**。当前 `tools/package-macos.sh` 仍使用 ad-hoc 签名
> （`codesign --sign -`），只适合本机/测试；公开分发必须按本文接入
> Developer ID + Hardened Runtime + notarytool 公证。
>
> Universal 构建（x86_64 + arm64 用 lipo 合并）与签名相互独立：**必须先 lipo
> 再 codesign**，否则签名只覆盖单个切片，合并后签名立即失效。

## 1. 当前 ad-hoc 签名的限制

| 项 | 现状 |
|---|---|
| 签名标识 | `codesign --force --deep --sign -`，identity 为 `-`（ad-hoc），无证书链、无 Team ID |
| 公证 | 未提交 Apple notary 服务，无公证票据（ticket） |
| Gatekeeper | 从浏览器/邮件下载后带 `com.apple.quarantine`，首次打开提示“无法验证开发者”或“已损坏” |
| 绕过方式 | 右键 → 打开；或 `xattr -dr com.apple.quarantine dist/Padada.app` |
| 自动更新 | 现有 updater 只做 `codesign --verify --deep --strict`，ad-hoc 包可通过；但替换后仍会被 Gatekeeper 拦截 |
| 能否公证 | **不能**。notarytool 只接受 Developer ID Application 签名的产物 |
| 完整性 | ad-hoc 签名绑定 bundle 内容；任何修改（含 lipo 后再签遗漏）都会让签名失效 |

结论：ad-hoc 只用于本地开发与 CI 冒烟；要“下载即开”，必须完成本文第 3–6 节。

## 2. 前置条件

1. **Apple Developer Program** 会员（个人或公司，年费制），拿到 **Team ID**
   （<https://developer.apple.com/account> → Membership）。
2. **Developer ID Application** 证书。注意不是：
   - `Apple Development`（只能本机/设备调试）；
   - `Apple Distribution` / `Mac Installer Distribution`（App Store / pkg 用）。
3. macOS 13+ 与 Xcode Command Line Tools：`xcode-select --install`；
   `xcrun notarytool --version` 应可用。
4. 公证凭据二选一：
   - Apple ID + **App 专用密码**（<https://appleid.apple.com> → 登录与安全）；
   - App Store Connect **API Key**（`.p8` + Key ID + Issuer ID），更适合 CI。

## 3. 证书申请与安装

### 3.1 生成 CSR 并申请证书

1. 钥匙串访问 → 证书助理 → 从证书颁发机构请求证书；
   常用名称填 `Padada Developer ID`，选择“存储到磁盘”，得到 `.certSigningRequest`。
2. 打开 <https://developer.apple.com/account/resources/certificates> →
   新建证书 → **Developer ID Application** → 上传 CSR → 下载 `.cer`。
3. 双击 `.cer` 装入 **login** 钥匙串；确认私钥在同一钥匙串条目下。

### 3.2 验证证书

```bash
security find-identity -v -p codesigning
# 期望一行：
#   1) XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX "Developer ID Application: Example (TEAMID1234)"
```

### 3.3 导出给 CI

钥匙串访问中右键该证书 → 导出为 `.p12`，设置密码。CI 里用 base64 存放：

```bash
base64 -i DeveloperID.p12 | pbcopy   # 粘贴到 GitHub Secret APPLE_CERT_P12_BASE64
```

**私钥绝不进仓库。** 建议离线备份 `.p12`，并记下密码。

## 4. Entitlements 与 Hardened Runtime

公证要求开启 **Hardened Runtime**（`codesign --options runtime`）。
Padada 是非沙盒应用，默认不需要额外 entitlement；仓库提供模板
`tools/packaging/padada.entitlements`（空字典，明确不启用 App Sandbox）。

为什么不启用 App Sandbox：沙盒会阻止屏幕抓取、全局热键、窗口枚举，以及
自动更新替换自身 `.app` 目录。**不要**为了“更安全”加
`com.apple.security.app-sandbox`。

只有将来引入 JIT 类能力时才按需追加，例如：

```xml
<key>com.apple.security.cs.allow-jit</key><true/>
```

任何新增 entitlement 都必须能说明“不加会坏在哪”，并单独评审。

## 5. 签名（在 lipo 之后）

### 5.1 顺序

1. 构建 x86_64 与 arm64；
2. `lipo -create` 合并成 `Padada.app/Contents/MacOS/padada`；
3. （如有嵌套 framework/dylib/helper）**由内向外**逐个签名；
4. 签名主可执行文件与 `.app`；
5. 校验。

当前 Padada 是单二进制、无嵌套 helper，因此直接签 `.app` 即可。

### 5.2 命令

```bash
IDENTITY="Developer ID Application: Example (TEAMID1234)"
APP="dist/Padada.app"

# 1) 先确认 fat binary 含两个架构
lipo -info "$APP/Contents/MacOS/padada"

# 2) 主可执行文件（可选，签 .app 时也会覆盖，但显式更清晰）
codesign --force --options runtime --timestamp \
  --sign "$IDENTITY" \
  --entitlements tools/packaging/padada.entitlements \
  "$APP/Contents/MacOS/padada"

# 3) 整个 bundle（同样带 Hardened Runtime + 安全时间戳）
codesign --force --options runtime --timestamp \
  --sign "$IDENTITY" \
  --entitlements tools/packaging/padada.entitlements \
  "$APP"

# 4) 校验
codesign --verify --deep --strict --verbose=2 "$APP"
codesign -dv --verbose=4 "$APP"
lipo -info "$APP/Contents/MacOS/padada"   # 签名后仍应含 x86_64 + arm64
```

`codesign -dv --verbose=4` 期望看到：

```text
Authority=Developer ID Application: Example (TEAMID1234)
Authority=Developer ID Certification Authority
Authority=Apple Root CA
TeamIdentifier=TEAMID1234
Runtime Version=...
flags=0x10000(runtime)
```

### 5.3 关于 `--deep`

- **签名**时不要依赖 `--deep`：它按不可预测的顺序处理嵌套代码，容易漏签或签错。
- **校验**时可以用 `--deep --strict`。
- 现有 ad-hoc 脚本里的 `--deep` 只是临时兜底，正式签名应改为显式逐项签名。

## 6. 公证（notarytool）

### 6.1 保存凭据

App 专用密码方式：

```bash
xcrun notarytool store-credentials "padada-notary" \
  --apple-id "dev@example.com" \
  --team-id "TEAMID1234" \
  --password "abcd-efgh-ijkl-mnop"   # App 专用密码，不是 Apple ID 登录密码
```

API Key 方式（推荐 CI）：

```bash
xcrun notarytool store-credentials "padada-notary" \
  --key "/secure/AuthKey_ABC123DEFG.p8" \
  --key-id "ABC123DEFG" \
  --issuer "00000000-0000-0000-0000-000000000000"
```

凭据存进当前用户的钥匙串，CI 里每次运行重新导入。

### 6.2 提交 .app（先公证 zip，再 staple 回 .app）

notarytool 不接受裸 `.app` 目录，需要 zip/dmg/pkg：

```bash
ditto -c -k --keepParent "$APP" dist/Padada-notarize.zip
xcrun notarytool submit dist/Padada-notarize.zip \
  --keychain-profile padada-notary --wait
# 成功输出 status: Accepted 和 submission id

# 把票据钉进 .app，离线也能通过 Gatekeeper
xcrun stapler staple "$APP"
xcrun stapler validate "$APP"
```

失败时拉日志：

```bash
xcrun notarytool log <submission-id> --keychain-profile padada-notary
```

常见拒绝原因：未开 Hardened Runtime、二进制未签名、使用了被弃用 API、
bundle 内含未签名可执行文件。

### 6.3 制作 dmg 并公证 dmg

自动更新用 zip 或 dmg 均可；对下载体验最好的是“已 staple 的 dmg”：

```bash
# 用已 staple 的 .app 制作 dmg
hdiutil create -volname "Padada 0.2.1" -srcfolder "$APP" -ov -format UDZO dist/padada-0.2.1-macos-universal.dmg

# dmg 也单独签名（可选但推荐）并公证
codesign --force --timestamp --sign "$IDENTITY" dist/padada-0.2.1-macos-universal.dmg
xcrun notarytool submit dist/padada-0.2.1-macos-universal.dmg \
  --keychain-profile padada-notary --wait
xcrun stapler staple dist/padada-0.2.1-macos-universal.dmg
xcrun stapler validate dist/padada-0.2.1-macos-universal.dmg
```

### 6.4 最终验证（发布前必跑）

```bash
# .app
codesign --verify --deep --strict --verbose=2 dist/Padada.app
spctl --assess --type execute --verbose=4 dist/Padada.app
# 期望：accepted / source=Notarized Developer ID

# .dmg
spctl --assess --type open --context context:primary-signature --verbose=4 dist/padada-0.2.1-macos-universal.dmg
# 期望：accepted / source=Notarized Developer ID

# 架构未被签名破坏
lipo -info dist/Padada.app/Contents/MacOS/padada
```

再在一台**未登录开发者账号**的干净 Mac 上删除隔离属性前直接双击，确认
Gatekeeper 放行。

## 7. CI 接入草图（尚未启用）

在 `macos-build.yml` 的 universal 构建之后追加（凭据全部走 Secrets）：

```yaml
env:
  APPLE_CERT_P12_BASE64: ${{ secrets.APPLE_CERT_P12_BASE64 }}
  APPLE_CERT_PASSWORD: ${{ secrets.APPLE_CERT_PASSWORD }}
  APPLE_ID: ${{ secrets.APPLE_ID }}
  APPLE_TEAM_ID: ${{ secrets.APPLE_TEAM_ID }}
  APPLE_APP_PASSWORD: ${{ secrets.APPLE_APP_PASSWORD }}
  KEYCHAIN_PASSWORD: ${{ secrets.KEYCHAIN_PASSWORD }}
steps:
  - name: Import Developer ID certificate
    run: |
      set -euo pipefail
      KEYCHAIN="$RUNNER_TEMP/padada-signing.keychain-db"
      echo "$APPLE_CERT_P12_BASE64" | base64 --decode > "$RUNNER_TEMP/cert.p12"
      security create-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
      security set-keychain-settings -lut 21600 "$KEYCHAIN"
      security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
      security import "$RUNNER_TEMP/cert.p12" -k "$KEYCHAIN" \
        -P "$APPLE_CERT_PASSWORD" -T /usr/bin/codesign
      security set-key-partition-list -S apple-tool:,apple: \
        -k "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
      security list-keychains -d user -s "$KEYCHAIN" $(security list-keychains -d user | tr -d '"')
      security find-identity -v -p codesigning "$KEYCHAIN"
  - name: Sign, notarize, staple
    run: |
      set -euo pipefail
      IDENTITY="$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application:.*\)"/\1/p' | head -n1)"
      codesign --force --options runtime --timestamp --sign "$IDENTITY" \
        --entitlements tools/packaging/padada.entitlements dist/Padada.app
      ditto -c -k --keepParent dist/Padada.app dist/Padada-notarize.zip
      xcrun notarytool store-credentials padada-notary \
        --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD"
      xcrun notarytool submit dist/Padada-notarize.zip --keychain-profile padada-notary --wait
      xcrun stapler staple dist/Padada.app
      xcrun stapler validate dist/Padada.app
```

建议把“导入证书 + 签名 + 公证”抽成 `tools/sign-macos.sh`，本地与 CI 共用一份，
避免命令散落（与 `package-macos.sh` 的单一实现原则一致）。该脚本尚未落地。

## 8. 与 Universal 构建的关系

- 顺序固定：**构建两个 target → lipo → 签名 → 公证**。
- lipo 会改写 `Contents/MacOS/padada`，之前任何签名都会失效。
- 签名/公证对 fat binary 是一次操作，不必分架构各签一次。
- `tools/package-macos.sh` 当前在 lipo 之后做 ad-hoc 签名；接入正式签名时，
  把最后的 `codesign --sign -` 替换为上面的 Developer ID 命令即可，
  产物命名（`padada-<version>-macos-universal.*`）与 Info.plist 不变。

## 9. 常见错误

| 报错/现象 | 原因 | 处理 |
|---|---|---|
| notarytool `401 Unauthorized` | Apple ID/Team ID 不匹配，或用了登录密码而非 App 专用密码 | 重新生成 App 专用密码 / 检查 Team ID |
| `The signature of the binary is invalid` | lipo / 修改 bundle 后没有重新签名 | 调整顺序，签名放到最后 |
| `code object is not signed at all` | 嵌套 helper/dylib 未签名 | 由内向外逐个签名，再签 .app |
| `not valid for use in process using Library Validation` | 加载了未签名或不同 Team ID 的库 | 给库签名，或谨慎使用 `disable-library-validation` |
| Gatekeeper 仍提示“已损坏” | 未 staple、隔离属性未清除、或公证未 Accepted | `stapler validate` + `spctl` 复核；不要只清 quarantine |
| `The executable does not have the hardened runtime enabled` | codesign 少了 `--options runtime` | 重新签名并确认 `flags=0x10000(runtime)` |
| Universal 包在 Intel/ARM 上单边无法启动 | 某一架构切片缺失或损坏 | `lipo -info` / `lipo -archs` 必须含 `x86_64 arm64` |

## 10. 参考

- Apple: Notarizing macOS software before distribution
- Apple: Developer ID — sign, notarize, staple
- `xcrun notarytool --help`、`man codesign`、`man stapler`
