//! 跨平台数据类型。
//!
//! 铁律：所有平台都只往这些结构里填值，**不允许某个平台自定义自己的
//! Monitor / Window 类型**。一旦各平台自定义类型，上层就被迫写两套逻辑，
//! 前面所有抽象全部作废。

use padada_core::Rect;
use image::RgbaImage;

/// 单台显示器。
///
/// # `bounds` 的单位是**逻辑点**，不是物理像素
///
/// 这个语义是全项目的地基，定错过一次，代价是"框选窗口只盖住半个屏幕"。
///
/// 依据：
/// - macOS 的 `CGDisplayBounds` 返回 points；`CGDisplayPixelsWide` 才是像素。
///   两者在 Retina 屏上差 scale 倍，在这台接了 1440×900 副屏的机器上相等（都是 1x）。
/// - Windows 的 `dmPelsWidth` 返回物理像素（winit 的坐标空间也是物理像素经 DPI 换算后的
///   逻辑单位）。
/// - egui 的所有几何（`Pos2` / `InnerSize` / `OuterPosition`）都是逻辑点。
///
/// 所以平台后端用 [`BoundsUnit`] 声明自己给的是哪一种，由 `portable/screen.rs`
/// 统一折算成逻辑点。**上层（app / ui）永远看到的是逻辑点，不需要也不允许
/// 再拿 `pixels_per_point` 除一次。**
#[derive(Clone, Debug)]
pub struct MonitorInfo {
    /// 逻辑点矩形，原点可能是负数（左侧/上方还有副屏时）
    pub bounds: Rect,
    /// 逻辑点 → 物理像素的倍率（Retina 为 2.0）。抓图与画质用它，几何不用它。
    pub scale: f32,
    pub primary: bool,
    pub name: String,
}

/// 后端给出的 `MonitorInfo.bounds` 用的是哪种单位。
///
/// 由各平台后端自己声明，`portable/screen.rs` 据此归一。
/// 放在 api 层而不是各平台各写一遍判断——那会违反"接口零 cfg"。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundsUnit {
    /// 已经是逻辑点（macOS 的 CGDisplayBounds）。原样使用。
    ///
    /// 对称的另一半：Windows 构建里不会有代码构造它，但**不许删**——
    /// 删掉 macOS 端就失去了"逻辑点"这个正确语义。
    #[allow(dead_code)]
    Points,
    /// 物理像素（Windows 的 dmPelsWidth）。需要按 `scale` 折算。
    ///
    /// macOS 构建里不会有代码构造它，但**不许删**：它是 Windows 分支的
    /// 唯一正确取值，删掉就等于把 Windows 的坐标语义重新变成"靠注释约定"。
    #[allow(dead_code)]
    Pixels,
}

/// 这一帧像素实际走的抓屏路径（诊断用，不参与任何判断）。
///
/// 为什么记在 Snapshot 上而不是靠日志：轨迹要能回答「这次慢是不是因为回退了」，
/// 而日志行只按时间顺序写，与某一次截图对不上号。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CapturePath {
    /// 未知（旧代码路径 / 未接后端）。
    #[default]
    Unknown,
    /// Windows：DXGI Desktop Duplication。
    DesktopDuplication,
    /// Windows：本进程的 GDI 快路径（常驻 DIB + BitBlt）。
    Gdi,
    /// 可移植路径：xcap / GDI 的通用抓屏。
    Xcap,
    /// 虚拟桌面拼接（多屏合成，逐屏各走各的后端）。
    Composite,
}

impl CapturePath {
    /// 机器可读名（写进轨迹文件，改名会破坏历史可比性）。
    pub const fn as_str(self) -> &'static str {
        match self {
            CapturePath::Unknown => "unknown",
            CapturePath::DesktopDuplication => "dxgi",
            CapturePath::Gdi => "gdi",
            CapturePath::Xcap => "xcap",
            CapturePath::Composite => "virtual",
        }
    }
}

/// 首选抓屏路径这次为什么没走通（只记第一条）。
///
/// 这些都不是错误：桌面复制在安全桌面、HDR、别的程序占用时会失败，
/// 上层看到的仍是同一张截图，只是慢一点。记录原因是为了让基线能解释尾延迟。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureFallback {
    /// 显式关闭（PADADA_FAST_CAPTURE=0）。
    Disabled,
    /// 建 D3D 设备失败（驱动 / 会话问题），本进程不再尝试。
    DeviceUnavailable,
    /// DuplicateOutput 打不开（被别的程序占用 / 权限 / 显示器刚变）。
    OpenFailed,
    /// 拿到全黑帧：桌面还没被合成进复制表面（冷启动立刻抓屏）。
    BlackFrame,
    /// 桌面静止，AcquireNextFrame 超时，这一帧还没来。
    StaleFrame,
    /// ACCESS_LOST 之类：复制对象已废。
    Fatal,
    /// 连续失败到阈值，本进程安静走 GDI。
    TooManyFailures,
    /// 本进程状态锁不可用（互斥量中毒）：与回退无关，只是这一路读写不了了。
    Internal,
}

impl CaptureFallback {
    pub const fn as_str(self) -> &'static str {
        match self {
            CaptureFallback::Disabled => "disabled",
            CaptureFallback::DeviceUnavailable => "device-unavailable",
            CaptureFallback::OpenFailed => "open-failed",
            CaptureFallback::BlackFrame => "black-frame",
            CaptureFallback::StaleFrame => "stale-frame",
            CaptureFallback::Fatal => "access-lost",
            CaptureFallback::TooManyFailures => "too-many-failures",
            CaptureFallback::Internal => "internal",
        }
    }
}

/// 一次「全屏冻结帧」的结果。
pub struct Snapshot {
    /// 覆盖整个虚拟桌面的图像，像素 (0,0) 对应 `bounds.x, bounds.y`
    ///
    /// 像素尺寸 = 逻辑 `bounds` 尺寸 × [`Snapshot::image_scale`]。
    pub image: RgbaImage,
    /// 逻辑点外接矩形（与 [`MonitorInfo::bounds`] 同一坐标空间）。
    pub bounds: Rect,
    pub monitors: Vec<MonitorInfo>,
    /// 这张图每逻辑点占多少像素。
    ///
    /// 单屏 Retina 时 = 2.0（图是物理分辨率，清晰）；1x 时 = 1.0。
    /// 上层不要自己算，直接用 `image 像素尺寸 / bounds 逻辑尺寸`，
    /// `padada_ui::map::ImageMap::from_rect` 已经是这么做的。
    pub image_scale: f32,
    /// 这一帧像素实际走的抓屏路径（诊断用，不参与任何判断）。
    pub path: CapturePath,
    /// 首选路径这次为什么回退（诊断用，只记第一条）。
    pub fallback: Option<CaptureFallback>,
}

/// 顶层窗口，供「悬停自动贴合窗口」使用。
#[derive(Clone, Debug)]
pub struct WindowInfo {
    pub rect: Rect,
    pub title: String,
    pub app: String,
}

/// 屏幕坐标点所在的显示器。
pub fn monitor_at(monitors: &[MonitorInfo], p: padada_core::Pt) -> Option<&MonitorInfo> {
    monitors.iter().find(|m| m.bounds.contains(p))
}

/// 鼠标所在位置命中的窗口。
///
/// 调用方需保证 `windows` 已按优先级排好（见
/// [`WindowBackend::list_top_windows`](crate::api::WindowBackend::list_top_windows)），
/// 此时第一个命中就是该截的那个：Windows 上是 z 序最前的窗口，
/// macOS 上是面积最小的窗口。
pub fn window_at(windows: &[WindowInfo], p: padada_core::Pt) -> Option<&WindowInfo> {
    windows.iter().find(|w| w.rect.contains(p))
}

// 授权项与状态是纯数据，定义在 `padada-core`，这里只为方便 `use crate::api::...` 再导出。
pub use padada_core::{PermissionKind, PermissionState};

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
