//! 指针所在显示器（macOS 实现）。
//!
//! `CGEventGetLocation(CGEventCreate(NULL))` 返回**逻辑点**，与
//! `CGDisplayBounds` 同一坐标空间，因此可以直接和 [`MonitorInfo::bounds`] 比。
//!
//! 为什么不用 `NSEvent.mouseLocation`：它是**左下原点**、y 轴朝上，
//! 与我们的左上原点、y 轴朝下相反，用一次就多一处翻转换算。
//! CoreGraphics 与我们的坐标系天然一致，故优先。

use capcap_core::Pt;

use crate::api::{monitor_at, MonitorInfo, PointerBackend};

pub struct MacPointer;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    /// 传 NULL 拿一个"当前状态"事件，用于读全局指针位置。
    fn CGEventCreate(source: *const std::ffi::c_void) -> *mut std::ffi::c_void;
    fn CGEventGetLocation(event: *mut std::ffi::c_void) -> CGPoint;
    fn CFRelease(cf: *const std::ffi::c_void);
}

impl PointerBackend for MacPointer {
    fn pointer_monitor(&self, monitors: &[MonitorInfo]) -> Option<MonitorInfo> {
        let ev = unsafe { CGEventCreate(std::ptr::null()) };
        if ev.is_null() {
            return None;
        }
        let p = unsafe { CGEventGetLocation(ev) };
        unsafe { CFRelease(ev) };
        monitor_at(monitors, Pt::new(p.x as f32, p.y as f32)).cloned()
    }
}
