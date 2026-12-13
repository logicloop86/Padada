# 拍嗒 padada 0.2.0（Windows x64 / macOS Intel）

0.2.0 引入两个面向真实业务的入口，并完成 UI 人体工学与 macOS 原生版、自动更新链路。

## 下载

- Windows 10/11 x64：`padada-0.2.0-win64.zip`（7.2 MB）解压后运行 `padada.exe`。
- macOS 13+ Intel：`padada-0.2.0-macos-x86_64.zip` 或 `.dmg`；Apple Silicon
  可通过 Rosetta 运行 x86_64 包（原生 arm64/Universal 尚未发布）。

## 新功能

### 跨境运营 / 电商客服入口

- 托盘新增「跨境运营 ▸」「电商客服 ▸」级联子菜单：
  截图即译、竞品并排对比、网页长截图、提取外文 OCR；凭证截图、步骤图说明、
  聊天/订单竖拼、截后直传图床。
- 并排拼接（A|B）与 2×2 拼图，复用多选图片入口并带 A/B 角标。
- 一键敏感打码：本机 OCR 词框 + 手机号/订单号/身份证正则，一次 Ctrl+Z 撤销全部；
  失败保留手动马赛克。
- 店铺水印：文字/图片、四角/居中、透明度、边距；编辑器预览与复制/导出同一份。
- 历史最近 2–4 张勾选直拼；历史批量导出（目录/后缀/格式）。
- 截图即译右侧 8pt 双语浮窗；Enter 复制译文、P 钉图、A|B 并排；
  翻译结果可贴回画布并撤销，支持原文/译文对照。
- 凭证截图默认 12px 马赛克 + 右下角“仅用于客服核验”时间戳水印；
  样式条提供「自动打码敏感项」「凭证水印」胶囊。

### UI 人体工学

- Toast 13pt/20 行高、真实字形测宽、最大 420pt、1/2/3 行高 44/64/84、超长省略；
  存活期间换文案会动态调整视口。
- 设置行 44/64、按钮 32、卡内 16、模块 16；对话框/更新弹窗 24 内边距与遮罩。
- 侧栏 36/快捷键块 44/工具格 32/历史 64；翻译页卡片 16 间距与 32 输入框；
  快捷键冲突告警条统一 16×12 内边距。
- CJK 行高/对齐统一，深浅两套主题同步。

### macOS 原生版与自动更新

- macOS 原生构建（Intel x86_64，需 macOS 13+）：截图、标注、OCR、翻译、
  录制、钉图、NSStatusItem 托盘等共享核心能力。
- 新增 macOS 自动更新：签名清单新增 `macos-x86_64` asset，按平台/架构选择；
  下载→SHA256→zip/dmg 解包→退出后脚本备份旧 .app→替换→重启，
  失败自动回滚；处理路径空格、/Applications 权限、App Translocation 与 quarantine。
- 自动更新仍使用 ed25519 签名清单；未签名/校验失败一律拒绝。
- `tools/release.ps1` 可一次生成 `windows-x64` + `macos-x86_64` 两个 asset 的清单；
  `tools/release-macos.sh` 可合并/重签 macOS 条目。

## 系统要求

- Windows 10/11 x64；无需 VC++ 运行库，数据目录 `%LOCALAPPDATA%\padada`。
- macOS 13+ Intel；Apple Silicon 需 Rosetta 2 运行当前 x86_64 包。
- 构建 macOS 包需要 Xcode Command Line Tools。

## 已知限制

- Windows 包未签名，首次运行可能出现 SmartScreen 提示。
- macOS 包为 ad-hoc 签名，公开分发前仍需 Developer ID + notarytool。
- macOS 当前只有 x86_64 产物；universal（x86_64 + arm64）已在本分支接入 CI，
  下一版发布起提供，详见文末「macOS Universal 构建」。
- 自动更新替换期间若断电/被强杀，不会自动恢复；需从临时目录的备份手动恢复旧 .app。
- 托盘图标可能被 Windows 收进「^」溢出区，可拖出固定。

## 校验

- Windows `padada-0.2.0-win64.zip`：
  `E479BD530D25206FE88D8CE6C9384ECD3AA93C4322153ECBE764A2DA66C9757B`
  （7,182,563 bytes）
- macOS `padada-0.2.0-macos-x86_64.dmg`：
  `F11856254874EDB6376558566825B6880300EF4C716C1EC10121F87B75B99927`
  （6,977,115 bytes）
- macOS `padada-0.2.0-macos-x86_64.zip`：
  `09C2EB78407E9D435D4AA93FDF231C0D1CAECB14E21B7CD5D04B5889783A9259`
  （6,343,793 bytes）
- 更新清单 `updates/latest.json` 为 ed25519 签名；客户端拒绝未签名/校验失败。

## macOS Universal 构建（0.2.0 之后）

0.2.0 已发布包仍为 Intel x86_64。本分支起，`macos-build.yml` 在
`macos-15-intel` 的同一个 job 内产出两套产物：

- `padada-<version>-macos-x86_64.dmg` / `.zip`（保持原有 Intel 包）；
- `padada-<version>-macos-universal.dmg` / `.zip`：`x86_64-apple-darwin` 与
  `aarch64-apple-darwin` 分别编译后由 `lipo -create` 合并；
  CI 用 `lipo -info` 断言二进制同时含 `x86_64` 与 `arm64`。

配套变化：

- 本地可用 `bash tools/package-macos.sh universal`（或
  `PADADA_ARCH=universal`、`--arch universal`）打包；`--dry-run` 只打印计划，
  可在非 macOS 上校验命名与命令。
- 更新清单新增 `macos-universal` 资产键；客户端按架构先找
  `macos-arm64` / `macos-x86_64`，缺失时回退 universal。
  `tools/release.ps1` 新增 `-MacArch universal`，`tools/release-macos.sh`
  可用 `--arch universal`。
- 产物命名固定为 `padada-<version>-macos-<arch>.*`；Info.plist 不随架构变化。
- 签名与公证方案见 `docs/MACOS-SIGNING.md`。当前产物仍是 ad-hoc 签名，
  Developer ID + notarytool 公证尚未接入，公开分发前必须补齐。
- `tools/tests/test-package-macos.sh` 提供静态/干跑断言，Windows 本机也可运行；
  实际 arm64 交叉编译与 lipo 合并以 macOS CI 日志为准。
