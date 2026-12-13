# 生产包

> **版本固定 0.1.0（2026-12-11 起）**：不再递增版本号；每次构建直接**覆盖**
> `dist/padada-0.1.0-win64/`、同名 zip 与 `.sha256`，不新建版本目录、不保留旧包。

## 一键打包

```powershell
powershell -ExecutionPolicy Bypass -File tools/package.ps1
```

打包完成后会**自动弹出 `dist/padada-0.1.0-win64` 并选中 `padada.exe`**；自动化环境用 `-NoOpen` 关闭。

产物：

```
dist/padada-<version>-win64/
  padada.exe
  README.txt
  LICENSE.txt
  SHA256.txt
dist/padada-<version>-win64.zip
dist/padada-<version>-win64.zip.sha256
```

版本号取自 `Cargo.toml` 的 `[workspace.package] version`；也可以显式传：

```powershell
tools/package.ps1 -Version 0.2.0
```

## SmartScreen 与启动入口

SmartScreen **不认自签名证书**（只认公共 CA + 声誉），所以签过名的 exe 仍可能每次提示“无法识别的应用”。包内给了两个绕过入口：

- `padada.cmd`：双击它，由 cmd 用 `CreateProcess` 拉起 `padada.exe`，不经过 ShellExecute 的应用声誉检查，不会弹 SmartScreen；
- 登录自启（`HKCU\...\Run\padada` = `<dist>\padada.exe --tray`）：系统直接 CreateProcess，同样不弹；设置页「开机自动启动」可关。

要彻底关掉系统提示（需要管理员）：Windows 安全中心 → 应用和浏览器控制 → 基于声誉的保护 → 关闭「检查应用和文件」。
本机已于 2026-12-11 关闭（`SmartScreenEnabled=Off`）；换机器需重新关闭，或用上面两个入口。

## 代码签名（可选，默认不签）

自签名证书**不能**消除 SmartScreen（它只认公共 CA + 声誉），签了反而每次启动都显示发布者；
所以 `tools/package.ps1` 默认**不签名**。日常启动走 `padada.cmd` 或登录自启即可，不经过 SmartScreen。

确实需要签名时：

```powershell
pwsh -File tools/gen-signing-cert.ps1   # 生成根 CA + 叶子证书，并加入当前用户信任
pwsh -File tools/package.ps1 -Sign      # 打包并签名
```

- 根证书 `CN=padada local root` 只装进**当前用户**的 `Root` / `TrustedPublisher`；
- 叶子证书私钥在 `Cert:\CurrentUser\My`，不落仓库；
- 撤销：`certutil -user -delstore Root <根指纹>`，并删除 `Cert:\CurrentUser\My` 里的叶子证书。

## 图标与版本资源

- `crates/padada-app/app.rc`：图标 + VERSIONINFO（FileDescription/ProductName/FileVersion…）
- `crates/padada-app/assets/app.ico`：由 `crates/padada-ui/assets/brand/app-icon.png` 生成的多尺寸 ico
  （16/24/32/48/64/128/256）
- `crates/padada-app/build.rs`：仅 Windows 目标调用 `embed-resource` 编译 .rc，
  macOS/Linux 构建不受影响

验证：

```powershell
(Get-Item target\release\padada.exe).VersionInfo | Format-List FileDescription,ProductName,FileVersion
```

## 说明

- 便携版：不写注册表；数据在 `%LOCALAPPDATA%\padada`。
- 未做代码签名：SmartScreen 首次会提示，需要证书后补签。
- 没有做安装器（MSI/Inno）。需要安装器时可在本目录产物之上接 WiX 或 Inno Setup。

## 发布流程：只推 GitHub，Gitee 自动同步

GitHub `logicloop86/Padada` 是唯一源，Gitee `myspace1111/Padada` 是镜像。

1. 在 GitHub 配置加密 secret `GITEE_TOKEN`（Gitee 私人令牌，需 projects 权限）。
2. push 分支/标签，或发布 GitHub Release；`.github/workflows/gitee-sync.yml` 会：
   - `mirror-code`：`git push --mirror` 同步所有分支与标签；
   - `mirror-release`（release published）：下载 GitHub Release 全部资产，按 tag
     创建/更新 Gitee Release 并上传资产。
3. 首次验证：在 GitHub Actions 里手动 **Run workflow**（workflow_dispatch），确认
   Gitee 分支/标签出现；再发一个 draft release → publish 测试资产同步。
4. 若 Gitee Release 里已有同名附件，当前会重复上传；清理旧附件后重跑即可。

注意：Gitee 的「仓库镜像」只同步代码，不同步 Releases；因此这里用 Actions 同时做
代码与发行版同步。token 只从 secret 注入，日志由 GitHub 自动掩码；不要开 `set -x`。

## macOS 构建与打包（CI）

GitHub Actions `macos-build.yml` 在 `macos-15-intel` 上跑
`cargo check --workspace --all-targets --locked`、`cargo test --workspace --locked`，
然后在**同一个 job** 内：

1. `rustup target add aarch64-apple-darwin`；
2. `PADADA_ARCH=x86_64 bash tools/package-macos.sh`（Intel 单架构）；
3. `PADADA_ARCH=universal bash tools/package-macos.sh`：同时构建
   `x86_64-apple-darwin` 与 `aarch64-apple-darwin`，用 `lipo -create` 合并进
   `Padada.app/Contents/MacOS/padada`；
4. `lipo -info` 校验含 `x86_64` 与 `arm64`；
5. 上传 `dist/*.dmg`、`dist/*.zip` 与 `dist/SHA256.txt`。

不需要容量紧张的 `macos-15` arm64 runner：arm64 切片在 Intel runner 上交叉编译，
再由 `lipo` 合并。Intel 与 universal 产物一次 job 全部产出。

本地 macOS 构建：

```bash
cargo test --workspace --locked

# 本机架构（默认）
bash tools/package-macos.sh

# 指定架构
bash tools/package-macos.sh x86_64
bash tools/package-macos.sh arm64
bash tools/package-macos.sh --arch universal
PADADA_ARCH=universal bash tools/package-macos.sh

# 不构建，只打印将要执行的命令与产物名（Windows/Linux 也可跑）
bash tools/package-macos.sh --arch universal --dry-run

open dist/Padada.app
```

Universal 构建需要两个 target；脚本在 `rustup` 存在时会幂等执行
`rustup target add x86_64-apple-darwin aarch64-apple-darwin`。也可手工预装：

```bash
rustup target add x86_64-apple-darwin aarch64-apple-darwin
```

产物命名：`dist/padada-<version>-macos-<arch>.dmg` / `.zip`，其中 `<arch>` 为
`x86_64`、`arm64` 或 `universal`；内含 `Padada.app`（Info.plist、AppIcon.icns、
MacOS/padada）。**Info.plist 不随架构变化**，仍只替换 `__VERSION__`。
`dist/SHA256.txt` 汇总当前 dist 下全部 zip/dmg，因此同一 job 的 x86_64 与
universal 会一起列出。

当前为 ad-hoc 签名（`codesign --sign -`），公开分发前仍需 Developer ID 签名 +
`notarytool` 公证；完整方案（证书、entitlements、stapler、验证命令、CI secrets）
见 [`docs/MACOS-SIGNING.md`](MACOS-SIGNING.md)。注意签名必须在 `lipo` 之后，
否则合并会破坏签名。

Windows 本机无法执行 macOS 编译/打包；CI 首次推送后以 Actions 日志为准迭代。
`tools/tests/test-package-macos.sh` 提供纯静态/干跑断言（脚本语法、架构解析、
产物命名、CI 必需步骤、签名文档存在性），可在 Windows(Git Bash) 直接运行。

### macOS 本机打包：依赖与失败排查

`tools/package-macos.sh` 面向 macOS 13+，需要：

- Xcode Command Line Tools（提供 `codesign`、`iconutil`、`hdiutil`、`ditto`、`shasum`、
  `lipo`）：`xcode-select --install`；用 `xcode-select -p` 确认路径。
- Rust stable（`rustup` 安装即可；Apple Silicon 默认 `aarch64-apple-darwin`）。
- 仓库根目录的 `assets/brand/icon-*.png`（16/32/64/128/256/512/1024），
  缺失时脚本会跳过 `.icns`，app 仍能启动但没有图标。

常见失败与处理：

1. **`cargo: command not found`**：安装 rustup 后重开终端，确认
   `cargo --version`、`rustc --version`。
2. **`xcrun: error: invalid active developer path`** 或 `iconutil: command not found`：
   执行 `xcode-select --install`；已装完整 Xcode 时用
   `sudo xcode-select -s /Applications/Xcode.app/Contents/Developer`。
3. **`iconutil` 失败 / iconset 缺图**：确认 `assets/brand/icon-*.png` 齐全。
   可先单独运行 `bash tools/gen_app_icns.sh` 看具体缺哪张；
   也可以临时删掉 `assets/brand/AppIcon.iconset` 重跑。
4. **`codesign` 失败**：脚本里的 ad-hoc 签名失败会被 `|| true` 忽略，app 仍会产出，
   但可能无法启动或被 Gatekeeper 拦截。手动补签：
   `codesign --force --deep --sign - dist/Padada.app`；
   下载/传输来的包可 `xattr -dr com.apple.quarantine dist/Padada.app`。
   ad-hoc 只适合本机/测试，公开分发要用 Developer ID + `notarytool`。
5. **`hdiutil: create failed - Resource busy`**：先卸载残留卷
   `hdiutil detach "/Volumes/Padada <version>"` 再重跑；zip 已生成时可直接用 zip。
6. **app 打不开（“已损坏”/“无法验证开发者”）**：先 `codesign -dv --verbose=4 dist/Padada.app`
   看签名；未公证的包需右键打开或在“隐私与安全性”里允许。发布版必须公证。
7. **架构不符 / universal 缺切片**：产物名由架构参数决定，不再依赖 `uname -m`。
   Intel 用 `x86_64`，Apple Silicon 用 `arm64`，双架构用 `universal`。
   Universal 构建后必须 `lipo -info dist/Padada.app/Contents/MacOS/padada`
   看到 `x86_64 arm64`；缺 target 时先 `rustup target add aarch64-apple-darwin`。
8. **版本号**：来自根 `Cargo.toml` 的 `version`，同时写进 Info.plist 与产物文件名；
   改版本后重新打包，不要手改 `dist` 里的旧包。

本阶段产出可运行的 `.app`/dmg/zip，并已具备 macOS 自动更新（下载-验签-替换-重启，
见 `docs/MACOS-UPDATE.md`）；更新清单的 macOS 资产键支持
`macos-x86_64`、`macos-arm64`、`macos-universal`。

## 双平台更新清单

Windows 本机先生成/打包 `padada-<version>-win64.zip`，再把 macOS CI 产物
`.dmg` 下载到本地，用一次调用生成同时含 `windows-x64` 与 `macos-x86_64`
的签名清单（0.2.0 实际发布示例）：

```powershell
powershell -File tools/release.ps1 -Version 0.2.0 `
  -GiteeAssetUrl  https://gitee.com/myspace1111/padada/releases/download/v0.2.0/padada-0.2.0-win64.zip `
  -GitHubAssetUrl https://github.com/logicloop86/Padada/releases/download/v0.2.0/padada-0.2.0-win64.zip `
  -MacGiteeAssetUrl  https://gitee.com/myspace1111/padada/releases/download/v0.2.0/padada-0.2.0-macos-x86_64.dmg `
  -MacGitHubAssetUrl https://github.com/logicloop86/Padada/releases/download/v0.2.0/padada-0.2.0-macos-x86_64.dmg `
  -MacAssetPath .\dist\padada-0.2.0-macos-x86_64.dmg `
  -SigningKey <offline-key.pem> -NoOpen
```

发布 universal 时把三个 Mac 路径换成 `padada-<version>-macos-universal.dmg`，
并加 `-MacArch universal`（版本号必须与实际 Release 一致）：

```powershell
powershell -File tools/release.ps1 -Version 0.2.1 `
  -GiteeAssetUrl  https://gitee.com/myspace1111/padada/releases/download/v0.2.1/padada-0.2.1-win64.zip `
  -GitHubAssetUrl https://github.com/logicloop86/Padada/releases/download/v0.2.1/padada-0.2.1-win64.zip `
  -MacGiteeAssetUrl  https://gitee.com/myspace1111/padada/releases/download/v0.2.1/padada-0.2.1-macos-universal.dmg `
  -MacGitHubAssetUrl https://github.com/logicloop86/Padada/releases/download/v0.2.1/padada-0.2.1-macos-universal.dmg `
  -MacAssetPath .\dist\padada-0.2.1-macos-universal.dmg `
  -MacArch universal `
  -SigningKey <offline-key.pem> -NoOpen
```

`-MacArch` 取 `x86_64`（默认，保持 0.2.0 行为）、`arm64` 或 `universal`，
对应清单键 `macos-<arch>`。清单写入 `updates/latest.json`，macOS 客户端优先取
精确架构，缺失时回退 `macos-universal`；未提供 Mac 参数时保持 Windows-only 行为。
