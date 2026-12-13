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
