//! 设置侧栏的导航图标。
//!
//! 与 `icons.rs` 分开：那里是编辑器工具图标，这里只服务设置导航。
//! 形状是这个项目自己的线标，按 `NavIcon::tint()` 着色，不引用任何外来符号位图。

use egui::{pos2, Color32, CornerRadius, Painter, Rect, Stroke, StrokeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavIcon {
    General,
    Keyboard,
    Sliders,
    Capture,
    Record,
    History,
    Output,
    ImageHost,
    Ocr,
    Translate,
    Shield,
    Info,
    Quit,
}

impl NavIcon {
    /// 图标主色（CapCap 轻柔彩色线标）：每个导航项一种低饱和色，
    /// 浅色主线取深一档、深色备用取亮一档；退出项用危险色。
    /// 选中态由调用方统一覆盖为 `text_on_accent`（蓝底白图标）。
    pub fn tint(self) -> Color32 {
        use crate::theme::is_dark;
        let dark = is_dark();
        match self {
            NavIcon::General => if dark { Color32::from_rgb(0x94, 0xA3, 0xB8) } else { Color32::from_rgb(0x64, 0x74, 0x8B) },
            NavIcon::Keyboard => if dark { Color32::from_rgb(0x60, 0xA5, 0xFA) } else { Color32::from_rgb(0x3B, 0x82, 0xF6) },
            NavIcon::Sliders => if dark { Color32::from_rgb(0xF4, 0x72, 0xB6) } else { Color32::from_rgb(0xEC, 0x48, 0x99) },
            NavIcon::Capture => if dark { Color32::from_rgb(0x34, 0xD3, 0x99) } else { Color32::from_rgb(0x10, 0xB9, 0x81) },
            NavIcon::Record => if dark { Color32::from_rgb(0xFB, 0x71, 0x85) } else { Color32::from_rgb(0xF4, 0x3F, 0x5E) },
            NavIcon::History => if dark { Color32::from_rgb(0xA7, 0x8B, 0xFA) } else { Color32::from_rgb(0x8B, 0x5C, 0xF6) },
            NavIcon::Output => if dark { Color32::from_rgb(0xFB, 0xBF, 0x24) } else { Color32::from_rgb(0xD9, 0x77, 0x06) },
            NavIcon::ImageHost => if dark { Color32::from_rgb(0x38, 0xBD, 0xF8) } else { Color32::from_rgb(0x0E, 0xA5, 0xE9) },
            NavIcon::Ocr => if dark { Color32::from_rgb(0x2D, 0xD4, 0xBF) } else { Color32::from_rgb(0x14, 0xB8, 0xA6) },
            NavIcon::Translate => if dark { Color32::from_rgb(0x22, 0xD3, 0xEE) } else { Color32::from_rgb(0x06, 0xB6, 0xD4) },
            NavIcon::Shield => if dark { Color32::from_rgb(0xC0, 0x84, 0xFC) } else { Color32::from_rgb(0xA8, 0x55, 0xF7) },
            NavIcon::Info => if dark { Color32::from_rgb(0xC0, 0x84, 0xFC) } else { Color32::from_rgb(0xA8, 0x55, 0xF7) },
            NavIcon::Quit => crate::theme::danger_fg(),
        }
    }

}

/// 画图标。`rect` 是图标的方形可用区（不是底衬），`color` 是着色。
///
/// 坐标是格子内的 0..1，不跟页面像素绑死。笔画只吃传入的 `color`。
pub fn paint(p: &Painter, icon: NavIcon, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let w = rect.width();
    let h = rect.height();
    let at = |u: f32, v: f32| pos2(rect.min.x + w * u, rect.min.y + h * v);
    let box_uv = |u0: f32, v0: f32, u1: f32, v1: f32| Rect::from_min_max(at(u0, v0), at(u1, v1));
    match icon {
        NavIcon::General => {
            p.circle_stroke(rect.center(), w * 0.28, stroke);
            p.circle_filled(rect.center(), w * 0.08, color);
        }
        NavIcon::Keyboard => {
            p.rect_stroke(
                box_uv(0.10, 0.26, 0.90, 0.74),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            p.line_segment([at(0.26, 0.46), at(0.40, 0.46)], stroke);
            p.line_segment([at(0.48, 0.46), at(0.62, 0.46)], stroke);
            p.line_segment([at(0.32, 0.62), at(0.68, 0.62)], stroke);
        }
        NavIcon::Sliders => {
            for (y, kx) in [(0.28, 0.32), (0.50, 0.62), (0.72, 0.42)] {
                p.line_segment([at(0.14, y), at(0.86, y)], stroke);
                p.circle_filled(at(kx, y), w * 0.07, color);
            }
        }
        NavIcon::Capture => {
            // 四角取景框，表示框选。
            for (u, v, du, dv) in [
                (0.16, 0.16, 1.0, 1.0),
                (0.84, 0.16, -1.0, 1.0),
                (0.16, 0.84, 1.0, -1.0),
                (0.84, 0.84, -1.0, -1.0),
            ] {
                let o = at(u, v);
                p.line_segment([o, pos2(o.x + du * w * 0.22, o.y)], stroke);
                p.line_segment([o, pos2(o.x, o.y + dv * h * 0.22)], stroke);
            }
        }
        NavIcon::Record => {
            p.circle_stroke(rect.center(), w * 0.30, stroke);
            p.circle_filled(rect.center(), w * 0.12, color);
        }
        NavIcon::History => {
            p.circle_stroke(rect.center(), w * 0.30, stroke);
            p.line_segment([rect.center(), at(0.50, 0.28)], stroke);
            p.line_segment([rect.center(), at(0.68, 0.56)], stroke);
        }
        NavIcon::Output => {
            p.rect_stroke(
                box_uv(0.22, 0.14, 0.78, 0.86),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            p.line_segment([at(0.62, 0.14), at(0.78, 0.30)], stroke);
            p.line_segment([at(0.78, 0.30), at(0.62, 0.30)], stroke);
            p.line_segment([at(0.62, 0.30), at(0.62, 0.14)], stroke);
        }
        NavIcon::ImageHost => {
            p.line_segment([at(0.50, 0.18), at(0.50, 0.62)], stroke);
            p.line_segment([at(0.34, 0.34), at(0.50, 0.18)], stroke);
            p.line_segment([at(0.66, 0.34), at(0.50, 0.18)], stroke);
            p.line_segment([at(0.22, 0.78), at(0.78, 0.78)], stroke);
        }
        NavIcon::Ocr => {
            p.rect_stroke(
                box_uv(0.16, 0.16, 0.84, 0.84),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            p.line_segment([at(0.30, 0.40), at(0.70, 0.40)], stroke);
            p.line_segment([at(0.30, 0.55), at(0.70, 0.55)], stroke);
            p.line_segment([at(0.30, 0.70), at(0.54, 0.70)], stroke);
        }
        NavIcon::Translate => {
            p.line_segment([at(0.22, 0.72), at(0.42, 0.28)], stroke);
            p.line_segment([at(0.42, 0.28), at(0.62, 0.72)], stroke);
            p.line_segment([at(0.28, 0.56), at(0.56, 0.56)], stroke);
            p.circle_stroke(at(0.70, 0.62), w * 0.14, stroke);
        }
        NavIcon::Shield => {
            p.line_segment([at(0.50, 0.14), at(0.80, 0.28)], stroke);
            p.line_segment([at(0.80, 0.28), at(0.72, 0.62)], stroke);
            p.line_segment([at(0.72, 0.62), at(0.50, 0.86)], stroke);
            p.line_segment([at(0.50, 0.86), at(0.28, 0.62)], stroke);
            p.line_segment([at(0.28, 0.62), at(0.20, 0.28)], stroke);
            p.line_segment([at(0.20, 0.28), at(0.50, 0.14)], stroke);
        }
        NavIcon::Info => {
            p.circle_stroke(rect.center(), w * 0.32, stroke);
            p.circle_filled(at(0.50, 0.34), w * 0.05, color);
            p.line_segment([at(0.50, 0.46), at(0.50, 0.70)], stroke);
        }
        NavIcon::Quit => {
            p.rect_stroke(
                box_uv(0.16, 0.22, 0.56, 0.78),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            p.line_segment([at(0.46, 0.50), at(0.84, 0.50)], stroke);
            p.line_segment([at(0.70, 0.36), at(0.84, 0.50)], stroke);
            p.line_segment([at(0.70, 0.64), at(0.84, 0.50)], stroke);
        }
    }
}
