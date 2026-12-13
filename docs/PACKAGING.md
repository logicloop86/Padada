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

GitHub Actions `macos-build.yml` 在 `macos-14` 上跑
`cargo check --workspace --all-targets --locked`、`cargo test --workspace --locked`，
然后执行 `tools/package-macos.sh`，上传 `dist/*.dmg` 与 `dist/*.zip`。

本地 macOS 构建：

```bash
cargo test --workspace --locked
bash tools/package-macos.sh
open dist/Padada.app
```

产物：`dist/padada-<version>-macos-<arch>.dmg` / `.zip`，内含
`Padada.app`（Info.plist、AppIcon.icns、MacOS/padada）。当前为 ad-hoc 签名，
公开分发前仍需 Developer ID 签名 + `notarytool` 公证；DMG/zip 的 SHA256 写入
`dist/SHA256.txt`。CI 在 macOS 14 运行，首次推送后以 Actions 日志为准迭代
macOS 编译/测试问题（Windows 本机无法验证）。

### macOS 本机打包：依赖与失败排查

`tools/package-macos.sh` 面向 macOS 13+，需要：

- Xcode Command Line Tools（提供 `codesign`、`iconutil`、`hdiutil`、`ditto`、`shasum`）：
  `xcode-select --install`；用 `xcode-select -p` 确认路径。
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
7. **架构不符**：脚本产物名带 `$(uname -m)`；Apple Silicon 上构建的是 arm64。
   需要 Intel/Universal 时得加 `x86_64-apple-darwin` target 并用 `lipo` 合并，
   属于阶段3，不在当前脚本范围。
8. **版本号**：来自根 `Cargo.toml` 的 `version`，同时写进 Info.plist 与产物文件名；
   改版本后重新打包，不要手改 `dist` 里的旧包。

本阶段只产出可运行 `.app`/dmg/zip；macOS 自动更新（下载-验签-替换-重启）是阶段2，
当前 updater 仍只适用于 Windows，不要用它测试 Mac 包。

## 0.2.0 双平台更新清单

Windows 本机先生成/打包 `padada-<version>-win64.zip`，再把 macOS CI 产物
`.dmg` 下载到本地，用一次调用生成同时含 `windows-x64` 与 `macos-x86_64`
的签名清单：

```powershell
powershell -File tools/release.ps1 -Version 0.2.0 `
  -GiteeAssetUrl  https://gitee.com/myspace1111/padada/releases/download/v0.2.0/padada-0.2.0-win64.zip `
  -GitHubAssetUrl https://github.com/logicloop86/Padada/releases/download/v0.2.0/padada-0.2.0-win64.zip `
  -MacGiteeAssetUrl  https://gitee.com/myspace1111/padada/releases/download/v0.2.0/padada-0.2.0-macos-x86_64.dmg `
  -MacGitHubAssetUrl https://github.com/logicloop86/Padada/releases/download/v0.2.0/padada-0.2.0-macos-x86_64.dmg `
  -MacAssetPath .\dist\padada-0.2.0-macos-x86_64.dmg `
  -SigningKey <offline-key.pem> -NoOpen
```

清单写入 `updates/latest.json`，macOS 客户端优先取 dmg；未提供 Mac 参数时保持
0.1.x 的 Windows-only 行为。
