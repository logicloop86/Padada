//! 屏幕采集与多显示器几何。
//!
//! 所有坐标均为物理像素；虚拟桌面原点可能是负数（左侧/上方还有副屏时）。

use anyhow::{anyhow, Result};
use capcap_core::Rect;
use image::RgbaImage;

/// 单台显示器。
#[derive(Clone, Debug)]
pub struct MonitorInfo {
    pub bounds: Rect,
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

/// 枚举当前所有显示器。
pub fn monitors() -> Vec<MonitorInfo> {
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
    out.sort_by(|a, b| (a.bounds.x, a.bounds.y).partial_cmp(&(b.bounds.x, b.bounds.y)).unwrap());
    out
}

/// 抓取整个虚拟桌面（一次性冻结帧）。
pub fn capture_virtual_screen() -> Result<Snapshot> {
    let monitors = monitors();
    if monitors.is_empty() {
        return Err(anyhow!("没有检测到显示器"));
    }
    let mut bounds = monitors[0].bounds;
    for m in &monitors[1..] {
        bounds = bounds.union(m.bounds);
    }
    let w = bounds.w.max(1.0) as u32;
    let h = bounds.h.max(1.0) as u32;
    let mut canvas = RgbaImage::from_pixel(w, h, image::Rgba([0, 0, 0, 255]));

    for m in &monitors {
        let Ok(img) = m.capture() else { continue };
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

impl MonitorInfo {
    fn capture(&self) -> Result<RgbaImage> {
        // 重新按几何查找对应 xcap monitor（xcap 的句柄不可 Clone）
        let list = xcap::Monitor::all()?;
        for m in list {
            let x = m.x().unwrap_or(0) as f32;
            let y = m.y().unwrap_or(0) as f32;
            if (x - self.bounds.x).abs() < 1.0 && (y - self.bounds.y).abs() < 1.0 {
                return Ok(m.capture_image()?);
            }
        }
        Err(anyhow!("显示器已失效"))
    }
}

/// 屏幕坐标点所在的显示器。
pub fn monitor_at(monitors: &[MonitorInfo], p: capcap_core::Pt) -> Option<&MonitorInfo> {
    monitors.iter().find(|m| m.bounds.contains(p))
}