# macOS 自动更新（阶段 2）

> 分支：`feat/macos-update`（基于 master `f7e1396`）。
> 目标：在 Windows 自动更新不改行为的前提下，让 macOS x86_64 可按同一份
> 已签名清单完成「检查 → 下载 → 校验 → 解压/挂载 → 退出替换 → 重启」。

## 1. 清单与资产选择

清单结构不变（`updates/latest.json`，ed25519 签名对象仍是去掉 `signature`
后的规范 JSON）。新增 macOS 资产键：

| 键 | 用途 | 状态 |
|---|---|---|
| `macos-x86_64` | Intel Mac（macos-15-intel CI 产物） | 本次实现 |
| `macos-arm64` | Apple Silicon 专用包 | 预留 |
| `macos-universal` | 通用包（x86_64 + arm64） | macOS CI 同 job 产出 |

选择逻辑只有一份：`padada_core::update::asset_keys(target_os, target_arch)`。

- `windows` → `[windows-x64]`（与阶段 1 完全一致）；
- `macos` + `aarch64` → `[macos-arm64, macos-universal]`；
- `macos` + 其它 → `[macos-x86_64, macos-universal]`；
- 未支持平台 → 空，`available_for` 返回明确错误。

客户端传入的平台/架构来自 `padada_platform::update::target_platform()`
（`std::env::consts::{OS, ARCH}`），`app` / `ui` 层没有 `#[cfg]` 或手写平台判断。

缺少对应资产时返回 `清单没有 macos-x86_64 资产`，不静默跳过更新。

## 2. macOS 更新流程

```
检查（portable::update::check，ed25519 验签）
  → 下载到 <临时目录>/padada-updates/<version>/padada-update.{zip,dmg}
  → SHA256 校验
  → 解包：
       zip  → 校验条目（拒绝 ../、绝对路径、多顶层）→ ditto -x -k
       dmg  → hdiutil attach -nobrowse -readonly → ditto → hdiutil detach
  → 校验 .app 结构（Contents/MacOS/padada、Contents/Info.plist）
  → xattr -dr com.apple.quarantine + codesign --verify --deep --strict
  → 生成 <临时目录>/apply-update.sh
  → 进程退出
  → 脚本等待旧 pid 退出 → 备份旧 .app → 替换 → 验签 → 启动新版
  → 任一步失败：恢复备份并启动旧版，写失败提示
```

### 替换脚本（`apply-update.sh`）

- 由 `portable::update::mac_install_script` 生成，**所有路径按 POSIX 单引号嵌入**，
  因此 `/Applications/Padada App.app`、`O'Brien` 等路径不会被拆词或提前闭合。
- 脚本只认生成时的绝对路径，不接受外部参数，降低被替换/注入的空间。
- 失败分支：
  - 备份失败：不动旧版，直接中止；
  - 替换失败：`rm -rf` 新目录后 `ditto` 备份回去，重启旧版；
  - 验签失败：同上；
  - `open` 新版失败：同上。
- 失败原因写到 `<数据目录>/updates/install-failure.txt`；下次启动
  `App::new` 读取一次并显示到关于页/Toast，然后删除，**不是静默失败**。

### 路径、权限与 quarantine

| 情况 | 处理 |
|---|---|
| 路径含空格 / 单引号 | 单引号转义，脚本变量全部加双引号 |
| 从 DMG 直接运行（App Translocation） | 启动替换前检测 `/AppTranslocation/`，提示先拖进「应用程序」 |
| `/Applications` 不可写 | 写探测文件，失败时返回「安装目录不可写（路径）…」 |
| 开发构建（无 `.app`） | `app_bundle_from_exe` 返回明确错误，不覆盖 target 产物 |
| quarantine（ad-hoc 签名） | 解包后 `xattr -dr com.apple.quarantine`，再 `codesign --verify --deep --strict`；不通过则拒绝安装 |
| zip 恶意条目 | 解压前扫描：拒绝 `../`、绝对路径、反斜杠、多顶层 `.app` |

Windows 的 `extract` / PowerShell 脚本逻辑保持原样，只是迁到 `win/update.rs`；
`launch_install` 现在既接受 staging 目录也接受 `padada.exe` 路径，两种写法落到同一目录。

## 3. 分层落点

| 内容 | 位置 |
|---|---|
| 资产键、平台/架构选择、zip/dmg 判定 | `padada-core/src/update.rs` |
| 网络、SHA256、脚本生成、引号/回滚纯逻辑 | `padada-platform/src/portable/update.rs` |
| Windows 解包 + PowerShell 替换 | `padada-platform/src/win/update.rs` |
| macOS 解包/挂载 + bash 替换 | `padada-platform/src/macos/update.rs` |
| Linux/未支持平台降级 | `padada-platform/src/stub/update.rs` |
| 平台选择 | `padada-platform/src/assembly.rs`（唯一 `cfg`） |
| 下载/安装状态机 | `padada-app/src/app/update.rs` |
| 关于页更新入口/弹窗 | `padada-ui/src/settings_panel/about.rs`（平台无关） |

## 4. 发布脚本

`tools/release-macos.sh` 参数化生成 `macos-<arch>` 资产：

- 与 Windows 字段一致：`urls`、`sha256`、`size`；
- 默认 `--format zip`，也支持 `dmg`；
- **合并**已有 `updates/latest.json` 的 `assets`，不会覆盖 `windows-x64`；
- 调 `tools/sign_update.py` 重新签名；
- `--arch universal` 已可用：`macos-build.yml` 在 `macos-15-intel` 同 job 产出
  `padada-<version>-macos-universal.{zip,dmg}`，用 `--arch universal` 生成清单条目；
  `--arch arm64` 仍可本地手工构建后使用。

## 5. 测试

已覆盖（Windows 与 macOS 都编译/运行）：

| 测试 | 位置 |
|---|---|
| Windows 资产选择不变 | `core::update::tests::windows_selection_is_unchanged` |
| macOS 按架构选择 + universal 回退 | `core::update::tests::macos_assets_follow_arch_and_fall_back_to_universal` |
| 清单缺 macOS 资产明确报错 | `core::update::tests::missing_macos_asset_is_an_explicit_error` |
| zip/dmg 格式判定（含查询串） | `core::update::tests::asset_format_ignores_query_and_case` |
| 清单验签失败拒绝 | `core::update::tests::manifest_signature_accepts_good_rejects_tamper` |
| shell 单引号转义（空格/单引号/`$`/反引号） | `platform::portable::update::tests::sh_quote_handles_*` |
| 脚本内所有路径带引号 | `platform::portable::update::tests::install_script_quotes_every_path_with_spaces` |
| 回滚判定穷举 | `platform::portable::update::tests::rollback_logic_is_exhaustive` |
| 真实目录「替换失败恢复旧版」 | `platform::portable::update::tests::replace_failure_restores_old_bundle_even_with_spaces` |
| `.app` 反推与 translocation | `platform::portable::update::tests::app_bundle_is_found_from_exe_with_spaces` |
| macOS zip 条目校验（`../` 拒绝） | `platform::macos::update::tests::zip_traversal_is_rejected_before_ditto` |
| Windows zip 白名单（回归） | `platform::win::update::tests::zip_whitelist_rejects_traversal_and_extra_files` |

### 本地验证结果（Windows，2026-12-14）

```text
cargo check --workspace --all-targets   # 0 error / 0 warning
cargo test --workspace                  # 430 passed / 0 failed / 7 ignored
  padada-core     180 (+11 update)
  padada-platform  69 (+8 update-related; 7 ignored 为需要真机/设备的用例)
  padada-ui       118
  padada-app       47
  padada-render    11
  padada-shell      4
  export_golden     1
```

另：`cargo check -p padada-core --target x86_64-apple-darwin` 通过；
`padada-platform` 的 macOS 目标检查需要 Apple C 工具链，本机（Windows）无法完成，
由 CI 的 `macos-15-intel` 负责最终编译验证。

CI：`.github/workflows/macos-build.yml` 在 `macos-15-intel` 上执行
`cargo check --workspace --all-targets --locked` 与 `cargo test --workspace --locked`，
然后 `tools/package-macos.sh` 产出 zip/dmg。

## 6. 已知限制

- Apple Silicon 专用包仍未单独产出；universal 包已由 `macos-build.yml` 在
  `macos-15-intel` 同 job 用 `lipo` 合并产出，可直接用
  `tools/release-macos.sh --arch universal` 追加清单条目。
  `macos-arm64` 专用包可本地构建后用 `--arch arm64 --no-build` 追加。
- 自动更新只支持 `.app` 发行版；从 DMG 直接运行时需用户先拖入「应用程序」。
- 私有签名私钥仍必须离线保存，不进入仓库/CI。

> 注意：替换期间若断电或进程被强杀，下一次启动不会自动回滚；旧版备份在系统临时目录的 `padada-updates` 下，需要手动把备份的 `.app` 拷回原位置。
