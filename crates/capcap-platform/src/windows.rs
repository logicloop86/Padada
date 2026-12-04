//! 顶层窗口枚举：给「悬停自动贴合窗口」用。

use capcap_core::Rect;

#[derive(Clone, Debug)]
pub struct WindowInfo {
    pub rect: Rect,
    pub title: String,
    pub app: String,
}

/// 列出当前可见的顶层窗口，过滤掉没有尺寸的、最小化的、以及本程序自己。
pub fn list_top_windows() -> Vec<WindowInfo> {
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
        let lower_app = app.to_ascii_lowercase();
        if lower_app.contains("ccwin") || title == "ccWin" {
            continue;
        }
        out.push(WindowInfo {
            rect: Rect::new(x, y, width, height),
            title,
            app,
        });
    }
    // 面积小的优先（更可能是用户真正想截的那个浮层），但整体上桌面/全屏窗口排后面
    out.sort_by(|a, b| a.rect.area().partial_cmp(&b.rect.area()).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// 鼠标所在位置命中的最小窗口。
pub fn window_at(windows: &[WindowInfo], p: capcap_core::Pt) -> Option<&WindowInfo> {
    windows.iter().find(|w| w.rect.contains(p))
}