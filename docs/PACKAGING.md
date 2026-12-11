# 生产包

> **版本固定 0.1.0（2026-12-11 起）**：不再递增版本号；每次构建直接**覆盖**
> `dist/padada-0.1.0-win64/`、同名 zip 与 `.sha256`，不新建版本目录、不保留旧包。

## 一键打包

```powershell
powershell -ExecutionPolicy Bypass -File tools/package.ps1
```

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

## 代码签名（本机自签名）

未签名的 exe 会被 Microsoft Defender SmartScreen 拦（“无法识别的应用”）。2026-12-11 起用本机自签名证书：

```powershell
pwsh -File tools/gen-signing-cert.ps1   # 一次性：生成根 CA + 叶子证书，并加入当前用户信任
pwsh -File tools/sign.ps1               # 给 dist 里的 exe 签名（package.ps1 会自动调用）
```

- 根证书 `CN=padada local root` 只装进**当前用户**的 `Root` / `TrustedPublisher`，不影响其他账户；
- 叶子证书 `CN=padada local build` 的私钥在 `Cert:\CurrentUser\My`，不落仓库；
- `tools/package.ps1` 在算哈希前自动调用 `sign.ps1`；没有证书时只警告、不中断打包；
- 换机器/重装系统后要重跑 `gen-signing-cert.ps1` 再重新打包；
- 撤销：`certutil -user -delstore Root <根证书指纹>` + 删掉 `Cert:\CurrentUser\My` 里的叶子证书。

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
