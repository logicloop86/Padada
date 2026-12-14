# 平台能力登记表（PLATFORM_CAPABILITIES）

> 用途：**任何平台未实现/受限的能力，必须在这里登记**，禁止只写在对话或代码注释里。
> 与 `padada-platform/src/assembly.rs`、`capability_available()` 一起维护。
>
> 最后更新：2026-12-12（补 macOS 原生能力分支状态）
>
> **macOS 原生能力（2026-12-13，已移植到 feat/macos-native-port）**：表里标「🟡 已移植，待 Mac 真机冒烟」的 macOS 行，代码已在单独分支实现，
> 尚未合并到 `master`——`master` 上仍按最后一列降级。来源分支与提交：
> `feat/mac-global-hotkey`（148c385）、`feat/mac-menubar-tray`（9bba7a6）、
> `feat/mac-vision-ocr`（4e06a31）、`feat/mac-mic-record`（d4e03c8）、
> `feat/mac-mic-device`（13269a6）、`feat/mac-pin-all-spaces`（4833bd3）、
> `feat/mac-pin-dragout`（c67803f）；汇总验证分支 `test/macos-native-integration`（6987c3e）。
> 以上均已移植，待 Mac 真机冒烟、待 Mac 真机验收；合并后把对应格改为 ✅。

## 1. 总表

| 能力 | Windows 10 | Windows 11 | macOS | Linux（stub） | 未实现时的表现 |
|---|---|---|---|---|---|
| 多屏抓屏 | ✅ 默认 GDI（单屏 4K 66.7ms / 113MB）；`PADADA_FAST_CAPTURE=1` 走 DXGI 桌面复制（8.9ms / 162MB，失败回退 GDI） | ✅ 同上 | ✅ xcap（需屏幕录制授权；ScreenCaptureKit 未接） | ✅（xcap） | `Unsupported`，框选报抓屏失败 |
| 窗口枚举/吸附 | ✅ 原生 `EnumWindows`（z 序优先） | ✅ 同上 | ✅ xcap | ✅（xcap） | 窗口吸附不出现，拖拽框选仍可用 |
| 剪贴板图片/文本 | ✅ | ✅ | ✅ | ✅（arboard） | 复制/读取失败 toast |
| 全局快捷键 | ✅ | ✅ | 🟡 已移植（待 Mac 真机冒烟）：CGEventTap 已实现（`feat/mac-global-hotkey`），待 Mac 真机验收 | ❌ | 设置页可录制，但不触发；不弹错误（master 现状） |
| 双击修饰键触发 | ✅ | ✅ | 🟡 已移植（待 Mac 真机冒烟）：同一 CGEventTap 后端判双击修饰键（`feat/mac-global-hotkey`） | ❌ | 同上 |
| 提权前台下的全局按键 | 🟡 启动时请求提权启动独立热键辅助进程（主界面保持普通权限），`--tray` / 验收参数除外 | 🟡 同左 | ➖ 不适用（macOS 走辅助功能授权） | ➖ 不适用 | 未提权时，任务管理器等提权窗口在前台，Raw Input / `GetAsyncKeyState` 被 UIPI 归零；用户取消 UAC 后退回主进程内监听；界面不提供额外开关 |
| 开机自启 | ✅ HKCU Run | ✅ | 🟡 LaunchAgent 已接，未 Mac 真机验收 | ❌ | 开关可落盘；macOS 走 plist + launchctl |
| 托盘/菜单栏 | ✅ 通知区域 | ✅ | 🟡 已移植（待 Mac 真机冒烟）：NSStatusItem/NSMenu 已实现（`feat/mac-menubar-tray`），待 Mac 真机验收 | ❌ | 开关可落盘，不出现图标（master 现状） |
| 系统授权查询 | ➖ 不适用（返回 Unsupported） | ➖ 不适用（返回 Unsupported） | ✅ 辅助功能/录屏/麦克风 | ❌ 未接 Portal | mac 引导去系统设置；Win/Linux 按 Unsupported 处理，UI 不画状态徽章 |
| 字体定位（含字面索引） | ✅ | ✅ | ✅ | ✅ 候选路径 | 字体缺失退回 egui 内置字体 |
| 本机 OCR | ✅ 需系统语言包 | ✅ 需语言包 | 🟡 已移植（待 Mac 真机冒烟）：Vision `VNRecognizeTextRequest` 已实现（`feat/mac-vision-ocr`），待 Mac 真机验收 | ❌ | toast「当前系统不支持本机文字识别」（master 现状） |
| 在线翻译（OpenAI/DeepSeek/DeepL/DeepLX/自定义/Claude） | ✅ 需配置+网络 | ✅ | ✅ | ✅ | toast 网络/配置错误 |
| Apple 端侧翻译 | ❌ | ❌ | ❌ 未接 | ❌ | 跳过该提供商，选下一家已启用的 |
| 图床上传（自定义 HTTP/S3/R2/七牛/OSS/COS） | ✅ 需配置+网络 | ✅ | ✅ | ✅ | toast 网络/配置错误 |
| 区域录屏（原生 MP4） | 🟡 Windows Graphics Capture + Media Foundation，待实录 | 🟡 同 Windows 10 | ✅ macOS 15+，ScreenCaptureKit | ❌ | 录制格式可选直接保存 MP4 或录完选择保存位置 |
| 系统声音录制 | 🟡 WASAPI 回环 + AAC，框选回放待验收 | 🟡 同 Windows 10 | ✅ macOS 15+，AAC | ❌ | 能力不可用时禁用开关 |
| 麦克风录制 / GIF | 🟡 WASAPI 采集，可与系统声混音；GIF 未接 | 🟡 同 Windows 10 | 🟡 已移植（待 Mac 真机冒烟）：麦克风录制已实现（`feat/mac-mic-record`）；GIF 未接 | ❌ | macOS 麦克风控件禁用；录制只提供 MP4（master 现状） |
| 麦克风设备枚举 | ✅ winmm | ✅ | 🟡 CoreAudio 枚举；设备名→AVCaptureDevice uniqueID 映射在 `feat/mac-mic-device`（已移植，待 Mac 真机冒烟） | ❌ 空列表 | 下拉只有「系统默认」 |
| 贴图跨虚拟桌面 | ✅ 跟随当前桌面（公开 IVirtualDesktopManager） | ✅ 24H2+ 原生 pin；旧版跟随 | 🟡 已移植（待 Mac 真机冒烟）：`canJoinAllSpaces` 已实现（`feat/mac-pin-all-spaces`），待 Mac 真机验收 | ❌ | 静默降级：贴图仍置顶，但不跨桌面（master 现状） |
| 贴图拖出到其他应用 | ✅ Ctrl+拖动 PNG | ✅ Ctrl+拖动 PNG | 🟡 已移植（待 Mac 真机冒烟）：`NSPasteboardItem` + `beginDraggingSession` 已实现（`feat/mac-pin-dragout`），待 Mac 真机验收 | ❌ | 静默降级：只能复制/保存（master 现状） |
| 文件管理器定位 | ✅ explorer /select | ✅ | ✅ open -R | ✅ xdg-open（定位退化为打开目录） | toast |
| 本地时钟/时区 | ✅ | ✅ | ✅ | ✅（Unix） | 文件名时间退回默认值 |
| 单实例 | ✅ | ✅ | ✅ | ✅ | 锁不可用时允许多开并写日志 |
| 历史/设置落盘 | ✅ | ✅ | ✅ | ✅ | 读写失败只影响持久化，不崩 |

图例：✅ 已实现 / 🟡 部分实现，或「已移植，待 Mac 真机冒烟」= 代码已在分支实现、`master` 上仍降级 / ❌ 未实现 / ➖ 该平台没有这个概念。

## 2. 未实现 / 已移植，待 Mac 真机冒烟清单

### macOS

| 能力 | 状态 | 后续实现位置 | 备注 |
|---|---|---|---|
| 全局快捷键 | 🟡 已移植，待 Mac 真机冒烟 | `macos/hotkey.rs` + CGEventTap | `feat/mac-global-hotkey`（148c385）；需辅助功能授权，授权后重启进程；待 Mac 真机验收 |
| 双击修饰键 | 🟡 已移植，待 Mac 真机冒烟 | 同上 | 与全局快捷键同一套事件源（flagsChanged 判双击修饰键） |
| 开机自启 | ✅ | `macos/autostart.rs` + LaunchAgent | plist 路径用 `current_exe()`，不硬编码；未 Mac 真机验收 |
| 菜单栏图标 | 🟡 已移植，待 Mac 真机冒烟 | `macos/tray.rs` + NSStatusItem | `feat/mac-menubar-tray`（9bba7a6）；主线程首帧懒建，菜单与 Windows 共用 `TrayAction`；待 Mac 真机验收 |
| 本机 OCR | 🟡 已移植，待 Mac 真机冒烟 | `macos/ocr.rs` + Vision | `feat/mac-vision-ocr`（4e06a31）；`master` 上仍返回 `Unsupported` |
| 屏幕录制 | ✅ macOS 15+ | `macos/record.rs` + ScreenCaptureKit | MP4 和可选系统声音，旧系统返回 `Unsupported` |
| 麦克风录制 | 🟡 已移植，待 Mac 真机冒烟 | `macos/record.rs` + SCStream 麦克风轨 | `feat/mac-mic-record`（d4e03c8）；首次使用走 `request_microphone` 授权；待 Mac 真机验收 |
| 麦克风设备选择 | 🟡 已移植，待 Mac 真机冒烟 | `macos/record.rs` + CoreAudio/AVFoundation | `feat/mac-mic-device`（13269a6）；设备名→`AVCaptureDevice.uniqueID` 三级匹配，空串=系统默认 |
| 贴图跨桌面 | 🟡 已移植，待 Mac 真机冒烟 | `macos/window_pin.rs` + NSPanel `canJoinAllSpaces` | `feat/mac-pin-all-spaces`（4833bd3）；集合行为为 `CanJoinAllSpaces` + `Stationary` + `FullScreenAuxiliary`；待 Mac 真机验收 |
| 贴图拖出 | 🟡 已移植，待 Mac 真机冒烟 | `macos/pin_drag.rs` + `beginDraggingSession` | `feat/mac-pin-dragout`（c67803f）；`NSPasteboardItem` 装 `public.file-url`；待 Mac 真机验收 |
| Apple 端侧翻译 | ❌ | `portable/translate.rs` 增加 apple 分支 | 当前直接跳过（无 objc2 绑定） |

### Windows 7

Windows 7 **没有原生虚拟桌面**，不存在“所有桌面”这个概念，也没有可迁移的桌面 GUID；因此跨桌面贴图无法实现，不是缺一个 API 的问题。

- 本项目的平台基线是 Windows 10/11（见 AGENTS.md）；Windows 7 不在支持矩阵内。
- 应用依赖的 WinRT OCR、DWM 等能力在 Windows 7 上不可用；即使二进制能启动，也必然降级。
- Windows 7 上贴图只剩“置顶窗口”语义，没有桌面可跟随。

### Windows 10

| 能力 | 状态 | 说明 |
|---|---|---|
| 贴图跨虚拟桌面 | ✅ | 用公开 `IVirtualDesktopManager` 轮询前台窗口所在桌面，把贴图窗口迁移过去；约 400ms 跟随延迟，不是原生“同时显示在所有桌面” |
| 本机 OCR | ✅ 但需系统语言包 | 语言包缺失时返回失败并 toast |
| 屏幕录制 | 🟡 原生 MP4 | WGC 捕获、Media Foundation 编码，待交互桌面实录 |
| 系统声音 | 🟡 WASAPI 回环 | 默认播放设备采集成 AAC；框选回放待验收 |
| 麦克风 | 🟡 WASAPI 采集 | 默认可选指定设备，与系统声相加后写入同一条 AAC |

### Windows 11

| 能力 | 状态 | 说明 |
|---|---|---|
| 贴图跨虚拟桌面 | ✅ | 24H2+ 走原生 `IVirtualDesktopPinnedApps`；低于 24H2 自动退回 Windows 10 的跟随方案 |
| 本机 OCR | ✅ 但需系统语言包 | 语言包缺失时返回失败并 toast |
| 屏幕录制 | 🟡 原生 MP4 | WGC 捕获、Media Foundation 编码，待交互桌面实录 |
| 系统声音 | 🟡 WASAPI 回环 | 默认播放设备采集成 AAC；框选回放待验收 |
| 麦克风 | 🟡 WASAPI 采集 | 默认可选指定设备，与系统声相加后写入同一条 AAC |

### Linux（stub）

| 能力 | 状态 | 后续实现位置 | 备注 |
|---|---|---|---|
| 全局快捷键 | ❌ | 新建 `linux/hotkey.rs` | X11 可 XGrabKey；Wayland 无全局钩子 |
| 开机自启 | ❌ | 新建 `linux/autostart.rs` | 写 `~/.config/autostart/padada.desktop` |
| 托盘 | ❌ | 新建 `linux/tray.rs` | 需 StatusNotifier/AppIndicator |
| 本机 OCR | ❌ | `linux/ocr.rs` | 可接 tesseract/系统 OCR |
| 屏幕录制 | ❌ | `linux/record.rs` | 采集与编码接口待接 |
| 贴图跨桌面 | ❌ | `linux/window_pin.rs` | 取决于桌面环境 |
| 麦克风枚举 | ❌ | `linux/audio.rs` | ALSA `snd_device_name_hint` |
| 系统授权查询 | ❌ | `linux/permission.rs` | 未接 `org.freedesktop.portal.ScreenCast`；`StubPermission` 返回 Unsupported |
| 文件管理器定位 | 🟡 部分 | `linux/shell.rs` | `xdg-open` 可打开目录；“选中文件”退化为打开父目录 |
| 系统声音 | ❌ | — | 需 PipeWire 回环 |

## 3. 跨桌面贴图的两种实现（Windows）

同一个入口 `window_pin::set_window_pinned(title, pinned)`，内部按系统能力自动选择：

1. **原生 pin（Windows 11 24H2+）**
   - 走未公开的 `IVirtualDesktopPinnedApps::PinView`（Rust 封装 `winvd`）。
   - 窗口被系统标记为“所有桌面”，切换无延迟、无搬运、Task View 里也是所有桌面状态。
   - 缺点：未公开接口，Windows 大版本更新可能失效，需要升级 `winvd`。

2. **跟随当前桌面（Windows 10 / 旧版 Windows 11）**
   - 只用公开的 `IVirtualDesktopManager`：每 400ms 读前台窗口所在桌面，把贴图 `MoveWindowToDesktop` 搬过去。
   - 优点：接口公开、稳定，Windows 10/11 通用。
   - 缺点：不是原生“同时显示”，切换后有最多约 400ms 延迟；依赖前台窗口落到新桌面；某些窗口可能拒绝迁移；Task View 里仍只属于一个桌面。

**不建议把 Windows 11 也强制统一成跟随方案**：原生 pin 严格更好；统一成跟随等于主动降级。
如果确实需要统一行为（例如原生接口在某个 Windows 11 版本上失效），可设
`PADADA_FORCE_VD_FOLLOW=1` 强制走公开接口；代码只有一个入口，两种策略不会分叉。

## 4. 代码中的 Unsupported / 降级对照

| 返回点 | 平台 | 能力 | 行为 |
|---|---|---|---|
| `macos/autostart.rs` | macOS | 开机自启 | LaunchAgent plist + launchctl，`supported()=true`；未 Mac 真机验收 |
| `macos/hotkey.rs` | macOS | 全局快捷键/双击修饰键 | 已移植 CGEventTap（feat/mac-global-hotkey），待 Mac 真机冒烟 |
| `macos/tray.rs` | macOS | 菜单栏图标 | 已移植 NSStatusItem（feat/mac-menubar-tray），待 Mac 真机冒烟 |
| `macos/ocr.rs` | macOS | 本机 OCR | 已移植 Vision（feat/mac-vision-ocr），待 Mac 真机冒烟 |
| `macos/record.rs` | macOS | 原生 MP4、系统声音、麦克风 | `master` 上 macOS 15 以下或请求麦克风时返回 `Unsupported(Record)`；`feat/mac-mic-record` / `feat/mac-mic-device` 已实现麦克风与设备选择，已移植，待 Mac 真机冒烟 |
| `macos/window_pin.rs` | macOS | 跨桌面贴图 | 已移植 `canJoinAllSpaces`（feat/mac-pin-all-spaces），待 Mac 真机冒烟 |
| `stub/mod.rs` | Linux/兜底 | 开机自启 | `Unsupported(AutoStart)` |
| `stub/ocr.rs` | Linux/兜底 | 本机 OCR | `Unsupported(Ocr)` |
| `stub/permission.rs` | Linux/兜底 | 授权查询 | `PermissionState::Unsupported` |
| `stub/record.rs` | Linux/兜底 | 屏幕录制 | `Unsupported(Record)` |
| `stub/shell.rs` | Linux/兜底 | 文件管理器“选中” | `xdg-open` 打开父目录；定位能力降级 |
| `stub/tray.rs` | Linux/兜底 | 托盘 | `unsupported_tray()` |
| `stub/window_pin.rs` | Linux/兜底 | 跨桌面贴图 | `Unsupported(WindowPin)` |
| `stub/audio.rs` | Linux/兜底 | 麦克风枚举 | 返回空列表（不是 Unsupported） |
| `win/permission.rs` | Windows | 授权查询 | 按设计返回 `Unsupported`；UI 不画状态徽章（无「不适用」文字） |
| `win/window_pin.rs` | Windows 7 / 无虚拟桌面 | 跨桌面贴图 | `Unsupported(WindowPin)`；贴图仍置顶 |
| `win/pin_drag.rs` | Windows 10/11 | 贴图拖出 | 临时 PNG + Shell SHDoDragDrop；Ctrl+拖动 |
| `macos/pin_drag.rs` | macOS | 贴图拖出 | 已移植 `beginDraggingSession`（feat/mac-pin-dragout），待 Mac 真机冒烟 |
| `stub/pin_drag.rs` | Linux/兜底 | 贴图拖出 | `Unsupported(DragOut)` |
| `portable/translate.rs` | 全平台 | Apple 端侧翻译 | 未知提供商 → `Unsupported(Translate)` |
| `portable/upload.rs` | 全平台 | 未知图床 | 未知提供商 → `Unsupported(Upload)` |

## 5. 运行时降级约定

- 平台返回 `PlatformError::Unsupported(capability)` 时，UI 必须**置灰或提示**，不能弹错误框、不能 panic。
- 需要授权的平台（macOS 屏幕录制/辅助功能/麦克风）返回 `PermissionDenied`，UI 引导去系统设置，并提示授权后重启进程。
- 网络能力（翻译/图床）失败属于 `Failed`，用 toast 显示可读原因，不改变本地设置。
- 未实现的能力**不许**在 UI 上假装成功；开关可以落盘，但必须能在这里查到它没有生效。

## 6. 原生录制

Windows 10/11 使用 Windows Graphics Capture 和 Media Foundation 输出 H.264 MP4，画面包含鼠标光标。打开「录制系统音频」时，默认播放设备经 WASAPI 回环采集。打开「录制麦克风」时采集默认或指定的录音设备。两路都打开时按采样相加，再由 Media Foundation 编成一条 AAC。
macOS 15+ 使用 ScreenCaptureKit 输出 H.264 MP4，画面包含鼠标光标，可选 AAC 系统声音。录制、编码和保存均使用系统框架。
旧配置的 GIF 录制格式会迁移到「手动选择」，录制完成后选择 MP4 的保存位置。

## 7. 待接入的原生录制能力

- macOS 麦克风、长录音画同步以及两端 GIF 均待实现。
- Windows 10/11 真机验收与其他待办见 [功能清单](FEATURES.md#z-原生录制与声音)。

## 8. 维护规则

1. 新增/修改一个平台能力，先改本表，再改实现。
2. 任何 `Unsupported` 分支都必须出现在本表；CI/评审时按本表核对。
3. 能力从 ❌ 变 ✅ 时，同时更新对应平台文件与 `capability_available()`。
4. 本表只记录**平台能力**；界面/交互差异记在 `docs/FEATURES.md` 的「已知差异待修」。
