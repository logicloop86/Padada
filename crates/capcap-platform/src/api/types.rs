//! 跨平台数据类型。
//!
//! 铁律：所有平台都只往这些结构里填值，**不允许某个平台自定义自己的
//! Monitor / Window 类型**。一旦各平台自定义类型，上层就被迫写两套逻辑，
//! 前面所有抽象全部作废。

use capcap_core::Rect;
use image::RgbaImage;

/// 单台显示器。
#[derive(Clone, Debug)]
pub struct MonitorInfo {
    /// 物理像素矩形，原点可能是负数（左侧/上方还有副屏时）
    pub bounds: Rect,
    /// 缩放因子，Retina 为 2.0
    pub scale: f32,
    pub primary: bool,
    pub name: String,
}

/// 一次「全屏冻结帧」的结果。
pub struct Snapshot {
    /// 覆盖整个虚拟桌面的图像，像素 (0,0) 对应 `bounds.x, bounds.y`
    pub image: RgbaImage,
    pub bounds: Rect,
    pub monitors: Vec<MonitorInfo>,
}

/// 顶层窗口，供「悬停自动贴合窗口」使用。
#[derive(Clone, Debug)]
pub struct WindowInfo {
    pub rect: Rect,
    pub title: String,
    pub app: String,
}

/// 屏幕坐标点所在的显示器。
pub fn monitor_at(monitors: &[MonitorInfo], p: capcap_core::Pt) -> Option<&MonitorInfo> {
    monitors.iter().find(|m| m.bounds.contains(p))
}

/// 鼠标所在位置命中的窗口。
///
/// 调用方需保证 `windows` 已按面积升序排列，此时第一个命中即为最小窗口
/// （更可能是用户真正想截的那个浮层）。
pub fn window_at(windows: &[WindowInfo], p: capcap_core::Pt) -> Option<&WindowInfo> {
    windows.iter().find(|w| w.rect.contains(p))
}

// 授权项与状态是纯数据，定义在 `capcap-core`，这里只为方便 `use crate::api::...` 再导出。
pub use capcap_core::{PermissionKind, PermissionState};

/// 本地日历时间（墙上时钟）。文件名模板的 `{date}` / `{time}` 用它。
///
/// 不含时区信息：跨平台各取各的本地时间语义，不为"UTC 一致性"牺牲用户预期。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CivilTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl CivilTime {
    /// `yymmdd`（真机 `{date}` 就是这个形状：261205）
    pub fn date_stamp(&self) -> String {
        format!("{:02}{:02}{:02}", self.year % 100, self.month, self.day)
    }

    /// `hhmmss`（真机 `{time}`）
    pub fn time_stamp(&self) -> String {
        format!("{:02}{:02}{:02}", self.hour, self.minute, self.second)
    }
}
