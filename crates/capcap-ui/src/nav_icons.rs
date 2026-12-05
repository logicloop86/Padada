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
            // 下面这批色值全部是 2026-12-05 从真机截图上按图标取最亮像素得到的，
            // 不是"看着差不多"配的：早期凭印象配的色偏紫、偏亮，整条侧栏色调不对。
            NavIcon::General => Color32::from_rgb(0xE4, 0xE7, 0xEC),
            NavIcon::Keyboard => Color32::from_rgb(0x6A, 0xA0, 0xE8),
            NavIcon::Sliders => Color32::from_rgb(0xE4, 0xE7, 0xEC),
            NavIcon::Capture => Color32::from_rgb(0x6C, 0xA2, 0xEB),
            NavIcon::Record => Color32::from_rgb(0xE3, 0x90, 0x9F),
            NavIcon::History => Color32::from_rgb(0xAD, 0x91, 0xEE),
            NavIcon::Output => Color32::from_rgb(0x7E, 0xCA, 0xC6),
            NavIcon::ImageHost => Color32::from_rgb(0xF2, 0xBB, 0x64),
            NavIcon::Ocr => Color32::from_rgb(0x62, 0xC8, 0xFF),
            NavIcon::Translate => Color32::from_rgb(0x7A, 0xA8, 0xFF),
            NavIcon::Shield => Color32::from_rgb(0x5A, 0xD6, 0x8A),
            NavIcon::Info => Color32::from_rgb(0xB6, 0xBD, 0xC9),
            NavIcon::Quit => Color32::from_rgb(0xEB, 0x54, 0x4D),
        }
    }
}

/// 平滑圆周点（`Painter::circle_filled` 在半径 < 4px 时会退化成 4 边形，
/// 小圆点看着像菱形；这里固定 20 边，形状稳定）。
fn smooth_circle(c: egui::Pos2, r: f32, segments: usize) -> Vec<egui::Pos2> {
    (0..segments)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / segments as f32;
            pos2(c.x + a.cos() * r, c.y + a.sin() * r)
        })
        .collect()
}

/// 画图标。`rect` 是图标的方形可用区（不是底衬）。
///
/// `bg` 是图标**所在处的实际底色**（底衬叠在侧栏之后的颜色）。只有需要
/// "挖空"的图标（图床那颗云里的向上箭头）用得到；调用方传
/// `theme::icon_chip_solid(selected, hovered)`，换肤时不会露错底色。
///
/// 风格基准（2026-12-05 从真机 8 倍放大图上量的，别凭印象改）：
/// 真机侧栏图标是**细线描边**为主（1.4–1.6px），只有云、录制圆点这类是实心；
/// 早先按"实心化"猜着改过一轮，整条侧栏变糊、比真机重一档。
pub fn paint(p: &Painter, icon: NavIcon, rect: Rect, color: Color32, bg: Color32) {
    let s = Stroke::new(1.6, color);
    let thin = Stroke::new(1.4, color);
    let pt = |x: f32, y: f32| pos2(rect.min.x + x * rect.width(), rect.min.y + y * rect.height());
    let c = rect.center();
    let u = rect.width();

    match icon {
        // 齿轮：粗环（内孔小）+ 8 根短齿，整体读作实心齿轮。
        NavIcon::General => {
            p.circle_stroke(c, u * 0.25, Stroke::new(4.2, color));
            for i in 0..8 {
                let a = std::f32::consts::TAU * (i as f32) / 8.0
                    + std::f32::consts::TAU / 16.0;
                let (sin, cos) = a.sin_cos();
                p.line_segment(
                    [
                        pos2(c.x + cos * u * 0.27, c.y + sin * u * 0.27),
                        pos2(c.x + cos * u * 0.45, c.y + sin * u * 0.45),
                    ],
                    Stroke::new(2.2, color),
                );
            }
        }
        // 键盘：细线扁框 + 上排 4 个横点 + 下排 1 条空格横（真机就是这个键盘符号）
        NavIcon::Keyboard => {
            let body = Rect::from_center_size(c, egui::vec2(u * 0.94, u * 0.50));
            p.rect_stroke(
                body,
                egui::CornerRadius::from(2),
                Stroke::new(1.2, color),
                StrokeKind::Inside,
            );
            for i in 0..4 {
                let x = 0.15 + i as f32 * 0.19;
                p.line_segment([pt(x, 0.42), pt(x + 0.10, 0.42)], Stroke::new(1.1, color));
            }
            p.line_segment([pt(0.24, 0.60), pt(0.76, 0.60)], Stroke::new(1.1, color));
        }
        // 工具栏：三行滑杆，每行一个空心圆环滑块 —— 单色，颜色只能来自调用方。
        NavIcon::Sliders => {
            for (dy, knob) in [(0.24_f32, 0.66_f32), (0.50, 0.36), (0.76, 0.62)] {
                p.line_segment([pt(0.08, dy), pt(0.92, dy)], Stroke::new(1.15, color));
                p.circle_stroke(pt(knob, dy), u * 0.045, Stroke::new(1.05, color));
            }
        }
        // 截图与贴图：一个大选框 + 右下角的选区角标（原版就是这个"框 + 角"构图）
        NavIcon::Capture => {
            p.rect_stroke(
                Rect::from_min_max(pt(0.12, 0.10), pt(0.68, 0.66)),
                egui::CornerRadius::from(2),
                Stroke::new(1.6, color),
                StrokeKind::Middle,
            );
            p.line_segment([pt(0.66, 0.92), pt(0.92, 0.92)], Stroke::new(1.4, color));
            p.line_segment([pt(0.92, 0.66), pt(0.92, 0.92)], Stroke::new(1.4, color));
        }
        // 录制：外环 + 实心点
        NavIcon::Record => {
            p.circle_stroke(c, u * 0.40, Stroke::new(1.7, color));
            p.add(Shape::convex_polygon(smooth_circle(c, u * 0.175, 20), color, Stroke::NONE));
        }
        // 历史：时钟（圆 + 指针）
        NavIcon::History => {
            p.circle_stroke(c, u * 0.40, Stroke::new(1.4, color));
            p.line_segment([pt(0.50, 0.32), pt(0.50, 0.50)], Stroke::new(1.4, color));
            p.line_segment([pt(0.50, 0.50), pt(0.64, 0.55)], Stroke::new(1.4, color));
        }
        // 文件与输出：描边文档 + 右上折角（真机内部是空的，填充会变"色块"）
        NavIcon::Output => {
            let d = 0.20;
            p.add(Shape::line(
                vec![
                    pt(0.22, 0.06),
                    pt(0.78 - d, 0.06),
                    pt(0.78, 0.06 + d),
                    pt(0.78, 0.94),
                    pt(0.22, 0.94),
                    pt(0.22, 0.06),
                ],
                Stroke::new(1.4, color),
            ));
        }
        // 图床：实心云 + **挖空**的向上箭头（箭头用底衬实色抠，不能用半透明白）
        NavIcon::ImageHost => {
            p.circle_filled(pt(0.30, 0.58), u * 0.17, color);
            p.circle_filled(pt(0.50, 0.46), u * 0.25, color);
            p.circle_filled(pt(0.70, 0.58), u * 0.16, color);
            p.rect_filled(
                Rect::from_min_max(pt(0.14, 0.54), pt(0.86, 0.82)),
                egui::CornerRadius::from(4),
                color,
            );
            let cut = Stroke::new(1.3, bg);
            p.line_segment([pt(0.50, 0.79), pt(0.50, 0.57)], cut);
            p.add(Shape::line(vec![pt(0.44, 0.64), pt(0.50, 0.56), pt(0.56, 0.64)], cut));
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
            let steps = 40;
            let gap = 1.00_f32; // 顶部缺口（弧度）：真机缺口很宽，不是小豁口
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = -std::f32::consts::FRAC_PI_2
                    + gap / 2.0
                    + t * (std::f32::consts::TAU - gap);
                pts.push(pos2(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            p.add(Shape::line(pts, Stroke::new(1.6, color)));
            p.line_segment([pt(0.50, 0.08), pt(0.50, 0.36)], Stroke::new(1.6, color));
        }
    }
}
