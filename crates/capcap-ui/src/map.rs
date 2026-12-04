//! 屏幕坐标 ⇄ 图像坐标的**唯一实现**。
//!
//! 框选遮罩与编辑器都要把指针位置换算成图像内坐标；换算公式只允许存在这一份。
//! 图像坐标一律是物理像素（`capcap_core::Pt`），egui 侧一律是逻辑点（`Pos2`）。

use capcap_core::{Pt, Rect};
use egui::{pos2, Pos2, Vec2};

/// 一个视图把图像铺到屏幕上之后的映射关系。
#[derive(Clone, Copy, Debug)]
pub struct ImageMap {
    /// 图像左上角在屏幕上的位置（逻辑点）。
    pub origin: Pos2,
    /// 每个图像像素占多少逻辑点。
    pub scale: f32,
}

impl ImageMap {
    pub fn new(origin: Pos2, scale: f32) -> Self {
        Self {
            origin,
            scale: scale.max(0.0001),
        }
    }

    /// 由「铺满目标矩形」反推映射：按宽度贴合。
    pub fn from_rect(rect: egui::Rect, image: (u32, u32)) -> Self {
        let scale = rect.width() / image.0.max(1) as f32;
        Self::new(rect.min, scale)
    }

    /// 屏幕点 → 图像内坐标（可能为负，调用方自行裁剪）。
    pub fn to_image(&self, p: Pos2) -> Pt {
        Pt::new((p.x - self.origin.x) / self.scale, (p.y - self.origin.y) / self.scale)
    }

    /// 图像内坐标 → 屏幕点。
    pub fn to_screen(&self, p: Pt) -> Pos2 {
        pos2(
            self.origin.x + p.x * self.scale,
            self.origin.y + p.y * self.scale,
        )
    }

    /// 图像内矩形 → 屏幕矩形。
    pub fn rect_to_screen(&self, r: Rect) -> egui::Rect {
        egui::Rect::from_min_size(
            self.to_screen(Pt::new(r.x, r.y)),
            Vec2::new(r.w * self.scale, r.h * self.scale),
        )
    }
}

/// 物理像素矩形 → 窗口逻辑点坐标与尺寸（egui 视口命令用）。
pub fn physical_to_points(ppp: f32, r: Rect) -> (Pos2, Vec2) {
    let ppp = ppp.max(0.1);
    (pos2(r.x / ppp, r.y / ppp), Vec2::new(r.w / ppp, r.h / ppp))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_is_stable() {
        let map = ImageMap::new(pos2(10.0, 20.0), 0.5);
        let p = map.to_screen(Pt::new(100.0, 200.0));
        let back = map.to_image(p);
        assert!((back.x - 100.0).abs() < 0.01);
        assert!((back.y - 200.0).abs() < 0.01);
    }

    #[test]
    fn rect_scales_by_scale() {
        let map = ImageMap::new(pos2(0.0, 0.0), 2.0);
        let r = map.rect_to_screen(Rect::new(5.0, 5.0, 10.0, 10.0));
        assert_eq!(r.min.x, 10.0);
        assert_eq!(r.width(), 20.0);
    }

    #[test]
    fn zero_scale_does_not_divide_by_zero() {
        let map = ImageMap::new(pos2(0.0, 0.0), 0.0);
        assert!(map.scale > 0.0);
        assert!(map.to_image(pos2(1.0, 1.0)).x.is_finite());
    }
}

