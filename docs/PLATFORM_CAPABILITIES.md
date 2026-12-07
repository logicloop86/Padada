# 平台能力登记表（PLATFORM_CAPABILITIES）

> 用途：**任何平台未实现/受限的能力，必须在这里登记**，禁止只写在对话或代码注释里。
> 与 `padada-platform/src/assembly.rs`、`capability_available()` 一起维护。
>
> 最后更新：2026-12-07

## 1. 总表

| 能力 | Windows 10 | Windows 11 | macOS | Linux（stub） | 未实现时的表现 |
|---|---|---|---|---|---|
| 多屏抓屏 | ✅ | ✅ | ✅（需屏幕录制授权） | ✅（xcap） | `Unsupported`，框选报抓屏失败 |
| 窗口枚举/吸附 | ✅ | ✅ | ✅ | ✅（xcap） | 窗口吸附不出现，拖拽框选仍可用 |
| 剪贴板图片/文本 | ✅ | ✅ | ✅ | ✅（arboard） | 复制/读取失败 toast |
| 全局快捷键 | ✅ | ✅ | ❌ 未接 CGEventTap | ❌ | 设置页可录制，但不触发；不弹错误 |
| 双击修饰键触发 | ✅ | ✅ | ❌ | ❌ | 同上 |
| 开机自启 | ✅ HKCU Run | ✅ | ❌ 未接 LaunchAgent | ❌ | 开关可落盘，不生效；不弹错误 |
| 托盘/菜单栏 | ✅ 通知区域 | ✅ | ❌ 未接 NSStatusItem | ❌ | 开关可落盘，不出现图标 |
| 系统授权查询 | ➖ 不需要 | ➖ | ✅ 辅助功能/录屏/麦克风 | ➖ | mac 引导去系统设置 |
| 字体定位（含字面索引） | ✅ | ✅ | ✅ | ✅ 候选路径 | 字体缺失退回 egui 内置字体 |
| 本机 OCR | ✅ 需系统语言包 | ✅ 需语言包 | ❌ 未接 Vision | ❌ | toast「当前系统不支持本机文字识别」 |
| 在线翻译（OpenAI/DeepSeek/DeepL/DeepLX/自定义/Claude） | ✅ 需配置+网络 | ✅ | ✅ | ✅ | toast 网络/配置错误 |
| Apple 端侧翻译 | ❌ | ❌ | ❌ 未接 | ❌ | 跳过该提供商，选下一家已启用的 |
| 图床上传（自定义 HTTP/S3/R2/七牛/OSS/COS） | ✅ 需配置+网络 | ✅ | ✅ | ✅ | toast 网络/配置错误 |
| 屏幕录制（MP4/GIF、选区、麦克风） | ✅ 依赖 ffmpeg | ✅ 依赖 ffmpeg | ❌ 未接 AVFoundation | ❌ | toast「当前系统不支持屏幕录制」/启动 ffmpeg 失败 |
| 系统声音录制 | ❌ | ❌ | ❌ | ❌ | 开始录制时提示「系统声音暂不支持」 |
| 麦克风设备枚举 | ✅ winmm | ✅ | ✅ CoreAudio | ❌ 空列表 | 下拉只有「系统默认」 |
| 贴图跨虚拟桌面 | ✅ 跟随当前桌面（公开 IVirtualDesktopManager） | ✅ 24H2+ 原生 pin；旧版跟随 | ❌ 未接 canJoinAllSpaces | ❌ | 静默降级：贴图仍置顶，但不跨桌面 |
| 文件管理器定位 | ✅ explorer /select | ✅ | ✅ open -R | ✅ xdg-open（定位退化为打开目录） | toast |
| 本地时钟/时区 | ✅ | ✅ | ✅ | ✅（Unix） | 文件名时间退回默认值 |
| 单实例 | ✅ | ✅ | ✅ | ✅ | 锁不可用时允许多开并写日志 |
| 历史/设置落盘 | ✅ | ✅ | ✅ | ✅ | 读写失败只影响持久化，不崩 |

图例：✅ 已实现 / ❌ 未实现 / ➖ 该平台没有这个概念。

## 2. 各平台未实现清单

### macOS

| 能力 | 状态 | 后续实现位置 | 备注 |
|---|---|---|---|
| 全局快捷键 | ❌ | `macos/hotkey.rs` + CGEventTap | 需辅助功能授权，授权后重启进程 |
| 双击修饰键 | ❌ | 同上 | 与全局快捷键同一套事件源 |
| 开机自启 | ❌ | `macos/autostart.rs` + LaunchAgent | plist 路径用 `current_exe()`，不硬编码 |
| 菜单栏图标 | ❌ | `macos/tray.rs` + NSStatusItem | 设置开关目前只落盘 |
| 本机 OCR | ❌ | `macos/ocr.rs` + Vision | 返回 `Unsupported` |
| 屏幕录制 | ❌ | `macos/record.rs` + AVFoundation | 返回 `Unsupported` |
| 贴图跨桌面 | ❌ | `macos/window_pin.rs` + NSPanel `canJoinAllSpaces` | 返回 `Unsupported` |
| Apple 端侧翻译 | ❌ | `portable/translate.rs` 增加 apple 分支 | 当前直接跳过 |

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
| 屏幕录制 | ✅ 但依赖 ffmpeg | ffmpeg 不在 PATH 时启动失败 |
| 系统声音 | ❌ | 需要回环/虚拟声卡 |

### Linux（stub）

| 能力 | 状态 | 后续实现位置 | 备注 |
|---|---|---|---|
| 全局快捷键 | ❌ | 新建 `linux/hotkey.rs` | X11 可 XGrabKey；Wayland 无全局钩子 |
| 开机自启 | ❌ | 新建 `linux/autostart.rs` | 写 `~/.config/autostart/padada.desktop` |
| 托盘 | ❌ | 新建 `linux/tray.rs` | 需 StatusNotifier/AppIndicator |
| 本机 OCR | ❌ | `linux/ocr.rs` | 可接 tesseract/系统 OCR |
| 屏幕录制 | ❌ | `linux/record.rs` | 可接 ffmpeg x11grab/pipewire |
| 贴图跨桌面 | ❌ | `linux/window_pin.rs` | 取决于桌面环境 |
| 麦克风枚举 | ❌ | `linux/audio.rs` | ALSA `snd_device_name_hint` |
| 系统声音 | ❌ | — | 需 PipeWire 回环 |

## 3. 运行时降级约定

- 平台返回 `PlatformError::Unsupported(capability)` 时，UI 必须**置灰或提示**，不能弹错误框、不能 panic。
- 需要授权的平台（macOS 屏幕录制/辅助功能/麦克风）返回 `PermissionDenied`，UI 引导去系统设置，并提示授权后重启进程。
- 网络能力（翻译/图床）失败属于 `Failed`，用 toast 显示可读原因，不改变本地设置。
- 未实现的能力**不许**在 UI 上假装成功；开关可以落盘，但必须能在这里查到它没有生效。

## 4. 维护规则

1. 新增/修改一个平台能力，先改本表，再改实现。
2. 任何 `Unsupported` 分支都必须出现在本表；CI/评审时按本表核对。
3. 能力从 ❌ 变 ✅ 时，同时更新对应平台文件与 `capability_available()`。
4. 本表只记录**平台能力**；界面/交互差异记在 `docs/FEATURES.md` 的「已知差异待修」。
