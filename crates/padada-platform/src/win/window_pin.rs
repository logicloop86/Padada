//! 跨虚拟桌面贴图（Windows）。
//!
//! 优先走 Windows 11 24H2+ 的 IVirtualDesktopPinnedApps（winvd），这是系统
//! 原生「在所有桌面显示」；失败时退回公开的 IVirtualDesktopManager：轮询前台
//! 窗口所在桌面，把贴图窗口搬过去，效果是「跟随当前桌面」。
//!
//! Windows 7 没有虚拟桌面，CoCreateInstance 会失败，返回 Unsupported；
//! 贴图仍保持置顶，不影响原有功能。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use windows::core::GUID;
use windows::Win32::Foundation::HWND as HWND62;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow};
use windows052::Win32::Foundation::HWND as HWND52;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowLongPtrW, SetLayeredWindowAttributes, SetWindowLongPtrW, LWA_ALPHA,
};

use crate::api::{Capability, PlatformError, WindowPinBackend};

pub struct WinWindowPin;

impl WindowPinBackend for WinWindowPin {
    fn supported(&self) -> bool {
        true
    }

    fn set_alpha(&self, title: &str, alpha: f32) -> Result<(), PlatformError> {
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let raw = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
        if raw.is_null() {
            return Err(PlatformError::Failed(anyhow::Error::msg("窗口尚未创建，稍后重试")));
        }
        unsafe {
            let ex = GetWindowLongPtrW(raw, -20);
            SetWindowLongPtrW(raw, -20, ex | 0x0008_0000); // WS_EX_LAYERED
            let a = (alpha.clamp(0.2, 1.0) * 255.0) as u8;
            SetLayeredWindowAttributes(raw, 0, a, LWA_ALPHA);
        }
        Ok(())
    }

    fn set_pinned(&self, title: &str, pinned: bool) -> Result<(), PlatformError> {
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let raw = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
        if raw.is_null() {
            return Err(PlatformError::Failed(anyhow::Error::msg(
                "窗口尚未创建，稍后重试",
            )));
        }
        let addr = raw as isize;

        if !pinned {
            if let Some(stop) = followers()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&addr)
            {
                stop.store(true, Ordering::SeqCst);
            }
            let _ = winvd::unpin_window(HWND52(addr));
            return Ok(());
        }

        // 1) Windows 11 24H2+：原生 pin。
        // 调试/兜底：PADADA_FORCE_VD_FOLLOW=1 强制走公开接口的跟随方案。
        let force_follow = std::env::var_os("PADADA_FORCE_VD_FOLLOW").is_some();
        if !force_follow && winvd::pin_window(HWND52(addr)).is_ok() {
            if let Some(stop) = followers()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&addr)
            {
                stop.store(true, Ordering::SeqCst);
            }
            return Ok(());
        }

        // 2) Windows 10 / 旧版 Windows 11：用公开接口让窗口跟随当前桌面。
        if create_manager().is_err() {
            return Err(PlatformError::Unsupported(Capability::WindowPin));
        }
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut map = followers().lock().unwrap_or_else(|e| e.into_inner());
            if let Some(old) = map.insert(addr, stop.clone()) {
                old.store(true, Ordering::SeqCst);
            }
        }
        std::thread::spawn(move || follow_current_desktop(addr, stop));
        Ok(())
    }
}

static FOLLOWERS: OnceLock<Mutex<HashMap<isize, Arc<AtomicBool>>>> = OnceLock::new();

fn followers() -> &'static Mutex<HashMap<isize, Arc<AtomicBool>>> {
    FOLLOWERS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn create_manager() -> Result<IVirtualDesktopManager, PlatformError> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL)
            .map_err(|_| PlatformError::Unsupported(Capability::WindowPin))
    }
}

fn follow_current_desktop(addr: isize, stop: Arc<AtomicBool>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Ok(manager) = create_manager() else {
        followers()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&addr);
        return;
    };
    let pin = HWND62(addr as *mut core::ffi::c_void);

    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let alive = unsafe { IsWindow(Some(pin)) }.as_bool();
        if !alive {
            break;
        }
        if let Some(desktop) = current_desktop(&manager) {
            let on_current = unsafe { manager.IsWindowOnCurrentVirtualDesktop(pin) }
                .map(|b| b.as_bool())
                .unwrap_or(false);
            if !on_current {
                let _ = unsafe { manager.MoveWindowToDesktop(pin, &desktop) };
            }
        }
        std::thread::sleep(Duration::from_millis(400));
    }

    followers()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&addr);
}

/// 前台窗口总在当前桌面；用它反查当前桌面的 GUID。
fn current_desktop(manager: &IVirtualDesktopManager) -> Option<GUID> {
    let fg = unsafe { GetForegroundWindow() };
    if fg.0.is_null() {
        return None;
    }
    // 切换桌面瞬间前台窗口可能还在旧桌面，等它落到当前桌面再取 GUID。
    let on_current = unsafe { manager.IsWindowOnCurrentVirtualDesktop(fg) }
        .map(|b| b.as_bool())
        .unwrap_or(false);
    if !on_current {
        return None;
    }
    unsafe { manager.GetWindowDesktopId(fg) }.ok()
}
