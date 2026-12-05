//! 指针所在显示器（Windows 实现）。
//!
//! # 单位为什么要绕一圈
//!
//! `GetCursorPos` 返回**物理像素**（虚拟桌面物理坐标）。
//! 而 [`MonitorInfo::bounds`] 是逻辑点（见 `portable/screen.rs` 的单位表）。
//! 多屏不同 DPI 时"逻辑坐标"没有全局唯一解，所以不能简单除一个全局倍率。
//!
//! 做法：把每块屏的**逻辑 bounds 乘回它自己的 scale**，得到该屏的物理矩形，
//! 再判断物理光标落在哪个物理矩形里。这是唯一不会在
//! "2K 主屏 + 1080p 副屏"这类组合上错的方法。

use capcap_core::Pt;

use crate::api::{monitor_at, MonitorInfo, PointerBackend};

pub struct WinPointer;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
extern "system" {
    fn GetCursorPos(p: *mut Point) -> i32;
}

impl PointerBackend for WinPointer {
    fn pointer_monitor(&self, monitors: &[MonitorInfo]) -> Option<MonitorInfo> {
        let mut p = Point::default();
        if unsafe { GetCursorPos(&mut p) } == 0 {
            return None;
        }
        let cx = p.x as f32;
        let cy = p.y as f32;

        // 先按物理矩形精确匹配。
        for m in monitors {
            let s = if m.scale > 0.0 { m.scale } else { 1.0 };
            let (x0, y0) = (m.bounds.x * s, m.bounds.y * s);
            let (x1, y1) = (x0 + m.bounds.w * s, y0 + m.bounds.h * s);
            if cx >= x0 && cx < x1 && cy >= y0 && cy < y1 {
                return Some(m.clone());
            }
        }
        // 兜底：scale 报得不准时按逻辑点再试一次，仍不行就用主屏。
        monitor_at(monitors, Pt::new(cx, cy))
            .cloned()
            .or_else(|| monitors.iter().find(|m| m.primary).cloned())
    }
}
