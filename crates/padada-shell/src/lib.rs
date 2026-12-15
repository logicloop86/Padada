//! winit 窗口 + egui-winit 输入 + CPU 光栅 + softbuffer 呈现。
//!
//! 除根窗口外，还支持 egui 的 deferred viewport（贴图小窗）：每个 viewport 一个原生窗口、
//! 一个 softbuffer surface；纹理表全进程共享一份（字体图集只上传一次）。

#[cfg(windows)]
mod gpu;
#[cfg(not(windows))]
#[path = "gpu_stub.rs"]
mod gpu;

use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::epaint::ClippedPrimitive;
use egui::{
    Color32, Context, DeferredViewportUiCallback, ViewportBuilder, ViewportCommand, ViewportId,
    ViewportIdMap, ViewportInfo, ViewportOutput,
};
use padada_render::{FrameStats, Renderer, TextureStore};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

/// 根窗口是否处于「托盘隐藏态」。隐藏时加 `WS_EX_TOOLWINDOW`（从 Alt-Tab 移除）
/// 并删掉任务栏按钮；打开设置 / 编辑 / 框选时恢复。由 app 每帧按当前 Mode 写入。
#[cfg(windows)]
static ROOT_HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 根窗口当前的物理 x（由外壳在 `about_to_wait` 从 winit 读回）。
/// 长截图要判断「状态窗是否真的已经移出屏幕」，不能只信状态机。
static ROOT_X: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// 根窗口是否已经在屏幕外（物理像素 x <= -3000）。
///
/// 长截图「状态窗压住选区」时会把窗口移到 (-4000,-4000)；抓屏前用它复核，
/// 避免预览/其它视口命令把窗口挪回来之后还把状态窗拍进长图。
pub fn root_is_offscreen() -> bool {
    ROOT_X.load(std::sync::atomic::Ordering::Acquire) <= -3000
}

/// 设置根窗口的隐藏样式（Windows）。其他平台是空实现。
pub fn set_root_hidden(hidden: bool) {
    #[cfg(windows)]
    ROOT_HIDDEN.store(hidden, std::sync::atomic::Ordering::Release);
    #[cfg(not(windows))]
    let _ = hidden;
}

#[cfg(windows)]
#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: *mut core::ffi::c_void,
        attr: u32,
        value: *const core::ffi::c_void,
        size: u32,
    ) -> i32;
    fn DwmExtendFrameIntoClientArea(
        hwnd: *mut core::ffi::c_void,
        margins: *const Margins,
    ) -> i32;
}

#[cfg(windows)]
#[repr(C)]
struct Margins {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn GetWindowLongPtrW(hwnd: *mut core::ffi::c_void, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: *mut core::ffi::c_void, index: i32, value: isize) -> isize;
    fn SetWindowPos(
        hwnd: *mut core::ffi::c_void,
        insert_after: *mut core::ffi::c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
}

/// 退出路径用的阻塞式消息框。
///
/// 不用 `rfd::MessageDialog`：它只在调用的线程上用 `MessageBoxW`，而退出时根窗口已在屏幕外，
/// 实测对话框会以「没有 WS_VISIBLE」的状态创建——进程阻塞，用户却看不到。这里改到独立线程里
/// 弹，并加 `MB_TOPMOST | MB_SETFOREGROUND`，保证在隐藏态/全屏窗口之上也能看到。
#[derive(Clone, Copy, Debug)]
pub enum MessageKind {
    Info,
    Warning,
    Error,
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(
        hwnd: *mut core::ffi::c_void,
        text: *const u16,
        caption: *const u16,
        utype: u32,
    ) -> i32;
}

/// 显示一个阻塞到用户确认的消息框。非 Windows 平台写到 stderr，不阻塞。
pub fn show_message_box(title: &str, text: &str, kind: MessageKind) {
    #[cfg(windows)]
    {
        const MB_OK: u32 = 0x0000_0000;
        const MB_ICONERROR: u32 = 0x0000_0010;
        const MB_ICONWARNING: u32 = 0x0000_0030;
        const MB_ICONINFORMATION: u32 = 0x0000_0040;
        const MB_TOPMOST: u32 = 0x0004_0000;
        const MB_SETFOREGROUND: u32 = 0x0001_0000;

        let icon = match kind {
            MessageKind::Info => MB_ICONINFORMATION,
            MessageKind::Warning => MB_ICONWARNING,
            MessageKind::Error => MB_ICONERROR,
        };
        let title = title.to_owned();
        let text = text.to_owned();
        // 在独立线程里弹：退出路径是在 winit 回调/帧内调用的，根窗口又在屏幕外，
        // 直接在 UI 线程调 MessageBoxW 实测会创建出「没有 WS_VISIBLE」的对话框。
        let _ = std::thread::spawn(move || {
            let wide = |s: &str| -> Vec<u16> {
                s.encode_utf16().chain(std::iter::once(0)).collect()
            };
            let text = wide(&text);
            let caption = wide(&title);
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    text.as_ptr(),
                    caption.as_ptr(),
                    MB_OK | icon | MB_TOPMOST | MB_SETFOREGROUND,
                );
            }
        })
        .join();
    }
    #[cfg(not(windows))]
    {
        eprintln!("[{title}] {text:?} ({kind:?})");
    }
}

#[cfg(windows)]
const GWL_EXSTYLE: i32 = -20;
#[cfg(windows)]
const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
#[cfg(windows)]
const SWP_NOMOVE: u32 = 0x0001;
#[cfg(windows)]
const SWP_NOSIZE: u32 = 0x0002;
#[cfg(windows)]
const SWP_NOZORDER: u32 = 0x0004;
#[cfg(windows)]
const SWP_FRAMECHANGED: u32 = 0x0020;

#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub title: String,
    pub inner_size: (f32, f32),
    /// 最小内尺寸（None = 系统默认）。设置窗 780×560；隐藏态/录制条会清掉。
    pub min_inner_size: Option<(f32, f32)>,
    pub position: Option<(f32, f32)>,
    pub decorations: bool,
    pub resizable: bool,
    pub always_on_top: bool,
    /// 窗口图标（RGBA8，行优先）。任务栏、Alt-Tab、标题栏共用这一张。
    ///
    /// 由 app 层从品牌图解码后传下来：外壳不认识资源路径，也不做图像解码。
    pub icon: Option<(u32, u32, Vec<u8>)>,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "padada".to_owned(),
            inner_size: (1180.0, 680.0),
            min_inner_size: None,
            position: None,
            decorations: true,
            resizable: true,
            always_on_top: false,
            icon: None,
        }
    }
}

/// deferred viewport（贴图小窗）基础设施已实现，但贴图窗口的尺寸/DPI 还有一轮要修；
/// 先对外报 false，padada 会把钉图降级成提示，避免出现尺寸错误的贴图窗。
pub const fn multi_viewport_supported() -> bool {
    true
}

pub trait App {
    fn setup(&mut self, _ctx: &Context) {}
    fn ui(&mut self, ui: &mut egui::Ui);
    fn accelerate_canvas(&self) -> bool {
        false
    }
    fn clear_color(&self) -> Color32 {
        Color32::from_rgb(11, 11, 12)
    }
    /// 主窗口收到关闭请求（用户点 X、Alt+F4）。返回 true 退出进程；
    /// 常驻托盘的应用返回 false，并在实现里自己隐藏窗口。
    fn on_close(&mut self, _ctx: &Context) -> bool {
        true
    }

    /// 主窗口被激活（点任务栏按钮、Alt-Tab）。窗口在屏幕外时可以用它把 UI 拉回来。
    fn on_activate(&mut self, _ctx: &Context) {}

    /// 一帧已经交给合成器（softbuffer 的 present 返回）。
    ///
    /// 只给「从触发到画面可见」这类尾延迟统计用；默认空实现，每帧调用一次。
    fn on_present(&mut self) {}
}

pub fn run<A: App + 'static>(app: A) -> Result<(), Box<dyn std::error::Error>> {
    run_with(Context::default(), app, WindowOptions::default())
}

/// 事件循环的用户事件：后台线程（热键/剪贴板/保存）调用 ctx.request_repaint()
/// 时，经 repaint 回调把事件循环叫醒，而不是等下一个定时器。
#[derive(Clone, Copy, Debug)]
pub enum UserEvent {
    /// egui 请求在 delay 之后重绘；0 表示尽快。
    Repaint {
        viewport_id: ViewportId,
        delay: Duration,
    },
}

pub fn run_with<A: App + 'static>(
    ctx: Context,
    app: A,
    options: WindowOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    // 外壳支持多窗口：关掉 egui 的"把子视口嵌进父窗口"。
    ctx.set_embed_viewports(false);
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    ctx.set_request_repaint_callback(move |info| {
        let _ = proxy.send_event(UserEvent::Repaint {
            viewport_id: info.viewport_id,
            delay: info.delay,
        });
    });
    let mut shell = Shell::new(app, ctx, options);
    event_loop.run_app(&mut shell)?;
    Ok(())
}

struct Surface {
    window: Arc<Window>,
    _context: softbuffer::Context<Arc<Window>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    gpu: gpu::Backend,
    renderer: Renderer,
    /// 上次呈现的尺寸与帧序号，用来跳过"内容没变"的整帧呈现。
    presented_size: Option<(u32, u32)>,
}

impl Surface {
    fn new(window: Arc<Window>) -> Result<Self, softbuffer::SoftBufferError> {
        let context = softbuffer::Context::new(window.clone())?;
        let surface = softbuffer::Surface::new(&context, window.clone())?;
        Ok(Self {
            window,
            _context: context,
            surface: Some(surface),
            gpu: gpu::Backend::new(),
            renderer: Renderer::new(),
            presented_size: None,
        })
    }
}

struct Viewport {
    surface: Surface,
    state: egui_winit::State,
    info: ViewportInfo,
    cb: Option<Arc<DeferredViewportUiCallback>>,
    /// 这个视口是否需要键盘焦点（Toast 等 active=false 不抢焦点）。
    active: bool,
}

struct RootWindow {
    surface: Surface,
    state: egui_winit::State,
    info: ViewportInfo,
    /// 根窗口本体。隐藏/显示切换时要改它的扩展样式与任务栏按钮。
    window: Arc<Window>,
}

struct Shell<A> {
    app: A,
    ctx: Context,
    textures: TextureStore,
    root: Option<RootWindow>,
    viewports: HashMap<ViewportId, Viewport>,
    windows: HashMap<WindowId, ViewportId>,
    options: WindowOptions,
    next_repaint: Option<Instant>,
    vp_repaints: HashMap<ViewportId, Instant>,
    pending_commands: Vec<(ViewportId, ViewportCommand)>,
    pending_sync: Option<BTreeMap<ViewportId, ViewportOutput>>,
    /// 品牌窗口图标。根窗口与所有子视口共用同一张位图。
    icon: Option<winit::window::Icon>,
    /// 同一批命令里先改了位置/大小，再要焦点。
    /// Windows 的移动是异步且不激活的，同一帧里抢焦点会抢在窗口还停在屏幕外的时候，
    /// 窗口随后被挪上来，却仍然压在别的窗口下面。
    #[cfg(windows)]
    raise_after_move: bool,
    /// 等窗口真正落到屏幕上再抬到前台。次数到了还没到位也照抬，避免空转。
    #[cfg(windows)]
    pending_raise: Option<(Arc<Window>, u8)>,
    /// 落地后再补一次抢前台。第一次调用常被前台锁拒绝；
    /// 120ms 后前台窗口已稳定，第二次通常能成功。
    #[cfg(windows)]
    focus_retry: Option<(Arc<Window>, Instant)>,
    /// 最近一次交给 egui-winit 的根窗口焦点状态。
    /// winit 在「窗口已前台但缺键盘焦点」再被 `SetFocus` 时可能不发 `Focused(true)`，
    /// 用它和 Win32 实测状态对账，避免文字标注输入层永远拿不到焦点。
    #[cfg(windows)]
    root_focus_reported: bool,
    pending_close: bool,
    /// 当前已应用的根窗口隐藏样式（`WS_EX_TOOLWINDOW` + 任务栏按钮）。
    ///
    /// `None` = 还没应用过：创建时的 `with_skip_taskbar(true)` 先按隐藏态建窗，
    /// 第一次 `about_to_wait` 必须无条件按 app 的当前 Mode 重算一次。
    #[cfg(windows)]
    root_hidden_applied: Option<bool>,
    /// 事件风暴（原生窗口拖动会每帧发很多 Moved/CursorMoved）时限流重绘。
    last_redraw: Instant,
}

fn needs_cpu_repaint(was_active: bool, now_active: bool) -> bool {
    was_active && !now_active
}

fn redraw_interval(gpu_active: bool) -> Duration {
    if gpu_active {
        Duration::from_micros(16_667)
    } else {
        Duration::from_millis(8)
    }
}

/// 渲染 + 呈现：像素**直接画进 softbuffer 的缓冲**。
///
/// 以前是「渲染进自己的 Vec（24MB）→ 再整块/按条拷到 softbuffer」，
/// 那 24MB 和那次拷贝都是白花的：softbuffer 的缓冲本来就是上一帧的画面，
/// 脏矩形重画可以直接在它上面做。
///
/// Age::Fresh（首帧 / 刚 resize）时缓冲内容不可信，强制整帧重画。
fn render_and_present(
    surface: &mut Surface,
    textures: &TextureStore,
    primitives: &[ClippedPrimitive],
    pixels_per_point: f32,
    clear: Color32,
) -> FrameStats {
    let size = surface.window.inner_size();
    let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
        return FrameStats::default();
    };
    let target = (w.get(), h.get());
    #[cfg(windows)]
    {
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [target.0, target.1],
            pixels_per_point,
        };
        let was_gpu = surface.gpu.active();
        if surface.gpu.present(screen, primitives, clear) {
            surface.surface = None;
            surface.presented_size = None;
            return FrameStats::default();
        }
        if needs_cpu_repaint(was_gpu, surface.gpu.active()) {
            surface.renderer.invalidate_frame();
        }
    }
    if surface.surface.is_none() {
        surface.surface = softbuffer::Surface::new(&surface._context, surface.window.clone()).ok();
    }
    let Some(cpu) = &mut surface.surface else {
        return FrameStats::default();
    };
    if surface.presented_size != Some(target) && cpu.resize(w, h).is_err() {
        return FrameStats::default();
    }
    let Ok(mut buffer) = cpu.buffer_mut() else {
        return FrameStats::default();
    };
    // Win32 后端：age()==1 表示这块缓冲就是上一帧呈现过的画面（单缓冲，无双缓冲错位）。
    let reuse = surface.presented_size == Some(target) && buffer.age() == 1;
    let stats = surface.renderer.render_into(
        &mut buffer,
        reuse,
        textures,
        primitives,
        [w.get(), h.get()],
        pixels_per_point,
        clear,
    );
    // 画面没变：缓冲里已经是这一帧，不必再提交一次。
    if stats.pixels == 0 && !stats.full && surface.presented_size == Some(target) {
        return stats;
    }
    let _ = buffer.present();
    surface.presented_size = Some(target);
    stats
}

fn level_to_winit(level: egui::viewport::WindowLevel) -> winit::window::WindowLevel {
    match level {
        egui::viewport::WindowLevel::AlwaysOnTop => winit::window::WindowLevel::AlwaysOnTop,
        egui::viewport::WindowLevel::AlwaysOnBottom => winit::window::WindowLevel::AlwaysOnBottom,
        _ => winit::window::WindowLevel::Normal,
    }
}

/// 把已经存在的窗口抬到别的窗口前面，并尽量拿到键盘焦点。
///
/// 后台进程直接 `SetForegroundWindow` 会被系统拒绝，窗口只是在原处重画，
/// 看起来一直停在后台。先短暂设成置顶再按原层级放回，z 序才会真正上来。
/// 已经是置顶的窗口（框选）只重新钉一次，不会被降成普通层。
#[cfg(windows)]
fn raise_to_foreground(window: &Window) {
    use std::ffi::c_void;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[link(name = "user32")]
    extern "system" {
        fn GetWindowLongPtrW(hwnd: *mut c_void, index: i32) -> isize;
        fn SetWindowPos(
            hwnd: *mut c_void,
            insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
        fn IsIconic(hwnd: *mut c_void) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn AttachThreadInput(from: u32, to: u32, attach: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        fn BringWindowToTop(hwnd: *mut c_void) -> i32;
        fn SetFocus(hwnd: *mut c_void) -> *mut c_void;
    }

    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOPMOST: isize = 0x0000_0008;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_SHOWWINDOW: u32 = 0x0040;
    const SW_RESTORE: i32 = 9;

    let Ok(handle) = window.window_handle() else {
        window.focus_window();
        return;
    };
    let RawWindowHandle::Win32(raw) = handle.as_raw() else {
        window.focus_window();
        return;
    };
    let hwnd = raw.hwnd.get() as *mut c_void;
    unsafe {
        // 只在最小化时还原；普通窗口调用 SW_RESTORE 会把最大化窗口打回普通。
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        let topmost = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST != 0;
        let flags = SWP_NOSIZE | SWP_NOMOVE | SWP_SHOWWINDOW;
        SetWindowPos(hwnd, (-1isize) as *mut c_void, 0, 0, 0, 0, flags);
        if !topmost {
            SetWindowPos(hwnd, (-2isize) as *mut c_void, 0, 0, 0, 0, flags);
        }
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, std::ptr::null_mut());
        let ours = GetCurrentThreadId();
        let attached =
            fg_thread != 0 && fg_thread != ours && AttachThreadInput(fg_thread, ours, 1) != 0;
        SetForegroundWindow(hwnd);
        BringWindowToTop(hwnd);
        // 只把窗口抬成前台不够：窗口可能已经处于「前台激活但焦点不在它」的
        // 状态，`SetForegroundWindow` 变成 no-op，winit 收不到 `WM_SETFOCUS`，
        // 也就不会发 `WindowEvent::Focused(true)`。egui-winit 的 `focused` 一直
        // 是 false 时，文字标注输入层每帧都会重新 request_focus 并打断输入法。
        SetFocus(hwnd);
        if attached {
            AttachThreadInput(fg_thread, ours, 0);
        }
    }
    window.focus_window();
}

/// 根窗口在 Win32 视角下的（是否前台窗口，是否有键盘焦点）。
#[cfg(windows)]
fn win32_window_focus_state(window: &Window) -> (bool, bool) {
    use std::ffi::c_void;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetFocus() -> *mut c_void;
    }

    let Ok(handle) = window.window_handle() else {
        return (false, false);
    };
    let RawWindowHandle::Win32(raw) = handle.as_raw() else {
        return (false, false);
    };
    let hwnd = raw.hwnd.get() as *mut c_void;
    unsafe {
        let foreground = GetForegroundWindow() == hwnd;
        let focused = foreground && GetFocus() == hwnd;
        (foreground, focused)
    }
}

/// 根据 Win32 实测焦点，算出是否需要给 egui-winit 补发 `Focused`。
///
/// 只在「确定已拿到前台+键盘焦点而 egui 还是失焦」或「确定已不在前台而 egui
/// 还认为聚焦」时补发；仍在前台、只是焦点暂时不在本窗口（如输入法候选窗切换）
/// 时不误报失焦。
#[cfg(any(windows, test))]
fn focus_sync_target(reported: bool, foreground: bool, focused: bool) -> Option<bool> {
    let want = foreground && focused;
    if want == reported {
        None
    } else if !want && foreground {
        None
    } else {
        Some(want)
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}

impl<A: App> Shell<A> {
    fn new(app: A, ctx: Context, options: WindowOptions) -> Self {
        // 图标在进入事件循环前解析一次。尺寸/数据非法只是没有图标，不能因此起不来。
        let icon = options
            .icon
            .as_ref()
            .and_then(|(w, h, rgba)| winit::window::Icon::from_rgba(rgba.clone(), *w, *h).ok());
        Self {
            app,
            ctx,
            textures: TextureStore::new(),
            root: None,
            viewports: HashMap::new(),
            windows: HashMap::new(),
            options,
            next_repaint: None,
            vp_repaints: HashMap::new(),
            pending_commands: Vec::new(),
            pending_sync: None,
            icon,
            #[cfg(windows)]
            raise_after_move: false,
            #[cfg(windows)]
            pending_raise: None,
            #[cfg(windows)]
            focus_retry: None,
            #[cfg(windows)]
            root_focus_reported: false,
            pending_close: false,
            #[cfg(windows)]
            root_hidden_applied: None,
            last_redraw: Instant::now(),
        }
    }

    /// 按 app 写入的隐藏态标记，切换根窗口的 `WS_EX_TOOLWINDOW` 与任务栏按钮。
    ///
    /// 只靠创建时的 `with_skip_taskbar(true)` 不够：winit 走 `ITaskbarList::DeleteTab`，
    /// 只删任务栏按钮，不改扩展样式，也不影响 Alt-Tab。
    #[cfg(windows)]
    fn apply_root_hidden_style(&mut self) {
        let Some(root) = self.root.as_ref() else {
            return;
        };
        let want = ROOT_HIDDEN.load(std::sync::atomic::Ordering::Acquire);
        use winit::platform::windows::WindowExtWindows;
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

        if let Ok(handle) = root.window.window_handle() {
            if let RawWindowHandle::Win32(raw) = handle.as_raw() {
                let hwnd = raw.hwnd.get() as *mut core::ffi::c_void;
                unsafe {
                    // 每帧都对一次实际值，而不是只按标记应用一次：创建早期 winit/系统
                    // 还可能再改扩展样式（实测建窗后 `WS_EX_TOOLWINDOW` 会被清掉）。
                    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                    let has = ex & WS_EX_TOOLWINDOW != 0;
                    if has != want {
                        let ex = if want {
                            ex | WS_EX_TOOLWINDOW
                        } else {
                            ex & !WS_EX_TOOLWINDOW
                        };
                        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
                        // 改扩展样式后让系统重算非客户区，Alt-Tab 列表才会立刻刷新。
                        SetWindowPos(
                            hwnd,
                            std::ptr::null_mut(),
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                        );
                    }
                }
            }
        }
        // 任务栏按钮只在状态变化时改（winit 内部走 ITaskbarList，没必要每帧调）。
        if self.root_hidden_applied != Some(want) {
            root.window.set_skip_taskbar(want);
            self.root_hidden_applied = Some(want);
        }
    }

    /// 事件驱动的重绘请求限流：两个重绘请求至少间隔 8ms（约 120fps 上限），
    /// 避免拖动窗口时 1000+ fps 把单核跑满；攒下的请求交给 about_to_wait。
    /// 隐藏态（`Visible(false)`）的窗口收不到 RedrawRequested。任何一次唤醒/
    /// 定时重绘在发出 redraw 前先把根窗口恢复可见——它此刻仍在屏幕外，用户
    /// 看不到；随后 app 若进入框选会把它铺到正确位置。没有这一步，隐藏后
    /// 热键虽然能叫醒事件循环，却永远等不到下一帧。
    fn show_root_for_redraw(&self) {
        if let Some(root) = &self.root {
            if root.surface.window.is_visible() != Some(true) {
                root.surface.window.set_visible(true);
            }
        }
    }

    fn request_redraw(&mut self, window: &Arc<Window>) {
        let now = Instant::now();
        // CPU 路径保持 master 的 8ms；只有 GPU 真正接管时降为 60fps。
        let interval = redraw_interval(
            self.root.as_ref().is_some_and(|r| r.surface.gpu.active()),
        );
        if now.saturating_duration_since(self.last_redraw) >= interval {
            self.last_redraw = now;
            self.show_root_for_redraw();
            window.request_redraw();
        } else {
            let at = self.last_redraw + interval;
            self.next_repaint = Some(self.next_repaint.map_or(at, |n| n.min(at)));
        }
    }

    fn collect_infos(&self) -> ViewportIdMap<ViewportInfo> {
        let mut map = ViewportIdMap::default();
        if let Some(root) = &self.root {
            map.insert(ViewportId::ROOT, root.info.clone());
        }
        for (id, vp) in &self.viewports {
            map.insert(*id, vp.info.clone());
        }
        map
    }

    /// Win11 圆角：DWM 圆角偏好（Toast/倒计时/录屏条/贴图），
    /// softbuffer 本身不透明，圆角由 DWM 在合成层裁。
    #[cfg(windows)]
    fn round_corners(window: &winit::window::Window) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::Win32(raw) = handle.as_raw() else { return };
        let hwnd = raw.hwnd.get() as *mut core::ffi::c_void;
        unsafe {
            let pref: u32 = 2; // DWMWCP_ROUND
            let _ = DwmSetWindowAttribute(
                hwnd,
                33, // DWMWA_WINDOW_CORNER_PREFERENCE
                &pref as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    /// 无边框贴图：扩 1px DWM 帧，换取系统投影（普通视口不扩，避免 Toast 带阴影）。
    #[cfg(windows)]
    fn pin_shadow(window: &winit::window::Window) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::Win32(raw) = handle.as_raw() else { return };
        let hwnd = raw.hwnd.get() as *mut core::ffi::c_void;
        let margins = Margins { left: 1, right: 1, top: 1, bottom: 1 };
        unsafe { let _ = DwmExtendFrameIntoClientArea(hwnd, &margins); }
    }

    /// 提示浮窗：点击穿透 + 不激活。
    #[cfg(windows)]
    fn set_click_through(window: &winit::window::Window) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else { return };
        let RawWindowHandle::Win32(raw) = handle.as_raw() else { return };
        let hwnd = raw.hwnd.get() as *mut core::ffi::c_void;
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, -20);
            SetWindowLongPtrW(hwnd, -20, ex | 0x20 | 0x0800_0000); // TRANSPARENT | NOACTIVATE
        }
    }

    fn create_root(&mut self, event_loop: &ActiveEventLoop) {
        if self.root.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title(self.options.title.clone())
            .with_inner_size(winit::dpi::LogicalSize::new(
                self.options.inner_size.0,
                self.options.inner_size.1,
            ))
            .with_decorations(self.options.decorations)
            .with_resizable(self.options.resizable);
        if let Some((w, h)) = self.options.min_inner_size {
            attrs = attrs.with_min_inner_size(winit::dpi::LogicalSize::new(w, h));
        }
        if let Some((x, y)) = self.options.position {
            attrs = attrs.with_position(winit::dpi::LogicalPosition::new(x, y));
        }
        if self.options.always_on_top {
            attrs = attrs.with_window_level(winit::window::WindowLevel::AlwaysOnTop);
        }
        // 根窗口也跳过任务栏：隐藏态是屏幕外的 2×2 窗口，正常软件不该在任务栏 /
        // Alt-Tab 里留一个点不出来的按钮。回到前台的入口是托盘菜单（以及第二个
        // 实例叫醒时走 show_settings_window）。
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_skip_taskbar(true);
        }
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("create_window: {e}");
                event_loop.exit();
                return;
            }
        };
        // 显式给窗口图标：任务栏/Alt-Tab 不再依赖 exe 资源是否被 Explorer 认出来。
        window.set_window_icon(self.icon.clone());
        #[cfg(windows)]
        Self::round_corners(&window);
        let mut state = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        // egui 默认单边 2048。冻结帧是屏幕物理像素，这台机器是 3072，不放开框选一打开就退出。
        state.set_max_texture_side(8192);
        let surface = match Surface::new(window.clone()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("softbuffer: {e}");
                event_loop.exit();
                return;
            }
        };
        let mut info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &self.ctx, &window, true);
        #[cfg(windows)]
        Self::round_corners(&window);
        self.windows.insert(window.id(), ViewportId::ROOT);
        self.root = Some(RootWindow {
            surface,
            state,
            info,
            window: window.clone(),
        });
        // 屏幕外的隐藏窗口收不到 RedrawRequested，隐藏态启动时不会再有帧；
        // 必须在窗口刚建好时就按 app 的启动形态应用一次根窗口样式。
        #[cfg(windows)]
        self.apply_root_hidden_style();
        window.set_visible(true);
        window.focus_window();
        self.app.setup(&self.ctx);
        self.next_repaint = Some(Instant::now());
    }

    fn create_viewport(
        &self,
        event_loop: &ActiveEventLoop,
        id: ViewportId,
        builder: &ViewportBuilder,
        cb: Arc<DeferredViewportUiCallback>,
    ) -> Option<Viewport> {
        let mut attrs = Window::default_attributes();
        if let Some(title) = &builder.title {
            attrs = attrs.with_title(title.clone());
        }
        if let Some(size) = builder.inner_size {
            attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(size.x, size.y));
        }
        if let Some(pos) = builder.position {
            attrs = attrs.with_position(winit::dpi::LogicalPosition::new(pos.x, pos.y));
        }
        if let Some(decorations) = builder.decorations {
            attrs = attrs.with_decorations(decorations);
        }
        if let Some(resizable) = builder.resizable {
            attrs = attrs.with_resizable(resizable);
        }
        if let Some(level) = builder.window_level {
            attrs = attrs.with_window_level(level_to_winit(level));
        }
        if let Some(visible) = builder.visible {
            attrs = attrs.with_visible(visible);
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_skip_taskbar(true);
        }
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("create viewport {:?}: {e}", id);
                return None;
            }
        };
        window.set_window_icon(self.icon.clone());
        #[cfg(windows)]
        Self::round_corners(&window);
        #[cfg(windows)]
        if builder.title.as_deref().is_some_and(|t| t.contains("-pin-")) {
            Self::pin_shadow(&window);
        }
        #[cfg(windows)]
        if builder.active == Some(false) {
            Self::set_click_through(&window);
        }
        let mut state = egui_winit::State::new(
            self.ctx.clone(),
            id,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        state.set_max_texture_side(8192);
        let surface = Surface::new(window.clone()).ok()?;
        let mut info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &self.ctx, &window, true);
        window.set_visible(true);
        // 贴图/历史面板需要键盘（Esc、快捷键），创建后主动拿一次焦点；
        // 提示浮窗（builder.active = Some(false)）不该抢焦点。
        if builder.active.unwrap_or(true) {
            window.focus_window();
        }
        window.request_redraw();
        Some(Viewport {
            surface,
            state,
            info,
            cb: Some(cb),
            active: builder.active.unwrap_or(true),
        })
    }

    fn sync_viewports(
        &mut self,
        event_loop: &ActiveEventLoop,
        output: &BTreeMap<ViewportId, ViewportOutput>,
    ) {
        for (id, out) in output {
            if *id == ViewportId::ROOT {
                continue;
            }
            let Some(cb) = out.viewport_ui_cb.clone() else {
                continue;
            };
            if let Some(vp) = self.viewports.get_mut(id) {
                vp.cb = Some(cb);
            } else if let Some(vp) = self.create_viewport(event_loop, *id, &out.builder, cb) {
                self.windows.insert(vp.surface.window.id(), *id);
                self.viewports.insert(*id, vp);
            }
        }
        let dead: Vec<ViewportId> = self
            .viewports
            .keys()
            .copied()
            .filter(|id| !output.contains_key(id))
            .collect();
        for id in dead {
            if let Some(vp) = self.viewports.remove(&id) {
                self.windows.remove(&vp.surface.window.id());
            }
        }
    }

    fn apply_commands(&mut self, id: ViewportId, commands: &[ViewportCommand]) {
        let window = if id == ViewportId::ROOT {
            self.root.as_ref().map(|r| r.surface.window.clone())
        } else {
            self.viewports.get(&id).map(|v| v.surface.window.clone())
        };
        let Some(window) = window else {
            return;
        };
        for cmd in commands {
            if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
                eprintln!("[shell] cmd {:?} {:?}", id, cmd);
            }
            match cmd {
                ViewportCommand::Close => {
                    if id == ViewportId::ROOT {
                        if self.app.on_close(&self.ctx) {
                            self.pending_close = true;
                        } else if let Some(root) = &self.root {
                            // 让应用把“隐藏窗口”的视口命令排进下一帧并落地。
                            root.surface.window.request_redraw();
                        }
                    } else {
                        self.viewports.remove(&id);
                        self.windows.remove(&window.id());
                        return;
                    }
                }
                ViewportCommand::Visible(on) => {
                    if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
                        eprintln!("[shell] Visible({on})");
                    }
                    window.set_visible(*on);
                }
                ViewportCommand::Title(t) => window.set_title(t),
                ViewportCommand::InnerSize(v) => {
                    let _ = window.request_inner_size(winit::dpi::LogicalSize::new(v.x, v.y));
                    #[cfg(windows)]
                    {
                        self.raise_after_move = true;
                    }
                }
                ViewportCommand::OuterPosition(p) => {
                    window.set_outer_position(winit::dpi::LogicalPosition::new(p.x, p.y));
                    #[cfg(windows)]
                    {
                        self.raise_after_move = true;
                    }
                }
                ViewportCommand::WindowLevel(level) => {
                    window.set_window_level(level_to_winit(*level));
                }
                ViewportCommand::Decorations(on) => window.set_decorations(*on),
                ViewportCommand::Resizable(on) => window.set_resizable(*on),
                ViewportCommand::ContentProtected(on) => {
                    let _ = window.set_content_protected(*on);
                }
                ViewportCommand::Focus => {
                    #[cfg(windows)]
                    {
                        if self.raise_after_move {
                            // 位置命令还在系统队列里，这一帧抢焦点抢的是屏幕外那块 2×2。
                            self.pending_raise = Some((window.clone(), 0));
                            window.request_redraw();
                        } else {
                            raise_to_foreground(&window);
                            // 第一次常被 Windows 的前台锁拒绝；DWM 稳定后再补一次。
                            self.focus_retry =
                                Some((window.clone(), Instant::now() + Duration::from_millis(120)));
                            if id == ViewportId::ROOT {
                                self.sync_root_focus();
                            }
                        }
                    }
                    #[cfg(not(windows))]
                    window.focus_window();
                }
                ViewportCommand::StartDrag => {
                    let _ = window.drag_window();
                }
                ViewportCommand::Minimized(on) => window.set_minimized(*on),
                ViewportCommand::Maximized(on) => window.set_maximized(*on),
                ViewportCommand::MinInnerSize(v) => window.set_min_inner_size(Some(
                    winit::dpi::LogicalSize::new(v.x.max(0.0), v.y.max(0.0)),
                )),
                _ => {}
            }
        }
    }

    /// 用 Win32 实测的前台/焦点状态校正 egui-winit 的焦点标志。
    ///
    /// 从别的应用用全局热键唤起框选/编辑时，窗口经过显示、移动、抬前台几步；
    /// winit 的 `is_active` 与 `is_focused` 可能只回来一边，收不到 `WM_SETFOCUS`/
    /// `WM_NCACTIVATE` 的净变化，于是不发 `WindowEvent::Focused(true)`。
    /// egui 端 `RawInput.focused` 停留在 false 会让文字标注输入层每帧
    /// `request_focus()` → `interrupt_ime()`，中文完全无法上屏。
    #[cfg(windows)]
    fn sync_root_focus(&mut self) {
        let Some(window) = self
            .root
            .as_ref()
            .map(|r| r.surface.window.clone())
        else {
            return;
        };
        let (foreground, focused) = win32_window_focus_state(&window);
        let Some(want) =
            focus_sync_target(self.root_focus_reported, foreground, focused)
        else {
            return;
        };
        self.root_focus_reported = want;
        let mut repaint = false;
        if let Some(root) = self.root.as_mut() {
            let resp = root
                .state
                .on_window_event(&root.surface.window, &WindowEvent::Focused(want));
            repaint = resp.repaint;
        }
        if want {
            self.app.on_activate(&self.ctx);
        }
        if repaint {
            self.request_redraw(&window);
        }
    }

    /// 窗口从屏幕外挪回来之后再抢前台。
    ///
    /// 宽还是 2px、或者还停在隐藏坐标（-4000）上，说明上一次异步移动还没落地。
    #[cfg(windows)]
    fn flush_pending_raise(&mut self) {
        let Some((window, tries)) = self.pending_raise.clone() else {
            return;
        };
        let wide = window.inner_size().width > 80;
        let placed = window
            .outer_position()
            .map(|p| p.x > -3500)
            .unwrap_or(false);
        if (wide && placed) || tries >= 8 {
            self.pending_raise = None;
            raise_to_foreground(&window);
            self.focus_retry = Some((window, Instant::now() + Duration::from_millis(120)));
            self.sync_root_focus();
        } else {
            self.pending_raise = Some((window.clone(), tries.saturating_add(1)));
            window.request_redraw();
            // 窗口还没落到屏幕上时可能收不到 RedrawRequested（在屏幕外），
            // 用 about_to_wait 的定时器继续推进，别把「抬前台」永远卡在这里。
            self.next_repaint = Some(Instant::now() + Duration::from_millis(16));
        }
    }

    fn render_root(&mut self) {
        #[cfg(windows)]
        self.flush_pending_raise();
        #[cfg(windows)]
        self.sync_root_focus();
        let ctx = self.ctx.clone();
        let Some(root) = self.root.as_mut() else {
            return;
        };
        let clear = self.app.clear_color();
        egui_winit::update_viewport_info(&mut root.info, &ctx, &root.surface.window, false);
        let mut raw = root.state.take_egui_input(&root.surface.window);
        let mut infos = ViewportIdMap::default();
        infos.insert(ViewportId::ROOT, root.info.clone());
        for (id, vp) in &self.viewports {
            infos.insert(*id, vp.info.clone());
        }
        raw.viewports = infos;
        let mut full = ctx.run_ui(raw, |ui| self.app.ui(ui));
        root.state
            .handle_platform_output(&root.surface.window, full.platform_output.clone());

        let mut delta = std::mem::take(&mut full.textures_delta);
        let gpu = &mut root.surface.gpu;
        let was_gpu = gpu.active();
        gpu.prepare(self.app.accelerate_canvas(), &root.surface.window, &self.textures);
        gpu.update(&delta);
        let now_gpu = gpu.active();
        if needs_cpu_repaint(was_gpu, now_gpu) {
            root.surface.renderer.invalidate_frame();
        } else if !now_gpu {
            root.surface.renderer.mark_textures_dirty(&delta);
        }
        self.textures.apply(&delta);


        let ppp = full.pixels_per_point;
        let size = root.surface.window.inner_size();
        let t_tess = Instant::now();
        let prims = ctx.tessellate(full.shapes, ppp);
        let tess_ms = t_tess.elapsed().as_secs_f64() * 1000.0;
        let mut nprims = 0usize;
        let mut nverts = 0usize;
        let mut nidx = 0usize;
        let mut biggest = 0usize;
        let trace = std::env::var_os("PADADA_SHELL_TRACE").is_some();
        for p in if trace { prims.as_slice() } else { &[] } {
            if let egui::epaint::Primitive::Mesh(m) = &p.primitive {
                nprims += 1;
                nverts += m.vertices.len();
                nidx += m.indices.len();
                biggest = biggest.max(m.vertices.len());
            }
        }
        let t = Instant::now();
        let stats = render_and_present(&mut root.surface, &self.textures, &prims, ppp, clear);
        root.surface.gpu.free(&delta);
        delta.clear();
        self.app.on_present();
        if trace {
            eprintln!("[shell] gpu={}", root.surface.gpu.active());
            eprintln!(
                "[shell] root {}x{} tris={} meshes={} verts={} idx={} big={} px={} dirty={} full={} raster={:.2}ms",
                size.width,
                size.height,
                stats.triangles,
                nprims,
                nverts,
                nidx,
                biggest,
                stats.pixels,
                stats.dirty_area,
                stats.full,
                t.elapsed().as_secs_f64() * 1000.0
            );
        }
        let present_ms = t.elapsed().as_secs_f64() * 1000.0;
        if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
            eprintln!("[shell] timing root tess={tess_ms:.2}ms present={present_ms:.2}ms");
        }

        let repaint = full
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.repaint_delay)
            .unwrap_or(Duration::ZERO);
        if repaint.is_zero() {
            self.next_repaint = Some(Instant::now());
        } else if repaint < Duration::from_secs(3600) {
            self.next_repaint = Instant::now().checked_add(repaint);
        } else {
            self.next_repaint = None;
        }

        for (id, out) in &full.viewport_output {
            for cmd in &out.commands {
                self.pending_commands.push((*id, cmd.clone()));
            }
        }
        self.pending_sync = Some(full.viewport_output.clone());
    }

    fn render_viewport(&mut self, id: ViewportId) {
        let ctx = self.ctx.clone();
        {
            let Some(vp) = self.viewports.get_mut(&id) else {
                return;
            };
            egui_winit::update_viewport_info(&mut vp.info, &ctx, &vp.surface.window, false);
        }
        let infos = self.collect_infos();
        let clear = self.app.clear_color();
        let Some(vp) = self.viewports.get_mut(&id) else {
            return;
        };
        let mut raw = vp.state.take_egui_input(&vp.surface.window);
        raw.viewports = infos;
        let Some(cb) = vp.cb.clone() else {
            return;
        };
        let window = vp.surface.window.clone();
        let mut full = ctx.run_ui(raw, |ui| cb(ui));
        vp.state
            .handle_platform_output(&window, full.platform_output.clone());
        let mut delta = std::mem::take(&mut full.textures_delta);
        if let Some(root) = &mut self.root {
            root.surface.gpu.update(&delta);
            root.surface.gpu.free(&delta);
        }
        vp.surface.renderer.mark_textures_dirty(&delta);
        self.textures.apply(&delta);
        delta.clear();
        let ppp = full.pixels_per_point;
        let size = window.inner_size();
        let prims = ctx.tessellate(full.shapes, ppp);
        let stats = render_and_present(&mut vp.surface, &self.textures, &prims, ppp, clear);
        if std::env::var_os("PADADA_SHELL_TRACE").is_some() {
            eprintln!(
                "[shell] viewport {:?} {}x{} tris={} dirty={} full={}",
                id, size.width, size.height, stats.triangles, stats.dirty_area, stats.full
            );
        }

        let mut cmds = Vec::new();
        let mut delay = None;
        if let Some(out) = full.viewport_output.get(&id) {
            cmds.extend(out.commands.iter().cloned());
            delay = Some(out.repaint_delay);
        }
        if let Some(delay) = delay {
            if delay.is_zero() {
                window.request_redraw();
            } else if delay < Duration::from_secs(3600) {
                if let Some(at) = Instant::now().checked_add(delay) {
                    self.vp_repaints.insert(id, at);
                }
            } else {
                self.vp_repaints.remove(&id);
            }
        }
        for cmd in cmds {
            self.pending_commands.push((id, cmd));
        }
    }
}

impl<A: App> ApplicationHandler<UserEvent> for Shell<A> {
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Repaint {
                viewport_id,
                delay,
            } => {
                if delay.is_zero() {
                    // 只重绘发起请求的那个视口：贴图窗 hover/缩放不该连带
                    // 根窗口与其它贴图窗一起重绘（钉图可以有很多张）。
                    if viewport_id == ViewportId::ROOT {
                        self.show_root_for_redraw();
                        if let Some(root) = &self.root {
                            root.surface.window.request_redraw();
                        }
                    } else if let Some(vp) = self.viewports.get(&viewport_id) {
                        vp.surface.window.request_redraw();
                    }
                } else if let Some(at) = Instant::now().checked_add(delay) {
                    // 只是“若干毫秒后重绘”：交给 about_to_wait 定时，不能立刻刷。
                    if viewport_id == ViewportId::ROOT {
                        self.next_repaint = Some(self.next_repaint.map_or(at, |n| n.min(at)));
                    } else {
                        self.vp_repaints.insert(viewport_id, at);
                    }
                }
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.create_root(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(target) = self.windows.get(&window_id).copied() else {
            // 已经销毁的子窗口可能还有排队的事件：忽略，绝不能当成根窗口。
            return;
        };
        let is_root = target == ViewportId::ROOT;
        let window = if is_root {
            self.root.as_ref().map(|r| r.surface.window.clone())
        } else {
            self.viewports
                .get(&target)
                .map(|v| v.surface.window.clone())
        };
        let Some(window) = window else {
            return;
        };
        // egui-winit 对 RedrawRequested 也会返回 repaint=true；若照单再
        // request_redraw，窗口会在每个 RedrawRequested 里给自己排下一帧，
        // 子视口（钉图窗）没有限流就会 100% 占满事件循环。重绘只由
        // egui 的 repaint 回调 / 显式命令驱动。
        let event_allows_redraw = !matches!(event, WindowEvent::RedrawRequested);
        if is_root {
            if let WindowEvent::Focused(true) = &event {
                self.app.on_activate(&self.ctx);
            }
            #[cfg(windows)]
            if let WindowEvent::Focused(f) = &event {
                self.root_focus_reported = *f;
            }
            if let Some(root) = self.root.as_mut() {
                let resp = root.state.on_window_event(&window, &event);
                if resp.repaint && event_allows_redraw {
                    self.request_redraw(&window);
                }
            }
        } else if let Some(vp) = self.viewports.get_mut(&target) {
            // 贴图窗口是 topmost，但从后台创建时 Windows 常常不给前台激活；
            // 指针进入的瞬间主动要一次焦点，第一次点击才不会被“激活窗口”吃掉。
            if vp.active && matches!(event, WindowEvent::CursorEntered { .. }) {
                window.focus_window();
            }
            let resp = vp.state.on_window_event(&window, &event);
            if resp.repaint && event_allows_redraw {
                // 子视口（贴图/历史）很小，事件量也低，不做 8ms 限流：
                // 限流会让 hover/工具栏这类“单次指针事件”被吞掉。
                window.request_redraw();
            }
        }

        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                if is_root {
                    if self.app.on_close(&self.ctx) {
                        self.pending_close = true;
                    } else if let Some(root) = &self.root {
                        root.surface.window.request_redraw();
                    }
                } else {
                    self.viewports.remove(&target);
                    self.windows.remove(&window_id);
                }
            }
            WindowEvent::RedrawRequested => {
                // 隐藏态不会持续重绘；第一次 RedrawRequested 时就应用启动形态的窗口样式，
                // 不能等 about_to_wait（它可能先于根窗口创建跑过一次，之后在没有事件时不再来）。
                #[cfg(windows)]
                self.apply_root_hidden_style();
                if is_root {
                    self.render_root();
                } else {
                    self.render_viewport(target);
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.request_redraw(&window);
            }
            _ => {}
        }

        #[cfg(windows)]
        {
            self.raise_after_move = false;
        }
        let cmds = std::mem::take(&mut self.pending_commands);
        for (id, cmd) in cmds {
            self.apply_commands(id, &[cmd]);
        }
        if let Some(output) = self.pending_sync.take() {
            self.sync_viewports(event_loop, &output);
        }
        if self.pending_close {
            event_loop.exit();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.pending_close {
            event_loop.exit();
            return;
        }
        // 回归给 app：长截图要确认根窗口确实移到了屏幕外才抓屏。
        if let Some(root) = &self.root {
            if let Ok(pos) = root.window.outer_position() {
                ROOT_X.store(pos.x, std::sync::atomic::Ordering::Release);
            }
        }
        #[cfg(windows)]
        self.apply_root_hidden_style();
        let due: Vec<ViewportId> = self
            .vp_repaints
            .iter()
            .filter(|(_, at)| **at <= Instant::now())
            .map(|(id, _)| *id)
            .collect();
        for id in due {
            self.vp_repaints.remove(&id);
            if let Some(vp) = self.viewports.get(&id) {
                vp.surface.window.request_redraw();
            }
        }
        #[cfg(windows)]
        self.flush_pending_raise();
        #[cfg(windows)]
        if let Some((window, at)) = self.focus_retry.clone() {
            if at <= Instant::now() {
                self.focus_retry = None;
                raise_to_foreground(&window);
                self.sync_root_focus();
            } else {
                // 复用下一帧的等待时机：到点再抬一次，不额外起线程。
                self.next_repaint = Some(self.next_repaint.map_or(at, |n| n.min(at)));
            }
        }
        let vp_wake = self.vp_repaints.values().copied().min();
        let root_wake = self.next_repaint;
        let next_wake = root_wake.into_iter().chain(vp_wake).min();
        match (root_wake, next_wake) {
            (Some(at), Some(_)) if at <= Instant::now() => {
                self.next_repaint = None;
                self.show_root_for_redraw();
                if let Some(root) = &self.root {
                    root.surface.window.request_redraw();
                }
            }
            (_, Some(at)) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            (_, None) => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

#[cfg(test)]
mod redraw_tests {
    use super::{focus_sync_target, needs_cpu_repaint, redraw_interval};

    #[test]
    fn cpu_repaint_only_on_gpu_to_cpu_transition() {
        assert!(needs_cpu_repaint(true, false));
        assert!(!needs_cpu_repaint(true, true));
        assert!(!needs_cpu_repaint(false, false));
        assert!(!needs_cpu_repaint(false, true));
    }

    #[test]
    fn cpu_path_keeps_8ms_and_gpu_uses_60fps() {
        assert_eq!(redraw_interval(false), std::time::Duration::from_millis(8));
        assert_eq!(redraw_interval(true), std::time::Duration::from_micros(16_667));
    }

    #[test]
    fn focus_sync_only_fills_missing_or_stale_state() {
        // 程序化唤起后 Win32 已前台且聚焦，但 egui 还是失焦 → 补发 true。
        assert_eq!(focus_sync_target(false, true, true), Some(true));
        // 失焦状态下窗口不在前台 → 保持失焦，不补事件。
        assert_eq!(focus_sync_target(false, false, false), None);
        // 仍在前台、只是键盘焦点短暂不在（如输入法候选窗）→ 不误报失焦。
        assert_eq!(focus_sync_target(true, true, false), None);
        // 已不在前台 → 补发 false，避免 egui 一直以为前台。
        assert_eq!(focus_sync_target(true, false, false), Some(false));
        // 状态一致 → 不重复发事件。
        assert_eq!(focus_sync_target(true, true, true), None);
    }
}
