//! 顶层窗口枚举的可移植实现（基于 `xcap`）。
//!
//! Windows 与 macOS 共用这一份代码。

use padada_core::Rect;

use crate::api::{WindowBackend, WindowInfo};

/// 跨平台窗口枚举后端。
pub struct PortableWindow;

impl WindowBackend for PortableWindow {
    /// 列出当前可见的顶层窗口，过滤掉没有尺寸的、最小化的、以及本程序自己。
    fn list_top_windows(&self) -> Vec<WindowInfo> {
        let mut out = Vec::new();
        let Ok(list) = xcap::Window::all() else {
            return out;
        };
        for w in list {
            let x = w.x().unwrap_or(0) as f32;
            let y = w.y().unwrap_or(0) as f32;
            let width = w.width().unwrap_or(0) as f32;
            let height = w.height().unwrap_or(0) as f32;
            if width < 48.0 || height < 48.0 {
                continue;
            }
            if w.is_minimized().unwrap_or(false) {
                continue;
            }
            let title = w.title().unwrap_or_default();
            let app = w.app_name().unwrap_or_default();
            if is_self_window(&app, &title) {
                continue;
            }
            out.push(WindowInfo {
                rect: Rect::new(x, y, width, height),
                title,
                app,
            });
        }
        // 面积小的排前面：更可能是用户真正想截的那个浮层。
        // xcap 在 macOS 上拿不到可靠的 z 序，只能这样近似（Windows 走
        // `win::window` 的 z 序，不经过这里）。
        out.sort_by(|a, b| {
            a.rect
                .area()
                .partial_cmp(&b.rect.area())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        out
    }
}

/// 过滤本程序自己的窗口，避免框选时吸附到自己。
fn is_self_window(app: &str, title: &str) -> bool {
    app.to_ascii_lowercase().contains(&padada_core::brand::NAME.to_ascii_lowercase())
        || title == padada_core::brand::NAME
}
