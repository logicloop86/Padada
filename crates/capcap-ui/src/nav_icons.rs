//! 设置侧栏的导航图标。
//!
//! 与 `icons.rs` 分开维护：那里是编辑器工具图标（画笔/马赛克/文字…），
//! 这里是设置页导航图标。两者的复用范围完全不同，混在一起会互相牵制。
//! 全部用画笔自绘，坐标按 0..1 归一化，因此在任何尺寸下都不糊边。

use egui::{pos2, Color32, Painter, Rect, Shape, Stroke};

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

pub fn paint(p: &Painter, icon: NavIcon, rect: Rect, color: Color32) {
    let s = Stroke::new(1.4, color);
    let pt = |x: f32, y: f32| pos2(rect.min.x + x * rect.width(), rect.min.y + y * rect.height());

    match icon {
        // 齿轮：圆 + 8 根齿
        NavIcon::General => {
            p.circle_stroke(rect.center(), rect.width() * 0.22, s);
            for i in 0..8 {
                let a = std::f32::consts::TAU * (i as f32) / 8.0;
                let (sin, cos) = a.sin_cos();
                let c = rect.center();
                let r0 = rect.width() * 0.30;
                let r1 = rect.width() * 0.44;
                p.line_segment(
                    [
                        pos2(c.x + cos * r0, c.y + sin * r0),
                        pos2(c.x + cos * r1, c.y + sin * r1),
                    ],
                    s,
                );
            }
        }
        // 键盘：圆角矩形 + 三个按键点
        NavIcon::Keyboard => {
            let body = Rect::from_center_size(rect.center(), rect.size() * 0.86);
            p.rect_stroke(body, egui::CornerRadius::from(3), s, egui::StrokeKind::Middle);
            for i in 0..3 {
                let x = 0.24 + i as f32 * 0.26;
                p.line_segment([pt(x, 0.56), pt(x + 0.10, 0.56)], s);
            }
        }
        // 滑块：三条带节点的横线
        NavIcon::Sliders => {
            for (i, knob) in [0.70_f32, 0.34, 0.58].iter().enumerate() {
                let y = 0.26 + i as f32 * 0.24;
                p.line_segment([pt(0.14, y), pt(0.86, y)], s);
                p.circle_filled(pt(*knob, y), rect.width() * 0.075, color);
            }
        }
        // 截图：四角取景框 + 一条对角线
        NavIcon::Capture => {
            let a = rect.width() * 0.30;
            let (x0, y0) = (rect.min.x, rect.min.y);
            let (x1, y1) = (rect.max.x, rect.max.y);
            p.line_segment([pos2(x0, y0 + a), pos2(x0, y0)], s);
            p.line_segment([pos2(x0, y0), pos2(x0 + a, y0)], s);
            p.line_segment([pos2(x1 - a, y0), pos2(x1, y0)], s);
            p.line_segment([pos2(x1, y0), pos2(x1, y0 + a)], s);
            p.line_segment([pos2(x0, y1 - a), pos2(x0, y1)], s);
            p.line_segment([pos2(x0, y1), pos2(x0 + a, y1)], s);
            p.line_segment([pos2(x1 - a, y1), pos2(x1, y1)], s);
            p.line_segment([pos2(x1, y1), pos2(x1, y1 - a)], s);
            let inner = rect.shrink(rect.width() * 0.30);
            p.rect_stroke(inner, egui::CornerRadius::from(1), s, egui::StrokeKind::Middle);
        }
        // 录制：圆环 + 实心圆点
        NavIcon::Record => {
            p.circle_stroke(rect.center(), rect.width() * 0.40, s);
            p.circle_filled(rect.center(), rect.width() * 0.20, color);
        }
        // 历史：时钟
        NavIcon::History => {
            p.circle_stroke(rect.center(), rect.width() * 0.40, s);
            p.line_segment([rect.center(), pt(0.5, 0.26)], s);
            p.line_segment([rect.center(), pt(0.70, 0.56)], s);
        }
        // 文件与输出：文件夹
        NavIcon::Output => {
            let body = Rect::from_min_max(pt(0.12, 0.30), pt(0.88, 0.80));
            p.rect_stroke(body, egui::CornerRadius::from(2), s, egui::StrokeKind::Middle);
            p.line_segment([pt(0.12, 0.30), pt(0.12, 0.20)], s);
            p.line_segment([pt(0.12, 0.20), pt(0.44, 0.20)], s);
            p.line_segment([pt(0.44, 0.20), pt(0.50, 0.30)], s);
        }
        // 图床：云 + 上箭头
        NavIcon::ImageHost => {
            p.add(Shape::line(
                vec![
                    pt(0.20, 0.62),
                    pt(0.16, 0.46),
                    pt(0.30, 0.34),
                    pt(0.44, 0.40),
                    pt(0.62, 0.32),
                    pt(0.78, 0.44),
                    pt(0.80, 0.62),
                ],
                s,
            ));
            p.line_segment([pt(0.50, 0.80), pt(0.50, 0.48)], s);
            p.line_segment([pt(0.50, 0.48), pt(0.38, 0.60)], s);
            p.line_segment([pt(0.50, 0.48), pt(0.62, 0.60)], s);
        }
        // 文字识别：扫描框 + 两条文字线
        NavIcon::Ocr => {
            let a = rect.width() * 0.26;
            p.line_segment([pt(0.0, 0.26), pt(0.0, 0.0)], s);
            p.line_segment([pt(0.0, 0.0), pt(0.26, 0.0)], s);
            p.line_segment([pt(1.0, 0.0), pt(0.74, 0.0)], s);
            p.line_segment([pt(1.0, 0.0), pt(1.0, 0.26)], s);
            p.line_segment([pt(0.0, 1.0 - 0.26), pt(0.0, 1.0)], s);
            p.line_segment([pt(1.0, 1.0), pt(1.0, 1.0 - 0.26)], s);
            p.line_segment([pt(0.28, 0.44), pt(0.72, 0.44)], s);
            p.line_segment([pt(0.28, 0.62), pt(0.58, 0.62)], s);
            let _ = a;
        }
        // 翻译：地球（圆 + 经线 + 纬线）
        NavIcon::Translate => {
            p.circle_stroke(rect.center(), rect.width() * 0.40, s);
            p.line_segment([pt(0.5, 0.10), pt(0.5, 0.90)], s);
            p.add(Shape::line(
                vec![
                    pt(0.5, 0.16),
                    pt(0.26, 0.32),
                    pt(0.22, 0.50),
                    pt(0.26, 0.70),
                    pt(0.5, 0.84),
                ],
                s,
            ));
            p.add(Shape::line(
                vec![
                    pt(0.5, 0.16),
                    pt(0.74, 0.32),
                    pt(0.78, 0.50),
                    pt(0.74, 0.70),
                    pt(0.5, 0.84),
                ],
                s,
            ));
            p.line_segment([pt(0.10, 0.5), pt(0.90, 0.5)], s);
        }
        // 权限：盾牌 + 勾
        NavIcon::Shield => {
            p.add(Shape::line(
                vec![
                    pt(0.5, 0.06),
                    pt(0.88, 0.24),
                    pt(0.82, 0.66),
                    pt(0.5, 0.94),
                    pt(0.18, 0.66),
                    pt(0.12, 0.24),
                    pt(0.5, 0.06),
                ],
                s,
            ));
            p.add(Shape::line(vec![pt(0.34, 0.48), pt(0.46, 0.62), pt(0.68, 0.36)], s));
        }
        // 关于：圆 + i
        NavIcon::Info => {
            p.circle_stroke(rect.center(), rect.width() * 0.40, s);
            p.circle_filled(pt(0.5, 0.30), rect.width() * 0.055, color);
            p.line_segment([pt(0.5, 0.44), pt(0.5, 0.70)], s);
        }
        // 退出：电源符号
        NavIcon::Quit => {
            p.circle_stroke(rect.center(), rect.width() * 0.38, s);
            p.line_segment([pt(0.5, 0.08), pt(0.5, 0.46)], s);
        }
    }
}
