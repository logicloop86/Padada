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
| 开机自启 | ✅ HKCU Run | ✅ | 🟡 LaunchAgent 已接，未 Mac 真机验收 | ❌ | 开关可落盘；macOS 走 plist + launchctl |
| 托盘/菜单栏 | ✅ 通知区域 | ✅ | ❌ 未接 NSStatusItem | ❌ | 开关可落盘，不出现图标 |
| 系统授权查询 | ➖ 不适用（返回 Unsupported） | ➖ 不适用（返回 Unsupported） | ✅ 辅助功能/录屏/麦克风 | ❌ 未接 Portal | mac 引导去系统设置；Win/Linux 显示「不适用」 |
| 字体定位（含字面索引） | ✅ | ✅ | ✅ | ✅ 候选路径 | 字体缺失退回 egui 内置字体 |
| 本机 OCR | ✅ 需系统语言包 | ✅ 需语言包 | ❌ 未接 Vision | ❌ | toast「当前系统不支持本机文字识别」 |
| 在线翻译（OpenAI/DeepSeek/DeepL/DeepLX/自定义/Claude） | ✅ 需配置+网络 | ✅ | ✅ | ✅ | toast 网络/配置错误 |
| Apple 端侧翻译 | ❌ | ❌ | ❌ 未接 | ❌ | 跳过该提供商，选下一家已启用的 |
| 图床上传（自定义 HTTP/S3/R2/七牛/OSS/COS） | ✅ 需配置+网络 | ✅ | ✅ | ✅ | toast 网络/配置错误 |
| 屏幕录制（MP4/GIF、选区、麦克风） | ✅ 依赖 ffmpeg（自动查找/手动选择） | ✅ 依赖 ffmpeg（自动查找/手动选择） | ❌ 未接 AVFoundation | ❌ | 找不到 ffmpeg 时弹选择框；取消则 toast 指引 |
| 系统声音录制 | ❌ | ❌ | ❌ | ❌ | 开始录制时提示「系统声音暂不支持」 |
| 麦克风设备枚举 | ✅ winmm | ✅ | ✅ CoreAudio | ❌ 空列表 | 下拉只有「系统默认」 |
| 贴图跨虚拟桌面 | ✅ 跟随当前桌面（公开 IVirtualDesktopManager） | ✅ 24H2+ 原生 pin；旧版跟随 | ❌ 未接 canJoinAllSpaces | ❌ | 静默降级：贴图仍置顶，但不跨桌面 |
| 贴图拖出到其他应用 | ✅ Ctrl+拖动 PNG | ✅ Ctrl+拖动 PNG | ❌ 未接 NSDragging | ❌ | 静默降级：只能复制/保存 |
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
| 开机自启 | ✅ | `macos/autostart.rs` + LaunchAgent | plist 路径用 `current_exe()`，不硬编码；未 Mac 真机验收 |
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
| 屏幕录制 | ✅ 但依赖 ffmpeg | 自动查找 app 目录/数据目录/PATH；找不到时弹文件选择并保存路径 |
| 系统声音 | ❌ | 需要回环/虚拟声卡 |

### Windows 11

| 能力 | 状态 | 说明 |
|---|---|---|
| 贴图跨虚拟桌面 | ✅ | 24H2+ 走原生 `IVirtualDesktopPinnedApps`；低于 24H2 自动退回 Windows 10 的跟随方案 |
| 本机 OCR | ✅ 但需系统语言包 | 语言包缺失时返回失败并 toast |
| 屏幕录制 | ✅ 但依赖 ffmpeg | 自动查找 app 目录/数据目录/PATH；找不到时弹文件选择并保存路径 |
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
| 系统授权查询 | ❌ | `linux/permission.rs` | 未接 `org.freedesktop.portal.ScreenCast`；`StubPermission` 返回 Unsupported |
| 文件管理器定位 | ⚠️ 部分 | `linux/shell.rs` | `xdg-open` 可打开目录；“选中文件”退化为打开父目录 |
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
| `macos/hotkey.rs` | macOS | 全局快捷键/双击修饰键 | `supported()=false`，返回关闭的服务（不抢键、不报错） |
| `macos/tray.rs` | macOS | 菜单栏图标 | `unsupported_tray()` |
| `macos/ocr.rs` | macOS | 本机 OCR | `Unsupported(Ocr)` |
| `macos/record.rs` | macOS | 屏幕录制 | `Unsupported(Record)` |
| `macos/window_pin.rs` | macOS | 跨桌面贴图 | `Unsupported(WindowPin)` |
| `stub/mod.rs` | Linux/兜底 | 开机自启 | `Unsupported(AutoStart)` |
| `stub/ocr.rs` | Linux/兜底 | 本机 OCR | `Unsupported(Ocr)` |
| `stub/permission.rs` | Linux/兜底 | 授权查询 | `PermissionState::Unsupported` |
| `stub/record.rs` | Linux/兜底 | 屏幕录制 | `Unsupported(Record)` |
| `stub/shell.rs` | Linux/兜底 | 文件管理器“选中” | `xdg-open` 打开父目录；定位能力降级 |
| `stub/tray.rs` | Linux/兜底 | 托盘 | `unsupported_tray()` |
| `stub/window_pin.rs` | Linux/兜底 | 跨桌面贴图 | `Unsupported(WindowPin)` |
| `stub/audio.rs` | Linux/兜底 | 麦克风枚举 | 返回空列表（不是 Unsupported） |
| `win/permission.rs` | Windows | 授权查询 | 按设计返回 `Unsupported`；UI 显示「不适用」 |
| `win/window_pin.rs` | Windows 7 / 无虚拟桌面 | 跨桌面贴图 | `Unsupported(WindowPin)`；贴图仍置顶 |
| `win/pin_drag.rs` | Windows 10/11 | 贴图拖出 | 临时 PNG + Shell SHDoDragDrop；Ctrl+拖动 |
| `macos/pin_drag.rs` | macOS | 贴图拖出 | `Unsupported(DragOut)` |
| `stub/pin_drag.rs` | Linux/兜底 | 贴图拖出 | `Unsupported(DragOut)` |
| `portable/translate.rs` | 全平台 | Apple 端侧翻译 | 未知提供商 → `Unsupported(Translate)` |
| `portable/upload.rs` | 全平台 | 未知图床 | 未知提供商 → `Unsupported(Upload)` |

## 5. 运行时降级约定

- 平台返回 `PlatformError::Unsupported(capability)` 时，UI 必须**置灰或提示**，不能弹错误框、不能 panic。
- 需要授权的平台（macOS 屏幕录制/辅助功能/麦克风）返回 `PermissionDenied`，UI 引导去系统设置，并提示授权后重启进程。
- 网络能力（翻译/图床）失败属于 `Failed`，用 toast 显示可读原因，不改变本地设置。
- 未实现的能力**不许**在 UI 上假装成功；开关可以落盘，但必须能在这里查到它没有生效。

## 6. 外部依赖：FFmpeg

录屏不是自研编码器，调用 ffmpeg 的 gdigrab/libx264 出 MP4，再按需转 GIF。因此 ffmpeg 是**运行期外部依赖**，按以下顺序解析：

1. 设置里的 `ffmpeg_path`（用户手动选择过）；
2. 环境变量 `PADADA_FFMPEG`；
3. `padada.exe` 同目录的 `ffmpeg.exe` / `ffmpeg`；
4. `%LOCALAPPDATA%\padada\bin\ffmpeg.exe`；
5. `PATH` 里的 `ffmpeg.exe` / `ffmpeg`；
6. `C:\ffmpeg\bin\ffmpeg.exe`。

找不到时：

- 点击录制会弹文件选择框，选中的路径写入 `settings.ffmpeg_path`，下次直接用；
- 取消选择则 toast「未找到 ffmpeg：请安装并加入 PATH，或把 ffmpeg.exe 放到程序目录」；
- 最终启动失败会返回可读错误，不会崩溃、不会留下半截录制。

分发建议（按推荐度）：

1. **随包放**：把 `ffmpeg.exe` 放到 `padada.exe` 同目录，零配置、最稳；注意 ffmpeg 的 LGPL/GPL 许可与体积（~80–120MB）。
2. **安装到数据目录**：放到 `%LOCALAPPDATA%\padada\bin\ffmpeg.exe`。
3. **PATH**：用户自行安装，适合开发机。
4. **环境变量**：`PADADA_FFMPEG=D:\tools\ffmpeg.exe`，适合绿色版/多版本。

不做“静默自动下载”：体积大、许可与供应链风险高，且不同 Windows 版本要选不同构建。以后若做，必须带 HTTPS、签名/哈希校验、断点续传与用户确认。

长期替代：用 Windows Graphics Capture + Media Foundation 自研录制，可去掉 ffmpeg 依赖；当前未实现，按「未实现能力」登记，不作为短期方案。

## 7. 后续大项：Windows 原生录制（用户指定最后做）

状态：⬜ 未开始。当前先用 ffmpeg 路径，功能可用；本项是**最后阶段**的替代实现。

目标：不依赖外部 ffmpeg，用 Windows 原生栈完成 MP4/GIF 录制，并补上系统声音。

技术方案：

| 环节 | Windows 10/11 | Windows 7 |
|---|---|---|
| 屏幕采集 | Windows Graphics Capture（WGC） | 无 WGC；DXGI Desktop Duplication（Win8+）或 GDI |
| 视频编码/封装 | Media Foundation Sink Writer（H.264/AAC） | Media Foundation 可用，实现更复杂 |
| 系统声音 | WASAPI Loopback | WASAPI Loopback |
| 麦克风 | WASAPI Capture | WASAPI Capture |
| GIF | WIC/自写编码器 | 同上 |

范围与验收：

1. 选区/整屏录制，MP4 H.264；GIF 由同一份帧导出；
2. 系统声音 + 麦克风混音，音画同步在 ±100ms 内；
3. 暂停/恢复、真实时长、停止后落盘；
4. Windows 10/11 真机跑通；Windows 7 若实现 DXGI/GDI 路径需单独验证，否则明确标为不支持；
5. ffmpeg 保留为 fallback（设置或自动），原生失败时仍能录；
6. 性能：1080p30 录制时 UI 帧率不低于 30fps，CPU 占用不高于 ffmpeg 路径的 1.5 倍。

优先级：低（用户 2026-12-07 明确要求记录，放到最后做）。当前 ffmpeg 方案已能交付 MP4/GIF/选区/麦克风。

## 8. 维护规则

1. 新增/修改一个平台能力，先改本表，再改实现。
2. 任何 `Unsupported` 分支都必须出现在本表；CI/评审时按本表核对。
3. 能力从 ❌ 变 ✅ 时，同时更新对应平台文件与 `capability_available()`。
4. 本表只记录**平台能力**；界面/交互差异记在 `docs/FEATURES.md` 的「已知差异待修」。
