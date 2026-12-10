//! 剪贴板监听（Windows）：`AddClipboardFormatListener` + 阻塞消息循环。
//!
//! 内容没变时线程睡在 `GetMessage` 里，不再每 900ms `OpenClipboard`。
//! 复制图片时本进程自己的写入也会触发通知，差分逻辑会把它滤掉。

use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::DataExchange::AddClipboardFormatListener;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    TranslateMessage, HWND_MESSAGE, MSG, WM_CLIPBOARDUPDATE, WNDCLASSW,
};

use crate::portable::clipboard_watch::{run_poll_loop, ClipboardWatchEvent, WatchState};

static CLASS_NAME: [u16; 16] = utf16(b"PadadaClipboard");

const fn utf16(bytes: &[u8]) -> [u16; 16] {
    let mut out = [0u16; 16];
    let mut i = 0;
    while i < bytes.len() {
        out[i] = bytes[i] as u16;
        i += 1;
    }
    out
}

pub fn spawn(wake: Arc<dyn Fn() + Send + Sync>) -> Receiver<ClipboardWatchEvent> {
    let (tx, rx) = channel();
    thread::Builder::new()
        .name("padada-clipboard".into())
        .spawn(move || {
            if !listen(tx.clone(), &wake) {
                run_poll_loop(tx, wake);
            }
        })
        .ok();
    rx
}

/// 成功则一直阻塞，不返回。窗口或监听注册失败时返回 false，调用方改走轮询。
fn listen(tx: std::sync::mpsc::Sender<ClipboardWatchEvent>, wake: &Arc<dyn Fn() + Send + Sync>) -> bool {
    let hwnd = unsafe { create_window() };
    if hwnd.is_null() {
        return false;
    }
    if unsafe { AddClipboardFormatListener(hwnd) } == 0 {
        return false;
    }
    let mut state = WatchState::new();
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let got = unsafe { GetMessageW(&mut msg, hwnd, 0, 0) };
        if got == 0 || got == -1 {
            return true;
        }
        if msg.message == WM_CLIPBOARDUPDATE {
            if let Some(ev) = state.poll() {
                if tx.send(ev).is_err() {
                    return true;
                }
                wake();
            }
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn create_window() -> HWND {
    let instance = GetModuleHandleW(std::ptr::null());
    let class = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME.as_ptr(),
        ..std::mem::zeroed()
    };
    RegisterClassW(&class);
    CreateWindowExW(
        0,
        CLASS_NAME.as_ptr(),
        std::ptr::null(),
        0,
        0,
        0,
        0,
        0,
        HWND_MESSAGE,
        std::ptr::null_mut(),
        instance,
        std::ptr::null(),
    )
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
