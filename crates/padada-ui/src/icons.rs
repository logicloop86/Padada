//! 矢量图标。全部用 egui 画笔自绘，不依赖图标字体——
//! 好处是任何语言/DPI 下都不会出现「豆腐块」或糊边。
//!
//! **退役计划（Step 2 登记）**：本模块不再新增图标；`tool_icons` 是编辑器工具栏的
//! 统一矢量库。当前仅 `editor::view` 的浮动工具栏还使用这里的 `Icon::paint`，
//! Step 6 编辑器重做时整体迁入 `tool_icons` 并删除本文件；在此之前保留兼容入口。

use egui::{pos2, vec2, Color32, Painter, Rect, Shape, Stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Select,
    Rect,
    Ellipse,
    Line,
    Arrow,
    Pen,
    Highlighter,
    Mosaic,
    Blur,
    Text,
    Number,
    Eraser,
    Undo,
    Redo,
    Copy,
    Save,
    Pin,
    Close,
    Check,
    Eyedropper,
    Settings,
    Magnifier,
    Move,
    Scroll,
    Upload,
    Record,
}

pub fn paint(p: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let s = Stroke::new(1.7, color);
    let r = rect.shrink(rect.width() * 0.18);
    let map = |x: f32, y: f32| pos2(r.min.x + x * r.width(), r.min.y + y * r.height());
    let l = |a: (f32, f32), b: (f32, f32)| p.line_segment([map(a.0, a.1), map(b.0, b.1)], s);

    match icon {
        Icon::Select => {
            let pts = vec![
                map(0.22, 0.05),
                map(0.22, 0.88),
                map(0.45, 0.66),
                map(0.60, 0.96),
                map(0.72, 0.90),
                map(0.57, 0.60),
                map(0.82, 0.56),
            ];
            p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Rect => {
            p.rect_stroke(
                Rect::from_min_max(map(0.10, 0.18), map(0.90, 0.82)),
                egui::CornerRadius::same(2),
                s,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Ellipse => {
            p.circle_stroke(r.center(), r.width() * 0.42, s);
        }
        Icon::Line => {
            l((0.14, 0.86), (0.86, 0.14));
        }
        Icon::Arrow => {
            l((0.16, 0.84), (0.80, 0.20));
            let head = vec![map(0.86, 0.14), map(0.52, 0.26), map(0.74, 0.48)];
            p.add(Shape::convex_polygon(head, color, Stroke::NONE));
        }
        Icon::Pen => {
            let pts: Vec<_> = (0..7)
                .map(|i| {
                    let t = i as f32 / 6.0;
                    let y = 0.5 + 0.28 * (t * std::f32::consts::TAU * 1.4).sin();
                    map(0.10 + t * 0.80, y)
                })
                .collect();
            p.add(Shape::line(pts, s));
        }
        Icon::Highlighter => {
            let hi = Stroke::new(rect.width() * 0.22, color.gamma_multiply(0.45));
            p.line_segment([map(0.22, 0.78), map(0.78, 0.22)], hi);
            p.line_segment([map(0.10, 0.90), map(0.90, 0.90)], Stroke::new(1.0, color));
        }
        Icon::Mosaic => {
            let cell = r.width() / 3.0;
            for row in 0..3 {
                for col in 0..3 {
                    if (row + col) % 2 == 0 {
                        let min = pos2(r.min.x + col as f32 * cell, r.min.y + row as f32 * cell);
                        p.rect_filled(Rect::from_min_size(min, vec2(cell - 1.0, cell - 1.0)), 0, color);
                    } else {
                        let min = pos2(r.min.x + col as f32 * cell, r.min.y + row as f32 * cell);
                        p.rect_stroke(
                            Rect::from_min_size(min, vec2(cell - 1.0, cell - 1.0)),
                            0,
                            Stroke::new(1.0, color.gamma_multiply(0.5)),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }
        }
        Icon::Blur => {
            let c = r.center();
            for i in 0..3 {
                let rad = r.width() * (0.16 + 0.13 * i as f32);
                let alpha = 1.0 - i as f32 * 0.25;
                p.circle_stroke(c, rad, Stroke::new(1.4, color.gamma_multiply(alpha)));
            }
        }
        Icon::Text => {
            l((0.18, 0.20), (0.82, 0.20));
            l((0.50, 0.20), (0.50, 0.84));
        }
        Icon::Number => {
            p.circle_stroke(r.center(), r.width() * 0.44, s);
            crate::widgets::text_ink_centered(
                p,
                Rect::from_center_size(r.center(), r.size()),
                "1",
                crate::theme::font(rect.width() * 0.52),
                color,
                f32::INFINITY,
            );
        }
        Icon::Eraser => {
            let poly = vec![map(0.18, 0.72), map(0.52, 0.18), map(0.86, 0.42), map(0.52, 0.94)];
            p.add(Shape::convex_polygon(poly, Color32::TRANSPARENT, s));
            p.line_segment([map(0.34, 0.52), map(0.70, 0.76)], Stroke::new(1.2, color));
        }
        Icon::Undo | Icon::Redo => {
            let mirror = matches!(icon, Icon::Redo);
            let x = |v: f32| if mirror { 1.0 - v } else { v };
            let pts: Vec<_> = (0..9)
                .map(|i| {
                    let t = i as f32 / 8.0;
                    let ang = std::f32::consts::PI * (0.15 + t * 0.85);
                    map(
                        x(0.46 - 0.30 * ang.cos()),
                        0.60 - 0.30 * ang.sin(),
                    )
                })
                .collect();
            p.add(Shape::line(pts.clone(), s));
            let tip = pts[0];
            p.line_segment([tip, tip + vec2(0.0, r.height() * 0.28)], s);
        }
        Icon::Copy => {
            let a = Rect::from_min_max(map(0.18, 0.16), map(0.68, 0.66));
            let b = Rect::from_min_max(map(0.34, 0.34), map(0.84, 0.86));
            p.rect_stroke(a, egui::CornerRadius::same(2), s, egui::StrokeKind::Inside);
            p.rect_stroke(b, egui::CornerRadius::same(2), s, egui::StrokeKind::Inside);
        }
        Icon::Save => {
            let body = Rect::from_min_max(map(0.14, 0.14), map(0.86, 0.86));
            p.rect_stroke(body, egui::CornerRadius::same(2), s, egui::StrokeKind::Inside);
            p.line_segment([map(0.34, 0.14), map(0.34, 0.40)], s);
            p.line_segment([map(0.66, 0.14), map(0.66, 0.40)], s);
            p.rect_stroke(
                Rect::from_min_max(map(0.30, 0.58), map(0.70, 0.86)),
                egui::CornerRadius::same(1),
                Stroke::new(1.2, color),
                egui::StrokeKind::Inside,
            );
        }
        Icon::Pin => {
            p.circle_stroke(map(0.50, 0.34), r.width() * 0.24, s);
            l((0.50, 0.58), (0.50, 0.88));
            l((0.34, 0.88), (0.66, 0.88));
        }
        Icon::Close => {
            l((0.20, 0.20), (0.80, 0.80));
            l((0.80, 0.20), (0.20, 0.80));
        }
        Icon::Check => {
            let pts = vec![map(0.16, 0.54), map(0.40, 0.78), map(0.86, 0.22)];
            p.add(Shape::line(pts, Stroke::new(2.2, color)));
        }
        Icon::Eyedropper => {
            l((0.22, 0.82), (0.62, 0.42));
            p.circle_stroke(map(0.68, 0.34), r.width() * 0.20, Stroke::new(1.4, color));
            p.add(Shape::convex_polygon(
                vec![map(0.14, 0.90), map(0.30, 0.72), map(0.26, 0.66)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Settings => {
            let c = r.center();
            p.circle_stroke(c, r.width() * 0.30, s);
            for i in 0..6 {
                let ang = i as f32 * std::f32::consts::TAU / 6.0;
                let a = c + vec2(ang.cos(), ang.sin()) * (r.width() * 0.32);
                let b = c + vec2(ang.cos(), ang.sin()) * (r.width() * 0.46);
                p.line_segment([a, b], Stroke::new(1.6, color));
            }
        }
        Icon::Magnifier => {
            p.circle_stroke(map(0.42, 0.42), r.width() * 0.28, s);
            l((0.63, 0.63), (0.86, 0.86));
        }
        Icon::Move => {
            l((0.50, 0.10), (0.50, 0.90));
            l((0.10, 0.50), (0.90, 0.50));
            for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
                let tip = map(0.50 + dx * 0.40, 0.50 + dy * 0.40);
                let base = map(0.50 + dx * 0.24, 0.50 + dy * 0.24);
                let normal = vec2(-dy, dx) * (r.width() * 0.09);
                p.add(Shape::convex_polygon(
                    vec![tip, base + normal, base - normal],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        Icon::Scroll => {
            // 长截图：左侧上下双箭头 + 右侧三横线（SF: arrow.up.and.down.text.horizontal）
            l((0.24, 0.16), (0.24, 0.84));
            l((0.24, 0.16), (0.14, 0.28));
            l((0.24, 0.16), (0.34, 0.28));
            l((0.24, 0.84), (0.14, 0.72));
            l((0.24, 0.84), (0.34, 0.72));
            l((0.44, 0.22), (0.88, 0.22));
            l((0.44, 0.50), (0.88, 0.50));
            l((0.44, 0.78), (0.88, 0.78));
        }
        Icon::Upload => {
            // 图床上传：云体 + 上箭头
            p.circle_stroke(map(0.36, 0.42), r.width() * 0.16, s);
            p.circle_stroke(map(0.56, 0.38), r.width() * 0.20, s);
            l((0.22, 0.60), (0.80, 0.60));
            l((0.50, 0.86), (0.50, 0.62));
            l((0.50, 0.62), (0.39, 0.73));
            l((0.50, 0.62), (0.61, 0.73));
        }
        Icon::Record => {
            p.circle_stroke(r.center(), r.width() * 0.42, s);
            p.circle_filled(r.center(), r.width() * 0.16, color);
        }
    }
}

/// 圆形强调按钮（确认 / 取消）背景。
pub fn circle_button(p: &Painter, center: egui::Pos2, radius: f32, fill: Color32, icon: Icon, icon_color: Color32) {
    p.circle_filled(center, radius, fill);
    paint(
        p,
        icon,
        Rect::from_center_size(center, vec2(radius * 1.4, radius * 1.4)),
        icon_color,
    );
}