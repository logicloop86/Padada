//! 装配点：全仓库唯一按平台选择实现的地方。
//!
//! # 纪律
//!
//! `#[cfg(target_os = ...)]` 在整个项目中**只允许出现在本文件**。
//! 上层（`app` / `ui`）永远通过本文件导出的自由函数访问系统能力，
//! 不知道自己在哪个系统上。
//!
//! # 为什么组装语句只写一次
//!
//! 三个平台各写一遍 `Backend { ... }` 就是重复代码——日后加一个字段
//! 要改三处，必然漏。这里让「可直接复用的三大件」固定写在一次组装里，
//! 平台相关部分只挑三个值，靠元组注入。

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::OnceLock;

use padada_core::Rect;
use image::RgbaImage;

use crate::api::{
    AudioBackend,
    monitor_at, window_at, AutoStartBackend, BoundsUnit, Capability, ClipboardBackend, FontsBackend,
    ClockBackend, HotkeyBackend, HotkeyService, MonitorInfo, OcrBackend, PathsBackend, PermissionBackend, PermissionKind,
    PermissionState, PlatformError, PointerBackend, RecordRequest, RecorderBackend, ScreenBackend,
    ShellBackend, Snapshot, TranslateBackend, TranslateRequest, UploadBackend, UploadRequest,
    WindowBackend, WindowInfo, WindowPinBackend, DragBackend, InputBackend, ElevationBackend,
};
use crate::portable::{PortableClipboard, PortableTranslate, PortableUpload};
// Windows 上屏幕采集与窗口枚举都换成了原生实现，这两份 portable 只服务
// macOS / Linux；因此按平台条件引入，避免 Windows 构建里的 unused 警告。
#[cfg(not(windows))]
use crate::portable::{PortableScreen, PortableWindow};
// 提权只对 Windows 有真实实现；macOS / Linux 的占位也按平台条件引入，
// 避免 Windows 构建里出现 unused import 警告。
#[cfg(not(windows))]
use crate::api::UnsupportedElevation;

/// 平台能力集合。字段顺序与「复用程度」一致：前三项两端共用。
struct Backend {
    // ---- 跨平台复用（portable/）----
    screen: Box<dyn ScreenBackend>,
    window: Box<dyn WindowBackend>,
    clipboard: Box<dyn ClipboardBackend>,
    // ---- 平台强绑定（win/ 或 macos/ 或 stub/）----
    hotkey: Box<dyn HotkeyBackend>,
    autostart: Box<dyn AutoStartBackend>,
    paths: Box<dyn PathsBackend>,
    fonts: Box<dyn FontsBackend>,
    permission: Box<dyn PermissionBackend>,
    elevation: Box<dyn ElevationBackend>,
    clock: Box<dyn ClockBackend>,
    audio: Box<dyn AudioBackend>,
    pointer: Box<dyn PointerBackend>,
    shell: Box<dyn ShellBackend>,
    ocr: Box<dyn OcrBackend>,
    translate: Box<dyn TranslateBackend>,
    upload: Box<dyn UploadBackend>,
    recorder: Box<dyn RecorderBackend>,
    window_pin: Box<dyn WindowPinBackend>,
    drag: Box<dyn DragBackend>,
    input: Box<dyn InputBackend>,
}

/// 全进程唯一的后端实例。
fn backend() -> &'static Backend {
    static BACKEND: OnceLock<Backend> = OnceLock::new();
    BACKEND.get_or_init(assemble)
}

/// 组装后端。
///
/// 唯一允许出现平台判断的地方。新增平台 = 新增一个目录 + 这里改一行。
fn assemble() -> Backend {
    #[cfg(windows)]
    let (hotkey, autostart, paths, fonts, permission, elevation, clock, pointer, audio, shell, ocr, recorder) = (
        Box::new(crate::win::WinHotkey) as Box<dyn HotkeyBackend>,
        Box::new(crate::win::WinAutoStart) as Box<dyn AutoStartBackend>,
        Box::new(crate::win::WinPaths) as Box<dyn PathsBackend>,
        Box::new(crate::win::WinFonts) as Box<dyn FontsBackend>,
        Box::new(crate::win::WinPermission) as Box<dyn PermissionBackend>,
        Box::new(crate::win::WinElevation) as Box<dyn ElevationBackend>,
        Box::new(crate::win::WinClock) as Box<dyn ClockBackend>,
        Box::new(crate::win::WinPointer) as Box<dyn PointerBackend>,
        Box::new(crate::win::WinAudio) as Box<dyn AudioBackend>,
        Box::new(crate::win::WinShell) as Box<dyn ShellBackend>,
        Box::new(crate::win::WinOcr) as Box<dyn OcrBackend>,
        Box::new(crate::win::WinRecorder) as Box<dyn RecorderBackend>,
    );
    #[cfg(windows)]
    let input = Box::new(crate::win::WinInput) as Box<dyn InputBackend>;
    #[cfg(windows)]
    let window_pin = Box::new(crate::win::WinWindowPin) as Box<dyn WindowPinBackend>;
    #[cfg(windows)]
    let drag = Box::new(crate::win::WinDrag) as Box<dyn DragBackend>;

    #[cfg(target_os = "macos")]
    let (hotkey, autostart, paths, fonts, permission, elevation, clock, pointer, audio, shell, ocr, recorder) = (
        Box::new(crate::macos::MacHotkey) as Box<dyn HotkeyBackend>,
        Box::new(crate::macos::MacAutoStart) as Box<dyn AutoStartBackend>,
        Box::new(crate::macos::MacPaths) as Box<dyn PathsBackend>,
        Box::new(crate::macos::MacFonts) as Box<dyn FontsBackend>,
        Box::new(crate::macos::MacPermission) as Box<dyn PermissionBackend>,
        Box::new(UnsupportedElevation) as Box<dyn ElevationBackend>,
        Box::new(crate::macos::MacClock) as Box<dyn ClockBackend>,
        Box::new(crate::macos::MacPointer) as Box<dyn PointerBackend>,
        Box::new(crate::macos::MacAudio) as Box<dyn AudioBackend>,
        Box::new(crate::macos::MacShell) as Box<dyn ShellBackend>,
        Box::new(crate::macos::MacOcr) as Box<dyn OcrBackend>,
        Box::new(crate::macos::MacRecorder) as Box<dyn RecorderBackend>,
    );
    #[cfg(target_os = "macos")]
    let input = Box::new(crate::api::UnsupportedInput) as Box<dyn InputBackend>;
    #[cfg(target_os = "macos")]
    let window_pin = Box::new(crate::macos::MacWindowPin) as Box<dyn WindowPinBackend>;
    #[cfg(target_os = "macos")]
    let drag = Box::new(crate::macos::MacDrag) as Box<dyn DragBackend>;

    #[cfg(not(any(windows, target_os = "macos")))]
    let (hotkey, autostart, paths, fonts, permission, elevation, clock, pointer, audio, shell, ocr, recorder) = (
        Box::new(crate::stub::StubHotkey) as Box<dyn HotkeyBackend>,
        Box::new(crate::stub::StubAutoStart) as Box<dyn AutoStartBackend>,
        Box::new(crate::stub::StubPaths) as Box<dyn PathsBackend>,
        Box::new(crate::stub::StubFonts) as Box<dyn FontsBackend>,
        Box::new(crate::stub::StubPermission) as Box<dyn PermissionBackend>,
        Box::new(UnsupportedElevation) as Box<dyn ElevationBackend>,
        Box::new(crate::stub::StubClock) as Box<dyn ClockBackend>,
        Box::new(crate::stub::StubPointer) as Box<dyn PointerBackend>,
        Box::new(crate::stub::StubAudio) as Box<dyn AudioBackend>,
        Box::new(crate::stub::StubShell) as Box<dyn ShellBackend>,
        Box::new(crate::stub::StubOcr) as Box<dyn OcrBackend>,
        Box::new(crate::stub::StubRecorder) as Box<dyn RecorderBackend>,
    );
    #[cfg(not(any(windows, target_os = "macos")))]
    let input = Box::new(UnsupportedInput) as Box<dyn InputBackend>;
    #[cfg(not(any(windows, target_os = "macos")))]
    let window_pin = Box::new(crate::stub::StubWindowPin) as Box<dyn WindowPinBackend>;
    #[cfg(not(any(windows, target_os = "macos")))]
    let drag = Box::new(crate::stub::StubDrag) as Box<dyn DragBackend>;

    Backend {
        screen: screen_backend(),
        window: window_backend(),
        clipboard: Box::new(PortableClipboard),
        hotkey,
        autostart,
        paths,
        fonts,
        permission,
        elevation,
        clock,
        pointer,
        audio,
        shell,
        ocr,
        translate: Box::new(PortableTranslate),
        upload: Box::new(PortableUpload),
        recorder,
        window_pin,
        drag,
        input,
    }
}

/// 屏幕采集后端。
///
/// Windows 走 DXGI 桌面复制（本机 3072×1920 实测 66.7ms → 个位数毫秒），
/// 复制不可用时由 `win::screen` 自己回退 GDI；macOS / Linux 继续 xcap。
fn screen_backend() -> Box<dyn ScreenBackend> {
    #[cfg(windows)]
    {
        Box::new(crate::win::WinScreen::new(screen_bounds_unit()))
    }
    #[cfg(not(windows))]
    {
        Box::new(PortableScreen::new(screen_bounds_unit()))
    }
}

/// 顶层窗口枚举后端。
///
/// Windows 必须用原生 `EnumWindows`：xcap 在这台机器上枚举不到 Chrome、
/// 资源管理器与系统设置，悬停吸附等于没有。macOS（以及预留的 Linux）
/// 继续用 `portable::window`，那份 xcap 实现是好的。
fn window_backend() -> Box<dyn WindowBackend> {
    #[cfg(windows)]
    {
        Box::new(crate::win::WinWindow)
    }
    #[cfg(not(windows))]
    {
        Box::new(PortableWindow)
    }
}

/// 屏幕后端原生给出的显示器矩形是什么单位。
///
/// | 平台 | 原生来源 | 单位 |
/// |---|---|---|
/// | macOS | `CGDisplayBounds` | **逻辑点** |
/// | Windows | `DEVMODE.dmPelsWidth` | **物理像素** |
/// | Linux | X11/Wayland 逻辑尺寸 | 逻辑点 |
///
/// 这一行是整个坐标体系的地基。写错的后果不是"差几个像素"，而是
/// 虚拟桌面 3360×1080 被上层再除一次、框选窗口只盖住半屏。
/// 新增平台时**必须**在这里显式声明，不许靠默认值蒙。
fn screen_bounds_unit() -> BoundsUnit {
    #[cfg(windows)]
    {
        BoundsUnit::Pixels
    }
    #[cfg(not(windows))]
    {
        BoundsUnit::Points
    }
}

/// 窗口控制按钮（关闭圆点 / 关闭钮）在标题栏的哪一侧。
///
/// macOS 的窗口控制惯例在左侧，Windows 在右侧；界面层按这个布尔值摆放，
/// 自己不写平台判断（铁律五）。
pub fn window_controls_on_left() -> bool {
    cfg!(target_os = "macos")
}

// ===================== 文字识别 =====================

pub fn ocr_supported() -> bool {
    backend().ocr.supported()
}

/// 识别文字。调用方必须放到后台线程：这是同步阻塞的。
pub fn recognize_text(img: &image::RgbaImage) -> Result<String, PlatformError> {
    backend().ocr.recognize(img)
}

/// 识别并返回逐行包围盒（自动打码用）。同样必须放后台线程。
pub fn recognize_lines(img: &image::RgbaImage) -> Result<Vec<crate::api::OcrLine>, PlatformError> {
    backend().ocr.recognize_lines(img)
}

/// 在线翻译。同步阻塞，调用方必须放到后台线程。
pub fn translate_text(req: &TranslateRequest) -> Result<String, PlatformError> {
    backend().translate.translate(req)
}

/// 上传图片到图床。同步阻塞，调用方必须放到后台线程。
pub fn upload_image(req: &UploadRequest) -> Result<String, PlatformError> {
    backend().upload.upload(req)
}

// ===================== 跨桌面贴图 =====================

pub fn window_pin_supported() -> bool {
    backend().window_pin.supported()
}

pub fn set_window_pinned(title: &str, pinned: bool) -> Result<(), PlatformError> {
    backend().window_pin.set_pinned(title, pinned)
}

pub fn set_window_alpha(title: &str, alpha: f32) -> Result<(), PlatformError> {
    backend().window_pin.set_alpha(title, alpha)
}

pub fn drag_supported() -> bool {
    backend().drag.supported()
}

pub fn drag_out(title: &str, image: &image::RgbaImage) -> Result<(), PlatformError> {
    backend().drag.drag_out(title, image)
}

// ===================== 录屏 =====================

pub fn record_supported() -> bool {
    backend().recorder.supported()
}

pub fn record_system_audio_supported() -> bool {
    backend().recorder.system_audio_supported()
}

pub fn record_microphone_supported() -> bool {
    backend().recorder.microphone_supported()
}

/// 开始录制，返回可 stop 的句柄。同步启动平台会话，调用方应在用户动作里调用。
pub fn start_recording(
    req: &RecordRequest,
) -> Result<Box<dyn crate::api::Recorder>, PlatformError> {
    backend().recorder.start(req)
}

// ===================== 指针输入 =====================

/// 本系统是否支持模拟滚轮（目前仅 Windows）。
pub fn scroll_input_supported() -> bool {
    backend().input.supported()
}

/// 在屏幕坐标（**物理像素**）处滚动滚轮；正数向下。
pub fn scroll_wheel_at(x: f32, y: f32, notches: i32) -> Result<(), PlatformError> {
    backend().input.scroll_at(x, y, notches)
}

/// 自动滚动结束：把指针放回用户原来的位置。
pub fn restore_pointer() {
    backend().input.restore_cursor();
}

// ===================== 文件管理器 =====================

pub fn open_in_file_manager(path: &std::path::Path) -> Result<(), PlatformError> {
    backend().shell.open_path(path)
}

pub fn reveal_in_file_manager(path: &std::path::Path) -> Result<(), PlatformError> {
    backend().shell.reveal_path(path)
}

/// 用系统默认浏览器打开 URL。
pub fn open_url(url: &str) -> Result<(), PlatformError> {
    backend().shell.open_url(url)
}

// ===================== 时间 =====================

/// 本地墙上时钟（文件名模板的 `{date}` / `{time}` 用它）。
pub fn local_now() -> crate::api::CivilTime {
    backend().clock.local_now()
}

// ===================== 屏幕 =====================

pub fn monitors() -> Vec<MonitorInfo> {
    backend().screen.monitors()
}

pub fn capture_virtual_screen() -> Result<Snapshot, PlatformError> {
    backend().screen.capture_virtual()
}

/// 后台预热抓屏后端（桌面复制第一次要建设备，几十毫秒）。
///
/// 只花一次，且在主屏上预热；调用方不必等它完成。
pub fn prewarm_capture() {
    std::thread::spawn(|| backend().screen.prewarm());
}

/// 抓一块屏（原分辨率）。框选窗口只铺一块屏，正常路径走这里。
pub fn capture_screen(bounds: Rect) -> Result<Snapshot, PlatformError> {
    backend().screen.capture_monitor(bounds)
}

/// Wait for the old overlay to leave the desktop before a one-shot capture.
/// Continuous recording and scrolling use capture_screen directly.
pub fn capture_desktop_frame(bounds: Rect) -> Result<Snapshot, PlatformError> {
    #[cfg(windows)]
    {
        // SAFETY: DwmFlush takes no pointers. Composition may be unavailable.
        let _ = unsafe { windows_sys::Win32::Graphics::Dwm::DwmFlush() };
    }
    capture_screen(bounds)
}

/// 进入编辑态后调用：这一次截图的像素已经在手，抓屏会话可以先放掉。
pub fn drop_capture_session() {
    backend().screen.drop_session();
}

/// 输入音频设备名（录制页「麦克风输入设备」下拉用）。
pub fn input_devices() -> Vec<String> {
    backend().audio.input_devices()
}

/// 指针所在的那块屏。框选窗口只能铺满一块屏（见 [`PointerBackend`] 文档），
/// 所以这是"这一次截图要铺在哪"的唯一依据。
pub fn monitor_under_pointer() -> Option<MonitorInfo> {
    let list = monitors();
    backend()
        .pointer
        .pointer_monitor(&list)
        .or_else(|| list.iter().find(|m| m.primary).cloned())
}

/// 屏幕坐标点所在的显示器。
pub fn monitor_at_point(monitors: &[MonitorInfo], p: padada_core::Pt) -> Option<&MonitorInfo> {
    monitor_at(monitors, p)
}

/// 默认保存目录（同时用于 UI 展示）。
pub fn save_dir() -> std::path::PathBuf {
    backend().paths.save_dir()
}

/// 应用数据目录。
pub fn default_data_dir() -> std::path::PathBuf {
    backend().paths.data_dir()
}

/// 应用数据目录：默认目录里若有 pointer 文件，按它解析；否则用平台默认目录。
///
/// 解析结果在进程内缓存一次。更改数据目录后需要重启，正是这个缓存的语义：
/// 运行中的设置/历史仍落在旧目录，重启后整体切到新目录。
pub fn data_dir() -> std::path::PathBuf {
    static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
    DATA_DIR
        .get_or_init(|| crate::storage::resolve_data_dir(&default_data_dir()))
        .clone()
}

// ===================== 窗口 =====================

pub fn list_top_windows() -> Vec<WindowInfo> {
    backend().window.list_top_windows()
}

pub fn window_at_point(windows: &[WindowInfo], p: padada_core::Pt) -> Option<&WindowInfo> {
    window_at(windows, p)
}

// ===================== 剪贴板 =====================

pub fn copy_image(img: &RgbaImage) -> Result<(), PlatformError> {
    backend().clipboard.copy_image(img)
}

pub fn copy_text(text: &str) -> Result<(), PlatformError> {
    backend().clipboard.copy_text(text)
}

pub fn read_files() -> Result<Vec<std::path::PathBuf>, PlatformError> {
    backend().clipboard.read_files()
}

pub fn copy_files(files: &[std::path::PathBuf]) -> Result<(), PlatformError> {
    backend().clipboard.copy_files(files)
}

pub fn read_clipboard_image() -> Result<Option<RgbaImage>, PlatformError> {
    backend().clipboard.read_image()
}

pub fn read_clipboard_text() -> Result<Option<String>, PlatformError> {
    backend().clipboard.read_text()
}

// ===================== 全局按键 =====================

/// 本系统是否支持全局快捷键。UI 据此置灰设置项，而不是弹错误。
pub fn hotkey_supported() -> bool {
    backend().hotkey.supported()
}

/// 按当前绑定启动全局快捷键监听。
pub fn spawn_hotkeys(
    bindings: &std::collections::BTreeMap<String, String>,
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
) -> HotkeyService {
    backend().hotkey.spawn(bindings, wake)
}

/// 启动阶段准备提权热键辅助进程（仅 Windows 需要，其余平台直接返回 false）。
///
/// 主界面必须保持普通权限，否则中文输入法无法注入；把全局热键监听单独放进
/// 提权辅助进程，两边才能同时可用。
pub fn prepare_elevated_helper(allow_elevate: bool) -> bool {
    #[cfg(windows)]
    {
        crate::win::hotkey_helper::prepare(allow_elevate)
    }
    #[cfg(not(windows))]
    {
        let _ = allow_elevate;
        false
    }
}

/// 当前进程若是提权热键辅助进程则运行监听并返回 true（运行结束后由上层退出进程）。
pub fn run_hotkey_helper_if_requested() -> bool {
    #[cfg(windows)]
    {
        crate::win::hotkey_helper::run_if_requested()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

// ===================== 开机自启 =====================

/// 本系统是否支持开机自启。
pub fn auto_start_supported() -> bool {
    backend().autostart.supported()
}

pub fn set_auto_start(enabled: bool) -> Result<(), PlatformError> {
    backend().autostart.set_enabled(enabled)
}

// ===================== 菜单栏 / 托盘 =====================

fn tray_backend() -> Box<dyn crate::api::TrayBackend> {
    #[cfg(windows)]
    {
        Box::new(crate::win::WinTray)
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(crate::macos::MacTray)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Box::new(crate::stub::StubTray)
    }
}

pub fn tray_supported() -> bool {
    tray_backend().supported()
}

pub fn spawn_tray(
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
) -> (crate::api::TrayControl, Receiver<crate::api::TrayAction>) {
    tray_backend().spawn(wake)
}

/// 主线程每帧泵一次托盘（macOS 状态栏项懒建/显隐）。
pub fn pump_tray() {
    tray_backend().pump();
}

/// 剪贴板变化通知。Windows 用系统监听；其它平台低频轮询。
/// 内容变化时调用 `wake`，主线程再来收事件。
pub fn spawn_clipboard_watch(
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
) -> std::sync::mpsc::Receiver<crate::portable::clipboard_watch::ClipboardWatchEvent> {
    #[cfg(windows)]
    {
        crate::win::spawn_clipboard_watch(wake)
    }
    #[cfg(not(windows))]
    {
        crate::portable::clipboard_watch::spawn_polling(wake)
    }
}

/// 能力总览，供设置界面统一查询（避免 UI 到处写平台判断）。
pub fn capability_available(cap: Capability) -> bool {
    match cap {
        Capability::GlobalHotkey => hotkey_supported(),
        Capability::AutoStart => auto_start_supported(),
        Capability::MenuBar => tray_supported(),
        // 以下能力在全部目标平台上由 portable 层提供
        Capability::ScreenCapture | Capability::WindowEnum | Capability::Clipboard => true,
        Capability::TextRender => true,
        Capability::Shell => true,
        Capability::Ocr => ocr_supported(),
        Capability::Translate => true,
        Capability::Upload => true,
        Capability::Record => record_supported(),
        Capability::WindowPin => window_pin_supported(),
        Capability::DragOut => drag_supported(),
        Capability::Elevation => elevation_supported(),
        // 授权查询只对 macOS 有意义；Windows/Linux 返回 Unsupported 由 UI 显示「不适用」
        Capability::Permission => !matches!(
            permission_state(PermissionKind::ScreenCapture),
            PermissionState::Unsupported
        ),
    }
}

/// 便于上层做几何计算：虚拟桌面外接矩形。
pub fn virtual_bounds(monitors: &[MonitorInfo]) -> Option<Rect> {
    let mut it = monitors.iter();
    let first = it.next()?.bounds;
    Some(it.fold(first, |acc, m| acc.union(m.bounds)))
}

// ===================== 字体 =====================

/// 把字体文件映射成 `'static` 字节，不再整份读进私有堆。
///
/// 字体是只读的系统文件（雅黑/苹方 20 MB 级，表情字体再加 10 MB）。原来
/// `fs::read` + `Box::leak` 会让这几十 MB 全部计入本进程的私有提交内存；
/// 改成只读映射后，页面由系统按需调页、可与其他进程共享，
/// 空闲态内存明显下降，启动时也不用把整份文件读一遍。
///
/// 映射与字节都活到进程结束（进程级缓存），不做 unmap。
fn map_font(path: &str) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    // SAFETY: 只读映射系统字体文件；映射建立后本进程既不写它，也不提前 unmap。
    let map = unsafe { memmap2::Mmap::map(&file).ok()? };
    let leaked: &'static memmap2::Mmap = Box::leak(Box::new(map));
    Some(&leaked[..])
}

/// 中文字体原始字节。
///
/// 「逐个尝试候选路径、读取、缓存」是通用逻辑，只在这里写一次；
/// 各平台只提供自己的路径列表。
/// 全部失败时返回 `None`，界面会退回 egui 内置字体（英文正常、中文显示方块），
/// 属于能力降级，不 panic。
pub fn symbol_font() -> Option<(&'static [u8], u32)> {
    static BYTES: OnceLock<Option<(&'static [u8], u32)>> = OnceLock::new();
    *BYTES.get_or_init(|| {
        backend()
            .fonts
            .symbol_font_candidates()
            .iter()
            .find_map(|path| map_font(path))
            .map(|bytes| (bytes, 0u32))
    })
}

/// 表情字体（😀❤）。找不到就返回 None，文字里的表情会缺字，不影响其他功能。
pub fn emoji_font() -> Option<(&'static [u8], u32)> {
    static FACE: OnceLock<Option<(&'static [u8], u32)>> = OnceLock::new();
    *FACE.get_or_init(|| {
        backend()
            .fonts
            .emoji_font_candidates()
            .iter()
            .find_map(|path| map_font(path))
            .map(|bytes| (bytes, 0u32))
    })
}

/// 中文粗体字面。同样「读文件 + 泄漏成 'static + 缓存」只写一次，
/// 平台层只给「哪个文件、第几个 index」。
pub fn cjk_bold_font() -> Option<(&'static [u8], u32)> {
    static FACE: OnceLock<Option<(&'static [u8], u32)>> = OnceLock::new();
    *FACE.get_or_init(|| {
        let face = backend().fonts.cjk_bold_face()?;
        let bytes = map_font(face.path)?;
        Some((bytes, face.index))
    })
}

/// CJK 常规字面：`(字节, 字体集合内的 index)`。
///
/// 平台层只给「路径 + index」，读文件、找不到就退到下一个候选、缓存，
/// 全部只在这里写一次——这是全项目唯一的字体加载实现。
pub fn cjk_font() -> Option<(&'static [u8], u32)> {
    static FACE: OnceLock<Option<(&'static [u8], u32)>> = OnceLock::new();
    *FACE.get_or_init(|| {
        let fonts = &backend().fonts;
        if let Some(face) = fonts.cjk_face() {
            if let Some(bytes) = map_font(face.path) {
                return Some((bytes, face.index));
            }
        }
        fonts
            .cjk_font_candidates()
            .iter()
            .find_map(|path| map_font(path))
            .map(|bytes| (bytes, 0u32))
    })
}

/// 查询某项系统授权状态。不支持的平台返回 `Unsupported`，不报错。
pub fn permission_state(kind: PermissionKind) -> PermissionState {
    backend().permission.state(kind)
}

/// 打开系统设置里对应的授权面板。
pub fn open_permission_settings(kind: PermissionKind) -> Result<(), PlatformError> {
    backend().permission.open_settings(kind)
}

// ===================== 管理员权限 =====================

/// 此平台是否支持「以管理员身份重启」。
pub fn elevation_supported() -> bool {
    backend().elevation.supported()
}

/// 当前进程是否已经是管理员（高完整性）。
pub fn is_elevated() -> bool {
    backend().elevation.is_elevated()
}

/// 以管理员身份重新启动本程序；成功返回后调用方应立刻退出。
pub fn relaunch_elevated() -> Result<(), PlatformError> {
    backend().elevation.relaunch_elevated()
}

/// 一次性取三项授权状态（顺序与 `PermissionKind::ALL` 一致）。
///
/// 给设置界面用：循环只写这一次，UI 与 app 都不许各自 `for kind in ALL`。
pub fn permission_states() -> [PermissionState; PermissionKind::ALL.len()] {
    PermissionKind::ALL.map(permission_state)
}

/// 把已释放的页还给系统（Windows）。隐藏/退出编辑后调用，RSS 会立刻回落。
#[cfg(windows)]
pub fn trim_working_set() {
    // 先把抓屏后端缓存的大块资源放掉，再把已释放的页还给系统。
    backend().screen.flush_cache();
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetProcessWorkingSetSize(h: isize, min: usize, max: usize) -> i32;
    }
    // SAFETY: 只传本进程句柄与哨兵值，失败也无副作用。
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[cfg(not(windows))]
pub fn trim_working_set() {}

// ---------------------------------------------------------------------------
// 自动更新：解包与"退出后替换"是平台强绑定的，装配点只选实现。
// 网络/SHA256/脚本文本在 `portable/update.rs`，两端共用。
// ---------------------------------------------------------------------------

/// 下载/解包的暂存目录。
///
/// Windows 保持阶段 1 的位置（数据目录 `updates/<version>`）；macOS 放系统临时
/// 目录，替换脚本完成后整个目录删除。
#[cfg(windows)]
pub fn update_staging_dir(version: &str) -> PathBuf {
    crate::storage::data_dir().join("updates").join(version)
}

#[cfg(target_os = "macos")]
pub fn update_staging_dir(version: &str) -> PathBuf {
    std::env::temp_dir().join("padada-updates").join(version)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn update_staging_dir(version: &str) -> PathBuf {
    std::env::temp_dir().join("padada-updates").join(version)
}

#[cfg(windows)]
pub fn update_extract(archive: &Path, dest: &Path) -> Result<PathBuf, String> {
    crate::win::update::extract(archive, dest)
}

#[cfg(target_os = "macos")]
pub fn update_extract(archive: &Path, dest: &Path) -> Result<PathBuf, String> {
    crate::macos::update::extract(archive, dest)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn update_extract(_archive: &Path, _dest: &Path) -> Result<PathBuf, String> {
    crate::stub::update::extract(_archive, _dest)
}

#[cfg(windows)]
pub fn update_launch_install(staged: &Path) -> Result<(), String> {
    crate::win::update::launch_install(staged)
}

#[cfg(target_os = "macos")]
pub fn update_launch_install(staged: &Path) -> Result<(), String> {
    crate::macos::update::launch_install(staged)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn update_launch_install(staged: &Path) -> Result<(), String> {
    crate::stub::update::launch_install(staged)
}

#[cfg(windows)]
pub fn update_take_failure_note() -> Option<String> {
    crate::win::update::take_failure_note()
}

#[cfg(target_os = "macos")]
pub fn update_take_failure_note() -> Option<String> {
    crate::macos::update::take_failure_note()
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn update_take_failure_note() -> Option<String> {
    None
}


/// 系统外观是否为深色（设置「跟随系统」用）。读不到时返回 None。
pub fn system_theme_dark() -> Option<bool> {
    #[cfg(windows)]
    {
        crate::win::theme::system_dark()
    }
    #[cfg(target_os = "macos")]
    {
        // `defaults read -g AppleInterfaceStyle`：键存在且为 Dark 即深色；
        // 键不存在（浅色）时命令返回非 0，也视为 Some(false)。仅启动/切换主题时调用。
        let out = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
            .ok()?;
        if out.status.success() {
            Some(
                String::from_utf8_lossy(&out.stdout)
                    .to_ascii_lowercase()
                    .contains("dark"),
            )
        } else {
            Some(false)
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}
