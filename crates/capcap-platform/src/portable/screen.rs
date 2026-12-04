//! 屏幕采集的可移植实现（基于 `xcap`）。
//!
//! Windows 与 macOS 共用这一份代码，**不在各平台目录里重复实现**。
//!
//! 所有坐标均为物理像素；虚拟桌面原点可能是负数（左侧/上方还有副屏时）。

use anyhow::anyhow;
use capcap_core::Rect;
use image::RgbaImage;

use crate::api::{MonitorInfo, PlatformError, ScreenBackend, Snapshot};

/// 跨平台屏幕采集后端。
pub struct PortableScreen;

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
                out.push(MonitorInfo {
                    bounds: Rect::new(x, y, w, h),
                    scale: m.scale_factor().unwrap_or(1.0),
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

    fn capture_virtual(&self) -> Result<Snapshot, PlatformError> {
        let monitors = self.monitors();
        if monitors.is_empty() {
            return Err(PlatformError::Failed(anyhow!("没有检测到显示器")));
        }
        let mut bounds = monitors[0].bounds;
        for m in &monitors[1..] {
            bounds = bounds.union(m.bounds);
        }
        let w = bounds.w.max(1.0) as u32;
        let h = bounds.h.max(1.0) as u32;
        let mut canvas = RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 255]));

        for m in &monitors {
            // 单块显示屏抓取失败（如 macOS 未授权）时保留黑底继续拼，
            // 避免整个截图流程中断。
            let Ok(img) = capture_one(&m.bounds) else {
                continue;
            };
            let ox = (m.bounds.x - bounds.x).round() as i64;
            let oy = (m.bounds.y - bounds.y).round() as i64;
            image::imageops::overlay(&mut canvas, &img, ox, oy);
        }

        Ok(Snapshot {
            image: canvas,
            bounds,
            monitors,
        })
    }
}

/// 按几何位置找回对应的 xcap 显示器再抓图（xcap 的句柄不可 Clone）。
fn capture_one(bounds: &Rect) -> anyhow::Result<RgbaImage> {
    let list = xcap::Monitor::all()?;
    for m in list {
        let x = m.x().unwrap_or(0) as f32;
        let y = m.y().unwrap_or(0) as f32;
        if (x - bounds.x).abs() < 1.0 && (y - bounds.y).abs() < 1.0 {
            return Ok(m.capture_image()?);
        }
    }
    Err(anyhow!("显示器已失效"))
}
