//! 跨虚拟桌面贴图（Windows 11）：winvd 封装 IVirtualDesktopPinnedApps。
//!
//! Windows 10 没有这个能力；winvd 在高版本 Windows 11 上可用，
//! 失败时返回 Failed，由 app 层静默降级（贴图仍然置顶可用）。

use windows052::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

use crate::api::{PlatformError, WindowPinBackend};

pub struct WinWindowPin;

impl WindowPinBackend for WinWindowPin {
    fn supported(&self) -> bool {
        true
    }

    fn set_pinned(&self, title: &str, pinned: bool) -> Result<(), PlatformError> {
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
        if hwnd.is_null() {
            return Err(PlatformError::Failed(anyhow::Error::msg(
                "窗口尚未创建，稍后重试",
            )));
        }
        let hwnd = HWND(hwnd as isize);
        let out = if pinned {
            winvd::pin_window(hwnd)
        } else {
            winvd::unpin_window(hwnd)
        };
        out.map_err(|e| PlatformError::Failed(anyhow::Error::msg(format!("{e:?}"))))
    }
}
