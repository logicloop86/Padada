//! Windows 通知区域图标。
//!
//! 菜单只含现在能做的三项：截图、设置、退出。点图标弹出菜单，
//! 和 padada 把菜单挂在状态栏按钮上是同一件事。
//!
//! 图标线程自己跑消息循环，主线程只发「显示 / 隐藏」。

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DispatchMessageW, GetCursorPos, GetMessageW, LoadIconW, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SetForegroundWindow, SetTimer,
    TrackPopupMenu, TranslateMessage, GetSystemMetrics, HMENU, ICONINFO, MF_SEPARATOR, MF_STRING,
    MSG, SM_CXSMICON, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    WM_COMMAND, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

use crate::api::tray::{
    connected_tray_with_kick, TrayAction, TrayBackend, TrayCommand, TrayControl, TrayLabels,
};

const ID_SHOT: usize = 1;
const ID_FULL: usize = 2;
const ID_MERGE: usize = 3;
const ID_QR: usize = 4;
const ID_UPLOAD: usize = 5;
const ID_RECORD: usize = 6;
const ID_CLIP: usize = 7;
const ID_HISTORY: usize = 8;
const ID_SETTINGS: usize = 9;
const ID_QUIT: usize = 10;
const CALLBACK_MSG: u32 = 0x8000;
/// 主线程发来显隐指令时，用这条消息把阻塞的 `GetMessage` 叫醒。
const WM_TRAY_CMD: u32 = 0x8001;
/// 加图标失败后的重试定时器（Explorer 尚未就绪时 NIM_ADD 会失败）。
const RETRY_TIMER: usize = 0x8002;
/// Explorer 重启后 `TaskbarCreated` 广播：把图标重新加回去。
const WM_TRAY_RECREATE: u32 = 0x8003;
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

    fn spawn(
        &self,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> (TrayControl, Receiver<TrayAction>) {
        let (cmd_tx, cmd_rx) = channel::<TrayCommand>();
        let (ev_tx, ev_rx) = channel::<TrayAction>();
        let slot = Arc::new(AtomicIsize::new(0));
        let posted = slot.clone();
        let kick = Arc::new(move || {
            let h = posted.load(Ordering::Acquire);
            if h != 0 {
                unsafe { PostMessageW(h as HWND, WM_TRAY_CMD, 0, 0) };
            }
        });
        let icon_ready = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let ready = icon_ready.clone();
        thread::Builder::new()
            .name("padada-tray".into())
            .spawn(move || tray_thread(cmd_rx, ev_tx, wake, slot, ready))
            .ok();
        (connected_tray_with_kick(cmd_tx, kick, icon_ready), ev_rx)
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
    icon_ready: Arc<std::sync::atomic::AtomicBool>,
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
    // 优先用 exe 里嵌的图标资源（系统会按 DPI 选尺寸）；拿不到再退回手绘位图。
    let icon = unsafe {
        let native = app_icon();
        if native.is_null() { brand_icon() } else { native }
    };
    let mut menu: HMENU = std::ptr::null_mut();
    let mut added = false;
    let mut visible = false;
    apply_commands(&cmd_rx, hwnd, icon, &mut menu, &mut visible, &mut added, &icon_ready);
    unsafe {
        let name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
        TASKBAR_CREATED.store(RegisterWindowMessageW(name.as_ptr()), Ordering::Release);
        SetTimer(hwnd, RETRY_TIMER, 1500, None);
    }
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let got = unsafe { GetMessageW(&mut msg, hwnd, 0, 0) };
        if got == 0 || got == -1 {
            break;
        }
        if msg.message == WM_TRAY_CMD {
            apply_commands(&cmd_rx, hwnd, icon, &mut menu, &mut visible, &mut added, &icon_ready);
            continue;
        }
        if msg.message == WM_TRAY_RECREATE {
            // Explorer 重启会把所有托盘图标清掉，必须重新 NIM_ADD。
            added = set_icon(hwnd, icon, visible, false, &icon_ready);
            continue;
        }
        if msg.message == WM_TIMER && msg.wParam == RETRY_TIMER {
            // Explorer 还没就绪时 NIM_ADD 会失败；只要用户要显示，就每 1.5s 重试。
            if visible && !added {
                added = set_icon(hwnd, icon, visible, false, &icon_ready);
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
    added: &mut bool,
    ready: &AtomicBool,
) {
    while let Ok(cmd) = cmd_rx.try_recv() {
        let TrayCommand::SetVisible { visible: next, labels } = cmd;
        *visible = next;
        *menu = rebuild_menu(*menu, &labels);
        MENU.with(|slot| *slot.borrow_mut() = *menu);
        *added = set_icon(hwnd, icon, next, *added, ready);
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
    // 必须是顶层窗口（不能是 HWND_MESSAGE）：Explorer 重启的 `TaskbarCreated` 是
    // 广播消息，消息-only 窗口收不到，托盘图标从此消失。这里建一个 0×0、不可见的
    // 普通顶层窗口，既不上屏，又能收到广播。
    CreateWindowExW(
        0,
        CLASS_NAME.as_ptr(),
        std::ptr::null(),
        0,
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
        append(menu, ID_SHOT, &labels.screenshot);
        append(menu, ID_FULL, &labels.fullscreen);
        append(menu, ID_MERGE, &labels.merge);
        append(menu, ID_QR, &labels.qrcode);
        append(menu, ID_UPLOAD, &labels.upload);
        append(menu, ID_RECORD, &labels.record);
        append(menu, ID_CLIP, &labels.clipboard_image);
        append(menu, ID_HISTORY, &labels.history);
        append(menu, ID_SETTINGS, &labels.settings);
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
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

fn set_icon(
    hwnd: HWND,
    icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    visible: bool,
    added: bool,
    ready: &AtomicBool,
) -> bool {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = CALLBACK_MSG;
    data.hIcon = icon;
    let tip = padada_core::brand::NAME;
    for (i, unit) in tip.encode_utf16().take(127).enumerate() {
        data.szTip[i] = unit;
    }
    unsafe {
        if visible && !added {
            // 只有 Shell_NotifyIcon 真的成功才算「已添加」；
            // 失败（Explorer 未就绪 / UIPI 拦住）时保持 false，交给重试定时器。
            let ok = Shell_NotifyIconW(NIM_ADD, &data) != 0;
            ready.store(ok, Ordering::Release);
            ok
        } else if !visible && added {
            Shell_NotifyIconW(NIM_DELETE, &data);
            ready.store(false, Ordering::Release);
            false
        } else {
            added
        }
    }
}

/// 托盘图标用关于页同一张品牌图，缩到系统小图标的像素尺寸。
///
/// 蒙版必须全 0。`CreateBitmap` 传空指针时位图内容是未初始化的，
/// 托盘会把那些随机位当成透明，图标就发花。
/// exe 里嵌入的图标资源（app.rc 的 `1 ICON`）。
///
/// 系统会按当前 DPI/主题挑尺寸，比自己缩位图更稳；拿不到才退回 `brand_icon`。
unsafe fn app_icon() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    LoadIconW(GetModuleHandleW(std::ptr::null()), 1 as *const u16)
}

unsafe fn brand_icon() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    let side = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) as u32;
    let Some(rgba) = brand_pixels(side) else {
        return std::ptr::null_mut();
    };
    icon_from_bgra(side, &rgba)
}

fn brand_pixels(side: u32) -> Option<Vec<u8>> {
    let src = image::load_from_memory(include_bytes!(
        "../../../padada-ui/assets/brand/app-icon.png"
    ))
    .ok()?;
    let fitted = src.resize_exact(side, side, image::imageops::FilterType::Lanczos3);
    let rgba = fitted.to_rgba8();
    let mut bgra = Vec::with_capacity((side * side * 4) as usize);
    for px in rgba.pixels() {
        let a = px[3] as u16;
        // 托盘要的是预乘 BGRA，否则圆角边缘会出一圈黑边。
        bgra.push((px[2] as u16 * a / 255) as u8);
        bgra.push((px[1] as u16 * a / 255) as u8);
        bgra.push((px[0] as u16 * a / 255) as u8);
        bgra.push(px[3]);
    }
    Some(bgra)
}

unsafe fn icon_from_bgra(side: u32, bgra: &[u8]) -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side as i32,
            biHeight: -(side as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        },
        ..std::mem::zeroed()
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let color = CreateDIBSection(
        std::ptr::null_mut(),
        &mut info,
        DIB_RGB_COLORS,
        &mut bits,
        std::ptr::null_mut(),
        0,
    );
    if color.is_null() || bits.is_null() {
        return std::ptr::null_mut();
    }
    std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
    let mask_stride = ((side as usize + 31) / 32) * 4;
    let mask_bits = vec![0u8; mask_stride * side as usize];
    let mask = CreateBitmap(side as i32, side as i32, 1, 1, mask_bits.as_ptr().cast());
    let icon_info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    };
    let icon = CreateIconIndirect(&icon_info);
    DeleteObject(color);
    DeleteObject(mask);
    icon
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let created = TASKBAR_CREATED.load(Ordering::Relaxed);
    if created != 0 && msg == created {
        // Explorer 重启：请托盘线程把图标加回去。
        PostMessageW(hwnd, WM_TRAY_RECREATE, 0, 0);
        return 0;
    }
    if msg == CALLBACK_MSG {
        let mouse = lparam as u32;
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
            ID_MERGE => Some(TrayAction::MergeImages),
            ID_QR => Some(TrayAction::QrCode),
            ID_UPLOAD => Some(TrayAction::Upload),
            ID_RECORD => Some(TrayAction::Record),
            ID_CLIP => Some(TrayAction::ClipboardImage),
            ID_HISTORY => Some(TrayAction::History),
            ID_SETTINGS => Some(TrayAction::Settings),
            ID_QUIT => Some(TrayAction::Quit),
            _ => None,
        };
        if let Some(action) = action {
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
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn show_menu(hwnd: HWND) {
    let menu = current_menu();
    if menu.is_null() {
        return;
    }
    let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(menu, TPM_BOTTOMALIGN | TPM_LEFTALIGN, pt.x, pt.y, 0, hwnd, std::ptr::null());
    PostMessageW(hwnd, WM_NULL, 0, 0);
}

/// 菜单句柄只在托盘线程上读写，窗口过程也在这条线程上，用一个静态即可。
fn current_menu() -> HMENU {
    MENU.with(|m| *m.borrow())
}

thread_local! {
    static MENU: std::cell::RefCell<HMENU> = std::cell::RefCell::new(std::ptr::null_mut());
}
