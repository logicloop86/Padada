//! Windows 通知区域图标。
//!
//! 菜单只含现在能做的三项：截图、设置、退出。点图标弹出菜单，
//! 和 padada 把菜单挂在状态栏按钮上是同一件事。
//!
//! 图标线程自己跑消息循环，主线程只发「显示 / 隐藏」。

#[path = "tray_icon.rs"]
mod tray_icon;

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread;

use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconGetRect, Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, PostMessageW, RegisterClassW, RegisterWindowMessageW,
    SetForegroundWindow, SetTimer, TrackPopupMenu, TranslateMessage, HMENU, MF_POPUP,
    MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_COMMAND, WM_LBUTTONUP,
    WM_NULL, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

use crate::api::tray::{
    connected_tray_with_kick, TrayAction, TrayBackend, TrayCommand, TrayControl, TrayLabels,
};

const ID_SHOT: usize = 1;
const ID_FULL: usize = 2;
const ID_QR: usize = 4;
const ID_RECORD: usize = 6;
const ID_CLIP: usize = 7;
const ID_HISTORY: usize = 8;
const ID_SETTINGS: usize = 9;
const ID_QUIT: usize = 10;
// 子菜单项（父菜单只挂两个 MF_POPUP，不再把业务入口平铺）。
const ID_TRANSLATE: usize = 11;
const ID_COMPARE: usize = 12;
const ID_SCROLL: usize = 13;
const ID_OCR: usize = 14;
const ID_CREDENTIAL: usize = 15;
const ID_STEPS: usize = 16;
const ID_CHAT_STITCH: usize = 17;
const ID_UPLOAD_AFTER: usize = 18;
/// 托盘图标的 uID。promote() 也要用同一个值。
const ICON_ID: u32 = 1;
const CALLBACK_MSG: u32 = 0x8000;
/// 主线程发来显隐指令时，用这条消息把阻塞的 `GetMessage` 叫醒。
const WM_TRAY_CMD: u32 = 0x8001;
/// 加图标失败、或 Explorer 把图标清掉之后，用这个定时器再挂一次。
const RETRY_TIMER: usize = 0x8002;
/// `TaskbarCreated` 广播转成这条线程消息，避免在窗口过程里直接调 Shell。
const WM_TRAY_RECREATE: u32 = 0x8003;
/// 不显示在任务栏的隐藏窗口。
///
/// 不要加 WS_EX_NOACTIVATE：TrackPopupMenu 要求宿主窗口能成为前台，
/// 否则点击菜单外面时菜单不会关，会一直挂在屏幕上。
const WS_EX_TOOLWINDOW: u32 = 0x00000080;
const WS_POPUP: u32 = 0x80000000;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static CLASS_NAME: [u16; 11] = utf16(b"PadadaTray");

/// 把 ASCII 类名编成 UTF-16，含结尾 0。编译期写死，避免运行时再分配。
const fn utf16(bytes: &[u8]) -> [u16; 11] {
    let mut out = [0u16; 11];
    let mut i = 0;
    while i < bytes.len() {
        out[i] = bytes[i] as u16;
        i += 1;
    }
    out
}

pub struct WinTray;

impl TrayBackend for WinTray {
    fn supported(&self) -> bool {
        true
    }

    fn spawn(&self, wake: Arc<dyn Fn() + Send + Sync>) -> (TrayControl, Receiver<TrayAction>) {
        let (cmd_tx, cmd_rx) = channel::<TrayCommand>();
        let (ev_tx, ev_rx) = channel::<TrayAction>();
        let slot = Arc::new(AtomicIsize::new(0));
        let posted = slot.clone();
        let kick = Arc::new(move || {
            // 窗口还没建好时直接返回，不在 UI 线程上 sleep 等它：
            // 显隐状态另有 want_visible 原子兜底，托盘线程建完窗会自己读一次。
            let h = posted.load(Ordering::Acquire);
            if h != 0 {
                unsafe { PostMessageW(h as HWND, WM_TRAY_CMD, 0, 0) };
            }
        });
        let icon_ready = Arc::new(AtomicBool::new(false));
        let ready = icon_ready.clone();
        let want_visible = Arc::new(AtomicBool::new(false));
        let want = want_visible.clone();
        thread::Builder::new()
            .name("padada-tray".into())
            .spawn(move || tray_thread(cmd_rx, ev_tx, wake, slot, ready, want))
            .ok();
        (
            connected_tray_with_kick(cmd_tx, kick, icon_ready, want_visible),
            ev_rx,
        )
    }
}

struct TraySlot {
    tx: std::sync::mpsc::Sender<TrayAction>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

fn tray_thread(
    cmd_rx: Receiver<TrayCommand>,
    ev_tx: std::sync::mpsc::Sender<TrayAction>,
    wake: Arc<dyn Fn() + Send + Sync>,
    hwnd_slot: Arc<AtomicIsize>,
    icon_ready: Arc<AtomicBool>,
    want_visible: Arc<AtomicBool>,
) {
    let hwnd = unsafe { create_message_window() };
    if hwnd.is_null() {
        return;
    }
    // 窗口过程拿不到闭包，事件发送端放进窗口指针。
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
            hwnd,
            windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            Box::into_raw(Box::new(TraySlot { tx: ev_tx, wake })) as isize,
        );
    }
    hwnd_slot.store(hwnd as isize, Ordering::Release);
    let icon = unsafe { tray_icon::load() };
    trace(&format!("tray thread hwnd={hwnd:?} icon={icon:?}"));
    let mut menu: HMENU = std::ptr::null_mut();
    let mut visible = false;
    apply_commands(&cmd_rx, hwnd, icon, &mut menu, &mut visible, &icon_ready);
    visible = want_visible.load(Ordering::Acquire);
    if visible && !icon_ready.load(Ordering::Acquire) {
        ensure_icon(hwnd, icon, true, &icon_ready);
    }
    unsafe {
        let name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
        TASKBAR_CREATED.store(RegisterWindowMessageW(name.as_ptr()), Ordering::Release);
        // Explorer 未就绪时第一次 NIM_ADD 会失败；图标被清掉后也靠它补挂。
        SetTimer(hwnd, RETRY_TIMER, 1500, None);
    }
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        // hwnd 传空：定时器、广播和 PostMessage 都收得到。
        // 只滤这一扇窗时，HWND 上的 WM_TIMER 有时进不了队列，重试就永远不跑。
        let got = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
        if got == 0 || got == -1 {
            break;
        }
        if msg.message == WM_TRAY_CMD
            || msg.message == WM_TRAY_RECREATE
            || (msg.message == WM_TIMER && msg.wParam == RETRY_TIMER)
        {
            // 定时器也要读通道：万一叫醒消息丢了，1.5 秒内仍能把图标挂上。
            // 显隐以原子为准。通道里的指令可能整条都没送到，原子是同一次请求写上的。
            if msg.message == WM_TRAY_RECREATE {
                icon_ready.store(false, Ordering::Release);
            }
            apply_commands(&cmd_rx, hwnd, icon, &mut menu, &mut visible, &icon_ready);
            visible = want_visible.load(Ordering::Acquire);
            if visible && !icon_ready.load(Ordering::Acquire) {
                ensure_icon(hwnd, icon, true, &icon_ready);
            } else if !visible && icon_ready.load(Ordering::Acquire) {
                ensure_icon(hwnd, icon, false, &icon_ready);
            }
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn apply_commands(
    cmd_rx: &Receiver<TrayCommand>,
    hwnd: HWND,
    icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    menu: &mut HMENU,
    visible: &mut bool,
    ready: &AtomicBool,
) {
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            TrayCommand::SetVisible {
                visible: next,
                labels,
            } => {
                *visible = next;
                *menu = rebuild_menu(*menu, &labels);
                MENU.with(|slot| *slot.borrow_mut() = *menu);
                ensure_icon(hwnd, icon, next, ready);
            }
            TrayCommand::Notify { title, body } => {
                // 图标不在通知区域时气泡无处可挂；静默忽略，页面内徽标仍然可见。
                if ready.load(Ordering::Acquire) {
                    show_balloon(hwnd, icon, &title, &body);
                }
            }
            TrayCommand::SetTip { tip } => {
                if ready.load(Ordering::Acquire) {
                    update_tip(hwnd, icon, &tip);
                }
            }
        }
    }
}

/// 只更新悬停提示，不动图标/菜单；下载进度走这里，节流由调用方负责。
fn update_tip(
    hwnd: HWND,
    icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    tip: &str,
) {
    let mut data = notify_data(hwnd, icon);
    data.uFlags = NIF_TIP;
    data.szTip = [0u16; 128];
    for (i, unit) in tip.encode_utf16().take(127).enumerate() {
        data.szTip[i] = unit;
    }
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

/// 用 `NIF_INFO` 让通知区域图标弹一条非阻塞气泡（不抢焦点、不阻塞主线程）。
fn show_balloon(
    hwnd: HWND,
    icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    title: &str,
    body: &str,
) {
    let mut data = notify_data(hwnd, icon);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_INFO;
    // 系统字段有固定上限：szInfo 256、szInfoTitle 64，含结尾 0。
    for (i, unit) in body.encode_utf16().take(255).enumerate() {
        data.szInfo[i] = unit;
    }
    for (i, unit) in title.encode_utf16().take(63).enumerate() {
        data.szInfoTitle[i] = unit;
    }
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

unsafe fn create_message_window() -> HWND {
    let instance = GetModuleHandleW(std::ptr::null());
    let class = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME.as_ptr(),
        ..std::mem::zeroed()
    };
    RegisterClassW(&class);
    // 必须是顶层窗口。`HWND_MESSAGE` 收不到 Explorer 重启时的 `TaskbarCreated`
    // 广播，图标被清掉之后就再也挂不回去。这里建一扇 0×0、不显示、不进任务栏的
    // 弹出窗，只用来收消息。
    CreateWindowExW(
        WS_EX_TOOLWINDOW,
        CLASS_NAME.as_ptr(),
        std::ptr::null(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        instance,
        std::ptr::null(),
    )
}

fn rebuild_menu(old: HMENU, labels: &TrayLabels) -> HMENU {
    unsafe {
        if !old.is_null() {
            DestroyMenu(old);
        }
        let menu = CreatePopupMenu();
        // 一级只保留高频 9 项；两条业务线收进原生级联子菜单。
        append(menu, ID_SHOT, &labels.screenshot);
        append(menu, ID_FULL, &labels.fullscreen);
        append(menu, ID_RECORD, &labels.record);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        let crossborder = CreatePopupMenu();
        append(crossborder, ID_TRANSLATE, &labels.translate);
        append(crossborder, ID_COMPARE, &labels.compare);
        append(crossborder, ID_SCROLL, &labels.scroll);
        append(crossborder, ID_OCR, &labels.ocr);
        append_submenu(menu, crossborder, &labels.crossborder);
        let ecom = CreatePopupMenu();
        append(ecom, ID_CREDENTIAL, &labels.credential);
        append(ecom, ID_STEPS, &labels.steps);
        append(ecom, ID_CHAT_STITCH, &labels.chat_stitch);
        append(ecom, ID_UPLOAD_AFTER, &labels.upload_after);
        append_submenu(menu, ecom, &labels.ecommerce);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        append(menu, ID_CLIP, &labels.clipboard_image);
        append(menu, ID_HISTORY, &labels.history);
        append(menu, ID_QR, &labels.qrcode);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        append(menu, ID_SETTINGS, &labels.settings);
        append(menu, ID_QUIT, &labels.quit);
        menu
    }
}

fn append(menu: HMENU, id: usize, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        AppendMenuW(menu, MF_STRING, id, wide.as_ptr());
    }
}

/// 原生级联子菜单：MF_POPUP 的 id 参数就是子菜单句柄。
fn append_submenu(menu: HMENU, submenu: HMENU, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        AppendMenuW(menu, MF_POPUP, submenu as usize, wide.as_ptr());
    }
}

/// 排障日志：PADADA_DEBUG_TRAY=1 时把每一次托盘 API 的返回值写进
/// %TEMP%\padada-tray.log。默认关闭，一个字节都不写。
fn trace(msg: &str) {
    use std::io::Write;
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !ON.get_or_init(|| std::env::var_os("PADADA_DEBUG_TRAY").is_some()) {
        return;
    }
    let p = std::env::temp_dir().join("padada-tray.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{msg}");
    }
}

fn notify_data(
    hwnd: HWND,
    icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = ICON_ID;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = CALLBACK_MSG;
    data.hIcon = icon;
    let tip = padada_core::brand::NAME;
    for (i, unit) in tip.encode_utf16().take(127).enumerate() {
        data.szTip[i] = unit;
    }
    data
}

fn trace_icon_rect(hwnd: HWND) {
    if std::env::var_os("PADADA_DEBUG_TRAY").is_none() {
        return;
    }
    let mut id: NOTIFYICONIDENTIFIER = unsafe { std::mem::zeroed() };
    id.cbSize = std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32;
    id.hWnd = hwnd;
    id.uID = 1;
    let mut rect: windows_sys::Win32::Foundation::RECT = unsafe { std::mem::zeroed() };
    let hr = unsafe { Shell_NotifyIconGetRect(&id, &mut rect) };
    trace(&format!(
        "icon rect hr=0x{hr:08X} {},{},{},{}",
        rect.left, rect.top, rect.right, rect.bottom
    ));
}

fn ensure_icon(
    hwnd: HWND,
    icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    visible: bool,
    ready: &AtomicBool,
) -> bool {
    let data = notify_data(hwnd, icon);
    unsafe {
        if !visible {
            Shell_NotifyIconW(NIM_DELETE, &data);
            ready.store(false, Ordering::Release);
            return false;
        }
        if icon.is_null() {
            trace("icon is null");
            ready.store(false, Ordering::Release);
            return false;
        }
        let modify = Shell_NotifyIconW(NIM_MODIFY, &data);
        let modify_err = GetLastError();
        trace(&format!("NIM_MODIFY={modify} err={modify_err} icon={icon:?}"));
        if modify != 0 {
            ready.store(true, Ordering::Release);
            return true;
        }
        let mut add = Shell_NotifyIconW(NIM_ADD, &data);
        let mut add_err = GetLastError();
        trace(&format!("NIM_ADD={add} err={add_err}"));
        if add == 0 {
            let fallback = tray_icon::system_icon();
            if !fallback.is_null() {
                let mut retry = data;
                retry.hIcon = fallback;
                add = Shell_NotifyIconW(NIM_ADD, &retry);
                add_err = GetLastError();
                trace(&format!("NIM_ADD fallback={add} err={add_err} icon={fallback:?}"));
            }
        }
        let ok = add != 0;
        ready.store(ok, Ordering::Release);
        if ok {
            trace_icon_rect(hwnd);
        }
        ok
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let created = TASKBAR_CREATED.load(Ordering::Relaxed);
    if created != 0 && msg == created {
        PostMessageW(hwnd, WM_TRAY_RECREATE, 0, 0);
        return 0;
    }
    if msg == CALLBACK_MSG {
        let mouse = lparam as u32;
        // 单击 / 右键都开菜单；不再单独绑双击——第一下会先开菜单，第二下通常
        // 被菜单吃掉，实测不可靠。设置入口统一走菜单里的「设置」。
        if mouse == WM_LBUTTONUP || mouse == WM_RBUTTONUP {
            show_menu(hwnd);
        }
        return 0;
    }
    if msg == WM_COMMAND {
        let id = (wparam & 0xffff) as usize;
        let action = match id {
            ID_SHOT => Some(TrayAction::Screenshot),
            ID_FULL => Some(TrayAction::CaptureFullScreen),
            ID_QR => Some(TrayAction::QrCode),
            ID_RECORD => Some(TrayAction::Record),
            ID_CLIP => Some(TrayAction::ClipboardImage),
            ID_HISTORY => Some(TrayAction::History),
            ID_SETTINGS => Some(TrayAction::Settings),
            ID_QUIT => Some(TrayAction::Quit),
            ID_TRANSLATE => Some(TrayAction::TranslateShot),
            ID_COMPARE => Some(TrayAction::CompareSideBySide),
            ID_SCROLL => Some(TrayAction::ScrollCapture),
            ID_OCR => Some(TrayAction::OcrExtract),
            ID_CREDENTIAL => Some(TrayAction::CredentialShot),
            ID_STEPS => Some(TrayAction::StepShot),
            ID_CHAT_STITCH => Some(TrayAction::ChatStitch),
            ID_UPLOAD_AFTER => Some(TrayAction::UploadAfterShot),
            _ => None,
        };
        if let Some(action) = action {
            send_action(hwnd, action);
        }
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn send_action(hwnd: HWND, action: TrayAction) {
    unsafe {
        let raw = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
            hwnd,
            windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
        );
        if raw != 0 {
            let slot = &*(raw as *const TraySlot);
            let _ = slot.tx.send(action);
            (slot.wake)();
        }
    }
}

unsafe fn show_menu(hwnd: HWND) {
    let menu = current_menu();
    if menu.is_null() {
        return;
    }
    let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(
        menu,
        TPM_BOTTOMALIGN | TPM_LEFTALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        std::ptr::null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
}

/// 菜单句柄只在托盘线程上读写，窗口过程也在这条线程上，用一个静态即可。
fn current_menu() -> HMENU {
    MENU.with(|m| *m.borrow())
}

thread_local! {
    static MENU: std::cell::RefCell<HMENU> = std::cell::RefCell::new(std::ptr::null_mut());
}
