//! 设置侧栏的导航图标。
//!
//! 与 `icons.rs` 分开维护：那里是编辑器工具图标（画笔/马赛克/文字…），
//! 这里是设置页导航图标。两者的复用范围完全不同，混在一起会互相牵制。
//!
//! 两条硬约束（对着 capcap 真机逐项比对出来的）：
//! 1. **每个图标有自己的颜色**（红滑杆、蓝紫选区、紫时钟、青文件、黄云、橙电源），
//!    全画成同一种灰白是错的——那会让整条侧栏"色调发平"。
//! 2. 图标画在 `layout::side::ICON_GLYPH` 的方形盒子里，笔画 1.5，
//!    颜色由 `NavIcon::tint()` 统一给出，页面层不再传色。

use egui::{pos2, Color32, Painter, Rect, Shape, Stroke, StrokeKind};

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
    /// 图标主色。只有"选中态图标反色"这一种例外，由调用方传入覆盖色。
    pub fn tint(self) -> Color32 {
        match self {
            NavIcon::General => Color32::from_rgb(0xE4, 0xE7, 0xEC),
            NavIcon::Keyboard => Color32::from_rgb(0xE4, 0xE7, 0xEC),
            NavIcon::Sliders => Color32::from_rgb(0xFF, 0x6B, 0x5E),
            NavIcon::Capture => Color32::from_rgb(0x8B, 0x9B, 0xFF),
            NavIcon::Record => Color32::from_rgb(0xFF, 0x5A, 0x5F),
            NavIcon::History => Color32::from_rgb(0xBE, 0x8B, 0xFF),
            NavIcon::Output => Color32::from_rgb(0x4E, 0xD6, 0xB8),
            NavIcon::ImageHost => Color32::from_rgb(0xFF, 0xC5, 0x3D),
            NavIcon::Ocr => Color32::from_rgb(0x62, 0xC8, 0xFF),
            NavIcon::Translate => Color32::from_rgb(0x7A, 0xA8, 0xFF),
            NavIcon::Shield => Color32::from_rgb(0x5A, 0xD6, 0x8A),
            NavIcon::Info => Color32::from_rgb(0xB6, 0xBD, 0xC9),
            NavIcon::Quit => Color32::from_rgb(0xFF, 0x7A, 0x45),
        }
    }
}

/// 画图标。`rect` 是图标的方形可用区（不是底衬）。
pub fn paint(p: &Painter, icon: NavIcon, rect: Rect, color: Color32) {
    let s = Stroke::new(1.5, color);
    let thin = Stroke::new(1.2, color);
    let pt = |x: f32, y: f32| pos2(rect.min.x + x * rect.width(), rect.min.y + y * rect.height());
    let c = rect.center();
    let u = rect.width();

    match icon {
        // 齿轮：圆 + 8 根短齿
        NavIcon::General => {
            p.circle_stroke(c, u * 0.30, s);
            p.circle_stroke(c, u * 0.10, thin);
            for i in 0..8 {
                let a = std::f32::consts::TAU * (i as f32) / 8.0;
                let (sin, cos) = a.sin_cos();
                p.line_segment(
                    [
                        pos2(c.x + cos * u * 0.34, c.y + sin * u * 0.34),
                        pos2(c.x + cos * u * 0.46, c.y + sin * u * 0.46),
                    ],
                    s,
                );
            }
        }
        // 键盘：外框 + 两排按键短线
        NavIcon::Keyboard => {
            let body = Rect::from_center_size(c, egui::vec2(u * 0.92, u * 0.66));
            p.rect_stroke(body, egui::CornerRadius::from(3), thin, StrokeKind::Middle);
            for row in 0..2 {
                let y = 0.34 + row as f32 * 0.20;
                for i in 0..3 {
                    let x = 0.16 + i as f32 * 0.24;
                    p.line_segment([pt(x, y), pt(x + 0.12, y)], thin);
                }
            }
            p.line_segment([pt(0.32, 0.74), pt(0.68, 0.74)], thin);
        }
        // 工具栏：三条右对齐、长度递减的粗横线，且是红→橙→粉三段色（原版如此）
        NavIcon::Sliders => {
            let strokes = [
                (0.18_f32, 0.04_f32, 0.96_f32, Color32::from_rgb(0xE8, 0x3B, 0x3B)),
                (0.48, 0.30, 0.74, Color32::from_rgb(0xFF, 0x7A, 0x4A)),
                (0.78, 0.10, 0.88, Color32::from_rgb(0xF0, 0x6C, 0x9C)),
            ];
            for (dy, x0, x1, c) in strokes {
                p.line_segment([pt(x0, dy), pt(x1, dy)], Stroke::new(2.0, c));
            }
        }
        // 截图与贴图：一个大选框 + 右下角的选区角标（原版就是这个"框 + 角"构图）
        NavIcon::Capture => {
            p.rect_stroke(
                Rect::from_min_max(pt(0.06, 0.06), pt(0.70, 0.70)),
                egui::CornerRadius::from(2),
                s,
                StrokeKind::Middle,
            );
            p.line_segment([pt(0.56, 0.94), pt(0.94, 0.94)], s);
            p.line_segment([pt(0.94, 0.56), pt(0.94, 0.94)], s);
        }
        // 录制：外环 + 实心点
        NavIcon::Record => {
            p.circle_stroke(c, u * 0.42, s);
            p.circle_filled(c, u * 0.18, color);
        }
        // 历史：时钟（圆 + 指针）
        NavIcon::History => {
            p.circle_stroke(c, u * 0.42, s);
            p.line_segment([pt(0.50, 0.30), pt(0.50, 0.52)], s);
            p.line_segment([pt(0.50, 0.52), pt(0.68, 0.60)], s);
        }
        // 文件与输出：折角文件
        NavIcon::Output => {
            let x0 = 0.20;
            let y0 = 0.06;
            let x1 = 0.80;
            let y1 = 0.94;
            let fold = 0.24;
            p.add(Shape::line(
                vec![
                    pt(x0, y0),
                    pt(x1 - fold, y0),
                    pt(x1, y0 + fold),
                    pt(x1, y1),
                    pt(x0, y1),
                    pt(x0, y0),
                ],
                s,
            ));
            p.add(Shape::line(
                vec![pt(x1 - fold, y0), pt(x1 - fold, y0 + fold), pt(x1, y0 + fold)],
                thin,
            ));
        }
        // 图床：实心云（原版就是一坨实心云：小凸 + 大凸 + 平底）
        NavIcon::ImageHost => {
            let bottom = 0.74_f32;
            p.circle_filled(pt(0.28, 0.56), u * 0.17, color);
            p.circle_filled(pt(0.52, 0.44), u * 0.24, color);
            p.circle_filled(pt(0.74, 0.58), u * 0.16, color);
            p.rect_filled(
                Rect::from_min_max(pt(0.20, 0.52), pt(0.86, bottom)),
                egui::CornerRadius::from(3),
                color,
            );
        }
        // 文字识别：选框 + "A"
        NavIcon::Ocr => {
            p.rect_stroke(
                Rect::from_center_size(c, egui::vec2(u * 0.80, u * 0.80)),
                egui::CornerRadius::from(3),
                thin,
                StrokeKind::Middle,
            );
            p.line_segment([pt(0.36, 0.72), pt(0.50, 0.30)], s);
            p.line_segment([pt(0.50, 0.30), pt(0.64, 0.72)], s);
            p.line_segment([pt(0.41, 0.58), pt(0.59, 0.58)], thin);
        }
        // 翻译：两个方向箭头 + "A/文"
        NavIcon::Translate => {
            p.line_segment([pt(0.10, 0.32), pt(0.72, 0.32)], s);
            p.add(Shape::line(
                vec![pt(0.58, 0.18), pt(0.72, 0.32), pt(0.58, 0.46)],
                s,
            ));
            p.line_segment([pt(0.90, 0.68), pt(0.28, 0.68)], s);
            p.add(Shape::line(
                vec![pt(0.42, 0.54), pt(0.28, 0.68), pt(0.42, 0.82)],
                s,
            ));
        }
        // 权限：盾牌
        NavIcon::Shield => {
            let pts = vec![
                pt(0.50, 0.04),
                pt(0.90, 0.22),
                pt(0.90, 0.52),
                pt(0.50, 0.96),
                pt(0.10, 0.52),
                pt(0.10, 0.22),
                pt(0.50, 0.04),
            ];
            p.add(Shape::line(pts, s));
        }
        // 关于：圆圈 + i
        NavIcon::Info => {
            p.circle_stroke(c, u * 0.42, s);
            p.circle_filled(pt(0.50, 0.30), u * 0.045, color);
            p.line_segment([pt(0.50, 0.44), pt(0.50, 0.70)], s);
        }
        // 退出：电源符号（环 + 上方缺口 + 竖线）
        NavIcon::Quit => {
            let r = u * 0.40;
            let steps = 36;
            let gap = 0.62_f32; // 顶部缺口（弧度）
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                // 从 -90° + gap/2 顺时针走到 270° - gap/2
                let a = -std::f32::consts::FRAC_PI_2
                    + gap / 2.0
                    + t * (std::f32::consts::TAU - gap);
                pts.push(pos2(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            p.add(Shape::line(pts, s));
            p.line_segment([pt(0.50, 0.02), pt(0.50, 0.42)], s);
        }
    }
}
