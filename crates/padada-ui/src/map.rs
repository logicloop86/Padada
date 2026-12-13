//! 屏幕坐标 ⇄ 图像坐标的**唯一实现**。
//!
//! 框选遮罩与编辑器都要把指针位置换算成图像内坐标；换算公式只允许存在这一份。
//! 图像坐标一律是物理像素（`padada_core::Pt`），egui 侧一律是逻辑点（`Pos2`）。
//!
//! # 这里为什么不提供「物理像素 → 逻辑点」的整屏换算
//!
//! 曾经有一个 `physical_to_points(ppp, rect)`，被 `app/window.rs` 拿去换算
//! 显示器外接矩形。它是那个"框选窗口只盖住半屏"事故的直接执行者：
//! 平台层已经给出逻辑点，这里又除了一次 `pixels_per_point`。
//!
//! 现在**平台层在源头归一**（见 `padada_platform::api::MonitorInfo` 的文档），
//! 上层拿到的就是逻辑点，任何"再换一次"都是错的。所以这个函数被删除，
//! 不是被重构——**同一个坐标轴上有第二个换算入口，就一定会有人用错。**

use padada_core::{Pt, Rect};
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

/// 「整张虚拟桌面快照」中属于某一块屏的那块像素矩形。
///
/// # 为什么单独抽出来
///
/// 这是「桌面逻辑点 → 快照像素」的唯一换算点。框选窗口只铺一块屏，
/// 就必须从快照里切出那块屏，切错一个系数，后果是「框选区整体偏移」
/// ——而偏移在缩略图上不显眼，靠肉眼很难发现。抽成纯函数以便被测试钉死。
///
/// 参数都是逻辑点，`image` 是快照像素尺寸，返回值是快照内的
/// `(x, y, w, h)` 像素。结果会被裁进图像边界，绝不越界。
pub fn screen_rect_in_image(
    image: (u32, u32),
    snapshot: Rect,
    screen: Rect,
) -> (u32, u32, u32, u32) {
    let scale = if snapshot.w > 0.0 {
        image.0 as f32 / snapshot.w
    } else {
        1.0
    };
    let cx = ((screen.x - snapshot.x) * scale).round().max(0.0) as u32;
    let cy = ((screen.y - snapshot.y) * scale).round().max(0.0) as u32;
    let cw = (screen.w * scale).round().max(1.0) as u32;
    let ch = (screen.h * scale).round().max(1.0) as u32;
    let cw = cw.min(image.0.saturating_sub(cx)).max(1);
    let ch = ch.min(image.1.saturating_sub(cy)).max(1);
    (cx, cy, cw, ch)
}

/// Map a physical capture region to the source texture, including drag previews.
pub fn selection_uv(region: Rect, pixels: (u32, u32)) -> egui::Rect {
    let (w, h) = (pixels.0.max(1) as f32, pixels.1.max(1) as f32);
    egui::Rect::from_min_max(
        pos2(region.x / w, region.y / h),
        pos2(region.right() / w, region.bottom() / h),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_uv_preserves_offset_and_non_square_pixels() {
        let uv = selection_uv(Rect::new(100., 50., 200., 150.), (400, 200));
        assert_eq!(uv.min, pos2(0.25, 0.25));
        assert_eq!(uv.max, pos2(0.75, 1.0));
    }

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

    /// 单屏 1x：快照就是那块屏，切出来应是整张。
    fn single_1x() {
        let snap = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        let got = screen_rect_in_image((1920, 1080), snap, snap);
        assert_eq!(got, (0, 0, 1920, 1080));
    }

    /// 单屏 Retina：逻辑 1440×900，快照 2880×1800，切出来必须是整张 2880×1800。
    fn single_retina() {
        let snap = Rect::new(0.0, 0.0, 1440.0, 900.0);
        let got = screen_rect_in_image((2880, 1800), snap, snap);
        assert_eq!(got, (0, 0, 2880, 1800));
    }

    /// 双屏：左副屏 1440×900（2x）在 x=-1440，右主屏 1920×1080（1x）。
    /// 虚拟桌面 = 3360×1080 逻辑点；快照按主屏倍率出图 = 3360×1080 像素。
    ///
    /// 这是当年那个 bug 的现场：切副屏时 x 必须从 0 开始、宽 1440，
    /// 切主屏时 x 必须是 1440。任何一个算错都会让框选区偏移一整块屏。
    fn dual_screen() {
        let total = Rect::new(-1440.0, 0.0, 3360.0, 1080.0);
        let left = Rect::new(-1440.0, 0.0, 1440.0, 900.0);
        let right = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        assert_eq!(
            screen_rect_in_image((3360, 1080), total, left),
            (0, 0, 1440, 900)
        );
        assert_eq!(
            screen_rect_in_image((3360, 1080), total, right),
            (1440, 0, 1920, 1080)
        );
    }

    /// 越界请求必须被夹进图像内，不能产生 0 宽或越界尺寸。
    fn clamps_to_image() {
        let total = Rect::new(0.0, 0.0, 100.0, 100.0);
        let outside = Rect::new(90.0, 90.0, 500.0, 500.0);
        let (_, _, w, h) = screen_rect_in_image((100, 100), total, outside);
        assert!(w <= 10 && h <= 10 && w >= 1 && h >= 1, "{w}x{h}");
    }

    #[test]
    fn screen_crop_cases() {
        single_1x();
        single_retina();
        dual_screen();
        clamps_to_image();
    }
}

