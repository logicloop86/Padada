//! 顶层窗口枚举（Windows 原生实现）。
//!
//! # 为什么不用 xcap
//!
//! `portable::window`（xcap）在 Windows 上给不出可用结果：Chrome、资源管理器、
//! 系统设置这类窗口要么枚举不到，要么拿到 0×0 / 桌面坐标，悬停吸附基本失效。
//! 原生 `EnumWindows` 一次就能拿到句柄、类名、所属进程与 DPI，
//! 也才能表达 xcap 表达不了的三种状态：**本进程自己的窗口**（贴图窗）、
//! **DWM Cloaked**（UWP 挂起 / 不在当前虚拟桌面）、**最小化**。
//!
//! # 坐标单位：物理像素 → 逻辑点
//!
//! [`WindowInfo::rect`] 的契约是**逻辑点**，与 [`MonitorInfo::bounds`] 同一坐标空间
//! （见 `api/types.rs`）。`GetWindowRect` / `DWMWA_EXTENDED_FRAME_BOUNDS` 给的是
//! 物理像素，所以这里按窗口自己的 DPI 折算：`logical = physical / (GetDpiForWindow / 96)`。
//!
//! 这与 `portable/screen.rs` 对显示器做的事完全同构（显示器逻辑原点 = 物理原点 /
//! 该屏 scale），因此窗口矩形与该屏的 [`MonitorInfo::bounds`] 可以直接相减、
//! 直接判命中，上层不需要再做任何换算。
//!
//! # 为什么用 EXTENDED_FRAME_BOUNDS 而不是裸 GetWindowRect
//!
//! Win10/11 的 `GetWindowRect` 含一圈**不可见的缩放边框**（每边约 7px），
//! 直接拿它做吸附，高亮框会比用户看到的窗口大一圈。DWM 的
//! `DWMWA_EXTENDED_FRAME_BOUNDS` 给的才是肉眼所见的那条边；拿不到时回退 `GetWindowRect`。

use std::collections::HashMap;
use std::ffi::c_void;

use padada_core::Rect;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, TRUE};
use windows_sys::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetTopWindow, GetWindow, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, GW_HWNDNEXT, IsIconic, IsWindowVisible,
};

use crate::api::{WindowBackend, WindowInfo};

/// 窗口枚举后端（Windows）。
pub struct WinWindow;

impl WindowBackend for WinWindow {
    fn list_top_windows(&self) -> Vec<WindowInfo> {
        let mut cx = Collector {
            self_pid: std::process::id(),
            apps: HashMap::new(),
            rows: Vec::new(),
        };
        // SAFETY: 回调只在 EnumWindows 内部同步调用；`cx` 活得比这次调用久，
        // 指针仅作为 LPARAM 透传，回调里再转回 `&mut Collector`。
        unsafe {
            EnumWindows(Some(enum_proc), &mut cx as *mut Collector as LPARAM);
        }
        // 按**真实 z 序**排（最前面的在前），因为 `api::window_at` 只认"第一个命中"。
        //
        // 两种直觉都不成立，都是实测出来的：
        // ① 不能按面积排。面积小 ≠ 在前面：被大窗口盖住的资源管理器面积更小，
        //    按面积取第一个命中就把"盖在上面的那个"选丢（2026-12-10 实测：
        //    系统设置压在 dist 资源管理器上，面积法选中背后的资源管理器，
        //    而 WindowFromPoint 给的是设置窗）。
        // ② 也不能直接信 `EnumWindows` 的枚举顺序。它在文档里没有"按 z 序"的承诺，
        //    这台机器上第一个返回的 WindowsTerminal 其实被 Chrome 压在下面
        //    （WindowFromPoint 在同一坐标给的是 Chrome）。
        // 所以另外走一遍 `GetTopWindow` + `GW_HWNDNEXT` 拿真正的 z 序当排序键。
        let mut rows = cx.rows;
        let rank = z_order_rank();
        rows.sort_by_key(|(hwnd, _)| rank.get(hwnd).copied().unwrap_or(usize::MAX));
        let rows: Vec<WindowInfo> = rows.into_iter().map(|(_, info)| info).collect();
        debug_dump(&rows);
        rows
    }
}

/// 顶层窗口的 z 序排名：0 = 最前面。
///
/// 用 `GetTopWindow(NULL)` 从 z 序顶端开始，沿 `GW_HWNDNEXT` 往下走。
/// 只用来给枚举结果排序，不做任何取舍——取舍条件全部在 [`inspect`] 里。
fn z_order_rank() -> HashMap<HWND, usize> {
    let mut rank = HashMap::new();
    // SAFETY: 只读遍历窗口链；句柄由系统给出，本函数不解引用。
    unsafe {
        let mut hwnd = GetTopWindow(std::ptr::null_mut());
        let mut i = 0usize;
        // 上限只是防意外死循环的保险丝，正常桌面窗口数远小于它。
        while !hwnd.is_null() && i < 8192 {
            rank.insert(hwnd, i);
            hwnd = GetWindow(hwnd, GW_HWNDNEXT);
            i += 1;
        }
    }
    rank
}

/// 枚举过程中的收集器。
struct Collector {
    /// 本进程 PID：贴图窗、设置窗都在这个进程里，必须全部滤掉。
    self_pid: u32,
    /// PID → exe 名。同一进程往往有多个顶层窗口，不缓存就要重复 OpenProcess。
    apps: HashMap<u32, String>,
    rows: Vec<(HWND, WindowInfo)>,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> windows_sys::core::BOOL {
    // SAFETY: lparam 来自上面的 `&mut cx as *mut Collector as LPARAM`，
    // 与 EnumWindows 是同步调用关系，不存在悬垂。
    let cx = unsafe { &mut *(lparam as *mut Collector) };
    if let Some(info) = inspect(hwnd, cx) {
        cx.rows.push((hwnd, info));
    }
    // 返回 TRUE 继续枚举；即使中途失败也要把已经收到的给出去。
    TRUE
}

/// 单个窗口 → [`WindowInfo`]；不满足条件返回 `None`。
fn inspect(hwnd: HWND, cx: &mut Collector) -> Option<WindowInfo> {
    // SAFETY: 全是只读查询，句柄来自 EnumWindows，本次回调内有效。
    unsafe {
        // 1) 不可见 / 最小化：屏幕上根本看不到，吸附到它会莫名其妙。
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return None;
        }

        // 2) 本进程：贴图窗是置顶的，不滤掉的话框选会一直吸附到自己身上。
        let mut pid: u32 = 0;
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 || pid == 0 || pid == cx.self_pid {
            return None;
        }

        // 3) DWM Cloaked：UWP 挂起的窗口、以及不在当前虚拟桌面上的窗口。
        //    这两类"逻辑上存在、屏幕上没有"，只有 DWM 知道。
        let mut cloaked: i32 = 0;
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut i32 as *mut c_void,
            std::mem::size_of::<i32>() as u32,
        );
        if hr >= 0 && cloaked != 0 {
            return None;
        }

        // 4) 桌面 / 任务栏：它们是全屏窗口，吸附上去等于"整屏"，
        //    会把"点桌面 = 全屏截图"这条既有交互变成"选中 Program Manager"。
        if is_shell_window(hwnd) {
            return None;
        }

        let mut r: RECT = std::mem::zeroed();
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut r as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        );
        if hr < 0 || r.right <= r.left || r.bottom <= r.top {
            // 老系统 / 个别窗口 DWM 不认，退回裸窗口矩形。
            if GetWindowRect(hwnd, &mut r) == 0 {
                return None;
            }
        }
        let (pw, ph) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        if pw <= 0.0 || ph <= 0.0 {
            return None;
        }

        // 5) 物理像素 → 逻辑点。DPI 读不到（0）或离谱时按 1.0，宁可差在精度、
        //    也不能让 rect 变成 NaN / 负数。
        let scale = match GetDpiForWindow(hwnd) {
            0 => 1.0,
            dpi => {
                let s = dpi as f32 / 96.0;
                if (0.5..=4.0).contains(&s) {
                    s
                } else {
                    1.0
                }
            }
        };
        let rect = Rect::new(
            r.left as f32 / scale,
            r.top as f32 / scale,
            pw / scale,
            ph / scale,
        );
        // 与 portable 同一门槛：太小的都是浮动提示/输入法候选之类，不该吸附。
        if rect.w < 48.0 || rect.h < 48.0 {
            return None;
        }

        let app = cx
            .apps
            .entry(pid)
            .or_insert_with(|| process_name(pid))
            .clone();
        Some(WindowInfo {
            rect,
            title: window_title(hwnd),
            app,
        })
    }
}

/// 类名是否属于"桌面外壳"（桌面、任务栏、任务视图）。
///
/// 用类名而不是标题：这三者的标题会被系统本地化（"Program Manager" / "程序管理器"），
/// 按标题匹配在中文系统上就漏了。类名是稳定的。
fn is_shell_window(hwnd: HWND) -> bool {
    const SHELL_CLASSES: &[&str] = &[
        "Progman",                // 桌面（Win7 起）
        "WorkerW",                // 桌面壁纸层（Win10 拆成了独立窗口）
        "Shell_TrayWnd",          // 主任务栏
        "Shell_SecondaryTrayWnd", // 副屏任务栏
        "MultitaskingViewFrame",  // 任务视图
        "ForegroundStaging",      // 切桌面时的临时宿主
    ];
    let mut buf = [0u16; 64];
    // SAFETY: 写入固定长度栈缓冲，长度按元素个数传。
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 0 {
        return false;
    }
    let name = String::from_utf16_lossy(&buf[..n as usize]);
    SHELL_CLASSES.iter().any(|c| c.eq_ignore_ascii_case(&name))
}

/// 窗口标题。空标题不视为错误：浮层/无边框窗口本来就没标题，
/// 界面会显示兜底文案「窗口」（见 `ui/overlay.rs`）。
fn window_title(hwnd: HWND) -> String {
    // SAFETY: 先问长度再按长度读，缓冲由本函数持有。
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

/// 进程 exe 名（`chrome.exe` → `chrome`）。拿不到就返回空串，不 panic。
///
/// 用 `PROCESS_QUERY_LIMITED_INFORMATION`：对高权限进程（任务管理器、系统设置）
/// 也能读，`PROCESS_QUERY_INFORMATION` 反而会被拒绝。
fn process_name(pid: u32) -> String {
    // SAFETY: 句柄用完立刻关；失败路径都不解引用。
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if ok == 0 || size == 0 {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        path.rsplit(['\\', '/'])
            .next()
            .map(|file| file.trim_end_matches(".exe").to_string())
            .unwrap_or_default()
    }
}

/// 调试输出：`PADADA_DEBUG_WINDOWS=1` 时把枚举结果打到 stderr。
///
/// 存在理由：窗口吸附的验收要拿「我方逻辑点」和「系统物理像素 ÷ DPI」对账，
/// 没有这条输出就只能靠肉眼看高亮框，差 2px 根本看不出来。
fn debug_dump(rows: &[WindowInfo]) {
    if std::env::var_os("PADADA_DEBUG_WINDOWS").is_none() {
        return;
    }
    eprintln!("[windows] {} 个可吸附窗口", rows.len());
    for w in rows {
        eprintln!(
            "[windows] {:.1},{:.1} {:.1}x{:.1} | {} | {}",
            w.rect.x, w.rect.y, w.rect.w, w.rect.h, w.app, w.title
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 冒烟：枚举本身不能 panic，也不能给出 NaN / 负尺寸 / 小于门槛的窗口。
    ///
    /// 不断言"非空"：无桌面会话（服务、CI）里枚举结果本来就可以是 0 个，
    /// 断言非空会让测试变成"看机器心情"。要看具体窗口时加
    /// `PADADA_DEBUG_WINDOWS=1`，枚举结果会打到 stderr。
    #[test]
    fn enumeration_is_well_formed() {
        let rows = WinWindow.list_top_windows();
        for w in &rows {
            assert!(
                w.rect.w.is_finite() && w.rect.h.is_finite(),
                "尺寸必须是有限值: {:?}",
                w.rect
            );
            assert!(w.rect.w >= 48.0 && w.rect.h >= 48.0, "低于门槛: {:?}", w.rect);
            assert!(
                w.rect.x.is_finite() && w.rect.y.is_finite(),
                "原点必须是有限值: {:?}",
                w.rect
            );
        }
    }
}