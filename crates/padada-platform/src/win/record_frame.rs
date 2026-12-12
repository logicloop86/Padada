//! 录制区红虚线框：独立透明点击穿透置顶层（Windows 原生）。
//!
//! - `WS_EX_LAYERED` + 颜色键：只显示红色虚线，其余像素全透明。
//! - `WS_EX_TRANSPARENT` + `WS_EX_NOACTIVATE`：点击穿透、不抢焦点。
//! - `WDA_EXCLUDEFROMCAPTURE`：不进入屏幕抓取 / 录制。
//!
//! 线程持有一条消息循环；`RecordFrame` 只保存 HWND，Drop 时发 WM_CLOSE 并 join。

use std::ffi::c_void;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetStockObject,
    Rectangle, SelectObject, SetBkMode, HDC, NULL_BRUSH, PAINTSTRUCT, PS_DASH, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    PostMessageW, PostQuitMessage, RegisterClassW, SetLayeredWindowAttributes, SetWindowDisplayAffinity, ShowWindow,
    TranslateMessage, LWA_COLORKEY, SW_SHOWNOACTIVATE, WDA_EXCLUDEFROMCAPTURE,
    WM_CLOSE, WM_ERASEBKGND, WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::api::RecordRegion;

pub struct RecordFrame {
    hwnd: isize,
    thread: Option<JoinHandle<()>>,
}

impl Drop for RecordFrame {
    fn drop(&mut self) {
        unsafe {
            PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// 在录制区外沿显示红虚线框。失败返回 None（录制本身不受影响）。
pub fn show(region: RecordRegion) -> Option<RecordFrame> {
    let (tx, rx) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("padada-record-frame".into())
        .spawn(move || run(region, tx))
        .ok()?;
    match rx.recv_timeout(std::time::Duration::from_secs(2)) {
        Ok(hwnd) if hwnd != 0 => Some(RecordFrame {
            hwnd,
            thread: Some(thread),
        }),
        _ => {
            let _ = thread.join();
            None
        }
    }
}

fn run(region: RecordRegion, ready: mpsc::Sender<isize>) {
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class_name: Vec<u16> = "PadadaRecordFrame\0".encode_utf16().collect();
        let class = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            lpszClassName: class_name.as_ptr(),
            // 黑色背景 = 颜色键透明；真正的边框在 WM_PAINT 里画。
            hbrBackground: CreateSolidBrush(0),
            ..std::mem::zeroed()
        };
        RegisterClassW(&class);
        let margin = 0i32;
        let width = region.width as i32 + margin * 2;
        let height = region.height as i32 + margin * 2;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            region.x - margin,
            region.y - margin,
            width,
            height,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            let _ = ready.send(0);
            return;
        }
        let _ = SetLayeredWindowAttributes(hwnd, 0, 0, LWA_COLORKEY);
        // 不进入抓屏/录制；旧系统不支持时忽略。调试时可用
        // PADADA_DEBUG_FRAME_VISIBLE=1 临时允许截屏拍到边框，便于 UI 复核。
        let debug_visible = cfg!(debug_assertions)
            && std::env::var("PADADA_DEBUG_FRAME_VISIBLE").ok().as_deref() == Some("1");
        let affinity = if debug_visible {
            0 // WDA_NONE（仅 dev 构建、且显式 =1）
        } else {
            WDA_EXCLUDEFROMCAPTURE
        };
        let _ = SetWindowDisplayAffinity(hwnd, affinity);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if ready.send(hwnd as isize).is_err() {
            DestroyWindow(hwnd);
            return;
        }
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_CLOSE => {
            DestroyWindow(hwnd);
            // 消息循环必须收到 WM_QUIT 才会返回，否则 Drop 里 join 会卡住 UI 线程。
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint(hwnd: HWND, hdc: HDC) {
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    // 先铺黑（颜色键透明），再画红虚线。
    let black = CreateSolidBrush(0);
    FillRect(hdc, &rc, black);
    DeleteObject(black);

    let pen = CreatePen(PS_DASH, 1, 0x0000FF); // COLORREF RGB(255,0,0)
    let old_pen = SelectObject(hdc, pen);
    let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    SetBkMode(hdc, TRANSPARENT as i32);
    // 边线在录制区内侧 2px；靠 WDA_EXCLUDEFROMCAPTURE 保证不会进入成片。
    Rectangle(hdc, 2, 2, rc.right - 2, rc.bottom - 2);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    DeleteObject(pen);
}

// 避免 c_void 未使用告警（windows-sys 句柄类型在部分版本用它）。
#[allow(dead_code)]
type _Handle = *mut c_void;
