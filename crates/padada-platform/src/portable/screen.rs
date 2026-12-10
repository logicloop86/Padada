//! 屏幕采集的可移植实现（基于 `xcap`）。
//!
//! Windows 与 macOS 共用这一份代码，**不在各平台目录里重复实现**。
//!
//! # 单位语义（定错过一次，代价是框选窗口只盖住半个屏幕）
//!
//! 各平台原生 API 给的坐标**不是同一个单位**：
//!
//! | 平台 | `xcap` 的 `width()` | 原生依据 |
//! |---|---|---|
//! | macOS | **逻辑点** | `CGDisplayBounds().size.width` |
//! | Windows | **物理像素** | `DEVMODE.dmPelsWidth` |
//!
//! 而 egui 的几何全是逻辑点。所以本文件负责把两套单位**归一成逻辑点**，
//! 由后端通过 [`BoundsUnit`] 自报自己属于哪一种。
//!
//! 历史事故：这里曾经统一注释成"物理像素"，上层 `app/window.rs::fill_screen`
//! 于是拿 `ctx.pixels_per_point()` 又除了一次。本机接了 1440×900 副屏后
//! 虚拟桌面是 3360×1080，`pixels_per_point` 报了 2，结果窗口被设成 1680×540。
//! 教训是：**单位必须在数据结构的文档里写死，并由类型声明，不靠口头约定。**
//!
//! # 几何用点、图像用像素
//!
//! `MonitorInfo::bounds` / `Snapshot::bounds` 是逻辑点；
//! `Snapshot::image` 是物理像素。两者倍率记在 `image_scale`。
//! 多屏不同 scale 时，画布按主屏倍率统一，其余屏的图会被重采样一次——
//! 布局仍然正确，只是非主屏的清晰度退化为画布倍率。

use anyhow::anyhow;
use padada_core::Rect;
use image::RgbaImage;

use crate::api::{
    BoundsUnit, CaptureFallback, CapturePath, MonitorInfo, PlatformError, ScreenBackend, Snapshot,
};

/// 跨平台屏幕采集后端。
///
/// `bounds_unit` 由 `assembly.rs` 按平台注入，本文件内部不写 `#[cfg]`。
pub struct PortableScreen {
    bounds_unit: BoundsUnit,
}

impl PortableScreen {
    pub fn new(bounds_unit: BoundsUnit) -> Self {
        Self { bounds_unit }
    }

    /// 抓一块屏，像素由 grab 提供；显示器匹配、快照组装、倍率计算只此一份。
    ///
    /// Windows 的桌面复制后端（win::screen）与这里的 GDI 实现共用它，
    /// 免得「逻辑点 → 显示器 → Snapshot」这套换算在两边各写一遍。
    ///
    /// 闭包返回 GrabbedFrame 而不只是图像：这样「这一帧走的是哪条路、
    /// 首选路为什么回退」跟着像素一起回到 Snapshot，轨迹里才解释得清尾延迟。
    pub fn capture_monitor_grab(
        &self,
        bounds: Rect,
        grab: impl Fn(&MonitorInfo) -> Option<GrabbedFrame>,
    ) -> Result<Snapshot, PlatformError> {
        let monitors = self.monitors();
        let m = monitors
            .iter()
            .find(|m| (m.bounds.x - bounds.x).abs() < 1.0 && (m.bounds.y - bounds.y).abs() < 1.0)
            .cloned()
            .ok_or_else(|| PlatformError::Failed(anyhow!("显示器已失效")))?;
        let frame = grab(&m).ok_or_else(|| PlatformError::Failed(anyhow!("抓屏失败")))?;
        let image_scale = if m.bounds.w > 0.0 {
            frame.image.width() as f32 / m.bounds.w
        } else {
            m.scale
        };
        Ok(Snapshot {
            image: frame.image,
            bounds: m.bounds,
            monitors: vec![m],
            image_scale,
            path: frame.path,
            fallback: frame.fallback,
        })
    }

    /// 用 xcap/GDI 抓一块屏的像素。平台后端（如 Windows 桌面复制）拿它做回退。
    pub(crate) fn grab_monitor(&self, m: &MonitorInfo) -> Option<RgbaImage> {
        capture_one(&m.bounds, self.bounds_unit).ok()
    }

    /// 把后端原生单位的矩形折算成逻辑点。
    fn to_points(&self, r: Rect, scale: f32) -> Rect {
        let s = match self.bounds_unit {
            BoundsUnit::Points => return r,
            BoundsUnit::Pixels => {
                if scale <= 0.0 || !scale.is_finite() {
                    1.0
                } else {
                    scale
                }
            }
        };
        Rect::new(r.x / s, r.y / s, r.w / s, r.h / s)
    }
}

impl ScreenBackend for PortableScreen {
    fn monitors(&self) -> Vec<MonitorInfo> {
        let mut out = Vec::new();
        if let Ok(list) = xcap::Monitor::all() {
            for m in list {
                let x = m.x().unwrap_or(0) as f32;
                let y = m.y().unwrap_or(0) as f32;
                let w = m.width().unwrap_or(0) as f32;
                let h = m.height().unwrap_or(0) as f32;
                if w <= 0.0 || h <= 0.0 {
                    continue;
                }
                let scale = m.scale_factor().unwrap_or(1.0);
                let raw = Rect::new(x, y, w, h);
                out.push(MonitorInfo {
                    bounds: self.to_points(raw, scale),
                    scale: if scale > 0.0 { scale } else { 1.0 },
                    primary: m.is_primary().unwrap_or(false),
                    name: m.name().unwrap_or_default(),
                });
            }
        }
        out.sort_by(|a, b| {
            (a.bounds.x, a.bounds.y)
                .partial_cmp(&(b.bounds.x, b.bounds.y))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        out
    }

    fn capture_monitor(&self, bounds: Rect) -> Result<Snapshot, PlatformError> {
        self.capture_monitor_grab(bounds, |m| {
            self.grab_monitor(m)
                .map(|image| GrabbedFrame::new(image, CapturePath::Xcap))
        })
    }

    fn capture_virtual(&self) -> Result<Snapshot, PlatformError> {
        let monitors = self.monitors();
        if monitors.is_empty() {
            return Err(PlatformError::Failed(anyhow!("没有检测到显示器")));
        }
        // 逻辑点外接矩形：几何真相。
        let mut bounds = monitors[0].bounds;
        for m in &monitors[1..] {
            bounds = bounds.union(m.bounds);
        }
        // 画布倍率取主屏的（没有主屏就取第一块）。macOS 的整屏抓图也是按
        // 主屏 backing 分辨率出的，遵循同一口径最省重采样。
        let image_scale = monitors
            .iter()
            .find(|m| m.primary)
            .or_else(|| monitors.first())
            .map(|m| m.scale)
            .unwrap_or(1.0)
            .max(1.0);

        let cw = (bounds.w * image_scale).round().max(1.0) as u32;
        let ch = (bounds.h * image_scale).round().max(1.0) as u32;
        let mut canvas = RgbaImage::from_pixel(cw, ch, image::Rgba([0, 0, 0, 255]));

        for m in &monitors {
            // 单块显示屏抓取失败（如 macOS 未授权）时保留黑底继续拼，
            // 避免整个截图流程中断。
            let Ok(img) = capture_one(&m.bounds, self.bounds_unit) else {
                continue;
            };
            // 目标尺寸 = 该屏的逻辑尺寸 × 画布倍率。与该屏自身物理尺寸相等时
            // 是无损 1:1；不等时（多屏异倍率）重采样一次以保证布局正确。
            let tw = (m.bounds.w * image_scale).round().max(1.0) as u32;
            let th = (m.bounds.h * image_scale).round().max(1.0) as u32;
            let scaled;
            let src: &RgbaImage = if img.width() == tw && img.height() == th {
                &img
            } else {
                scaled = image::imageops::resize(&img, tw, th, image::imageops::FilterType::Triangle);
                &scaled
            };
            let ox = ((m.bounds.x - bounds.x) * image_scale).round() as i64;
            let oy = ((m.bounds.y - bounds.y) * image_scale).round() as i64;
            image::imageops::overlay(&mut canvas, src, ox, oy);
        }

        Ok(Snapshot {
            image: canvas,
            bounds,
            monitors,
            image_scale,
            // 多屏各走各的后端，这一层只知道自己拼了一张图。
            path: CapturePath::Composite,
            fallback: None,
        })
    }
}

/// 一次抓屏的像素 + 它是谁给的。
///
/// 只在本文件的 capture_monitor_grab 与 win::screen 之间传递；
/// 上层看到的是 Snapshot 上的 path / fallback 两个只读字段。
pub(crate) struct GrabbedFrame {
    pub(crate) image: RgbaImage,
    pub(crate) path: CapturePath,
    pub(crate) fallback: Option<CaptureFallback>,
}

impl GrabbedFrame {
    pub(crate) fn new(image: RgbaImage, path: CapturePath) -> Self {
        Self {
            image,
            path,
            fallback: None,
        }
    }

    pub(crate) fn with_fallback(
        image: RgbaImage,
        path: CapturePath,
        fallback: CaptureFallback,
    ) -> Self {
        Self {
            image,
            path,
            fallback: Some(fallback),
        }
    }
}

/// 按几何位置找回对应的 xcap 显示器再抓图（xcap 的句柄不可 Clone）。
///
/// `bounds` 是逻辑点；与 xcap 原生单位比较前要按 unit 折回原生单位。
fn capture_one(bounds: &Rect, unit: BoundsUnit) -> anyhow::Result<RgbaImage> {
    let list = xcap::Monitor::all()?;
    for m in list {
        let x = m.x().unwrap_or(0) as f32;
        let y = m.y().unwrap_or(0) as f32;
        let scale = m.scale_factor().unwrap_or(1.0);
        let native = match unit {
            BoundsUnit::Points => *bounds,
            BoundsUnit::Pixels => {
                let s = if scale > 0.0 { scale } else { 1.0 };
                Rect::new(bounds.x * s, bounds.y * s, bounds.w * s, bounds.h * s)
            }
        };
        if (x - native.x).abs() < 1.0 && (y - native.y).abs() < 1.0 {
            return Ok(m.capture_image()?);
        }
    }
    Err(anyhow!("显示器已失效"))
}

#[cfg(test)]
mod tests {
    use super::*;


    /// macOS 分支：\`CGDisplayBounds\` 已经是逻辑点，必须**原样**透传。
    ///
    /// 这条测试就是当年那个 bug 的墓碑：把 3360×1080 再除以 ppp(2)
    /// 会得到 1680×540，测试立刻红。
    #[test]
    fn points_are_passed_through_untouched() {
        let s = PortableScreen::new(BoundsUnit::Points);
        let got = s.to_points(Rect::new(-1440.0, 0.0, 3360.0, 1080.0), 2.0);
        assert_eq!(got.x, -1440.0);
        assert_eq!(got.y, 0.0);
        assert_eq!(got.w, 3360.0);
        assert_eq!(got.h, 1080.0);
    }

    /// Windows 分支：`dmPelsWidth` 是物理像素，必须按该屏 scale 折成点。
    #[test]
    fn pixels_are_divided_by_scale() {
        let s = PortableScreen::new(BoundsUnit::Pixels);
        let got = s.to_points(Rect::new(0.0, 0.0, 3840.0, 2160.0), 2.0);
        assert_eq!((got.x, got.y, got.w, got.h), (0.0, 0.0, 1920.0, 1080.0));
    }

    /// 100%/125% 这类非整数缩放不能让坐标崩成 0 或 NaN。
    #[test]
    fn degenerate_scale_falls_back_to_one() {
        let s = PortableScreen::new(BoundsUnit::Pixels);
        for bad in [0.0, -1.0, f32::NAN] {
            let got = s.to_points(Rect::new(0.0, 0.0, 800.0, 600.0), bad);
            assert!(got.w.is_finite() && got.w > 0.0, "scale={bad} -> {got:?}");
        }
    }
}