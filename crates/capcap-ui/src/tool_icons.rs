//! 工具条图标的**唯一绘制入口**。
//!
//! CapCap 用 SF Symbols（矢量符号）。egui 没有符号库，所以这里按 16×16 网格
//! 手绘同一套图形语言：细线、圆头端点、统一笔画宽度。
//!
//! # 约定
//!
//! - 所有图标都按 **16×16 设计网格** 写坐标（`p(x, y)`），绘制时等比映射到传入的
//!   `rect`。同一个图标在 15px 的工具格和 9px 的预览条里形状一致，不需要两套代码。
//! - 颜色只由调用方给（`color`），本文件不认识「选中」「危险」这些语义。
//! - 需要文字的图标（序号 1 / Aa）走同一个字体，不另建字体。

use capcap_core::toolbar::ToolbarItem;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

struct Icon<'a> {
    painter: &'a Painter,
    rect: Rect,
    color: Color32,
    /// 设计网格边长（描边宽度按它换算）
    stroke_w: f32,
}

impl<'a> Icon<'a> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(
            self.rect.min.x + x / 16.0 * self.rect.width(),
            self.rect.min.y + y / 16.0 * self.rect.height(),
        )
    }

    fn s(&self, v: f32) -> f32 {
        v / 16.0 * self.rect.width().min(self.rect.height())
    }

    fn stroke(&self) -> Stroke {
        Stroke::new(self.s(self.stroke_w), self.color)
    }

    fn line(&self, a: (f32, f32), b: (f32, f32)) {
        self.painter
            .line_segment([self.p(a.0, a.1), self.p(b.0, b.1)], self.stroke());
    }

    fn poly(&self, pts: &[(f32, f32)], closed: bool) {
        let points: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        if closed {
            self.painter.add(Shape::closed_line(points, self.stroke()));
        } else {
            self.painter.add(Shape::line(points, self.stroke()));
        }
    }

    fn circle(&self, c: (f32, f32), r: f32) {
        self.painter
            .circle_stroke(self.p(c.0, c.1), self.s(r), self.stroke());
    }

    fn disc(&self, c: (f32, f32), r: f32) {
        self.painter
            .circle_filled(self.p(c.0, c.1), self.s(r), self.color);
    }

    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) {
        let r = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.painter.rect_stroke(
            r,
            egui::CornerRadius::same((self.s(radius) as u8).max(1)),
            self.stroke(),
            StrokeKind::Middle,
        );
    }

    fn rect_fill(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) {
        let r = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.painter.rect_filled(
            r,
            egui::CornerRadius::same((self.s(radius) as u8).max(1)),
            self.color,
        );
    }

    /// 半透明填充的圆角矩形（真机里"高亮块""遮罩块"这类图标是淡填充 + 描边）。
    fn rect_fill_soft(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, alpha: f32) {
        let r = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.painter.rect_filled(
            r,
            egui::CornerRadius::same((self.s(radius) as u8).max(1)),
            self.color.gamma_multiply(alpha),
        );
    }

    /// 三角形填充（箭头头部、图钉尖、光标）。
    fn tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32)) {
        self.painter.add(Shape::convex_polygon(
            vec![self.p(a.0, a.1), self.p(b.0, b.1), self.p(c.0, c.1)],
            self.color,
            Stroke::NONE,
        ));
    }

    /// 图标内的文字（序号、Aa）。字号按网格换算，居中于给定点。
    fn text(&self, at: (f32, f32), size: f32, text: &str) {
        self.painter.text(
            self.p(at.0, at.1),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(self.s(size)),
            self.color,
        );
    }

    /// 虚线圆角矩形（裁剪框、空槽位共用同一套节奏）。
    fn dash_rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, dash: f32, gap: f32) {
        let a = self.p(x0, y0);
        let b = self.p(x1, y1);
        let r = self.s(radius);
        let d = self.s(dash);
        let g = self.s(gap);

        // 四条边各切成 dash 段；圆角处留空（1.5px 网格内的圆角在 15px 图标里看不出来）
        let mut segs: Vec<[Pos2; 2]> = Vec::new();
        let mut push_edge = |from: Pos2, to: Pos2| {
            let len = (to - from).length();
            let mut t = r;
            while t < len - r {
                let end = (t + d).min(len - r);
                if end > t {
                    segs.push([from + (to - from) * (t / len), from + (to - from) * (end / len)]);
                }
                t = end + g;
            }
        };
        push_edge(Pos2::new(a.x + r, a.y), Pos2::new(b.x - r, a.y));
        push_edge(Pos2::new(b.x, a.y + r), Pos2::new(b.x, b.y - r));
        push_edge(Pos2::new(b.x - r, b.y), Pos2::new(a.x + r, b.y));
        push_edge(Pos2::new(a.x, b.y - r), Pos2::new(a.x, a.y + r));
        for s in segs {
            self.painter.line_segment(s, self.stroke());
        }
    }
}

/// 画一个工具图标。`rect` 是 16:16 的方形绘制区（调用方负责居中）。
pub fn paint(painter: &Painter, rect: Rect, item: ToolbarItem, color: Color32) {
    let i = Icon {
        painter,
        rect,
        color,
        stroke_w: W,
    };
    paint_shape(&i, item);
}

/// 笔画宽度（16 网格单位）。1.3 ≈ SF Symbols 的 regular 观感。
const W: f32 = 1.3;

fn paint_shape(i: &Icon<'_>, item: ToolbarItem) {
    use ToolbarItem::*;
    match item {
        Rectangle => i.rect(0.2, 0.6, 15.8, 15.4, 1.6),
        Ellipse => i.circle((8.0, 8.0), 6.2),
        Line => i.line((2.4, 13.6), (13.6, 2.4)),
        Arrow => {
            i.line((3.0, 13.0), (12.6, 3.4));
            i.poly(&[(12.9, 3.1), (12.9, 8.2)], false);
            i.poly(&[(12.9, 3.1), (7.8, 3.1)], false);
        }
        Pen => {
            // 笔尖：顶点 + 两条斜边 + 底部横线的 A 形
            i.poly(&[(8.0, 2.4), (4.2, 13.2)], false);
            i.poly(&[(8.0, 2.4), (11.8, 13.2)], false);
            i.line((5.9, 9.2), (10.1, 9.2));
        }
        Marker => {
            // 荧光笔：笔身斜置 + 笔尖 + 下方一道横线
            i.poly(&[(4.6, 10.6), (10.4, 4.8), (12.6, 7.0), (6.8, 12.8)], true);
            i.poly(&[(4.6, 10.6), (6.8, 12.8), (3.0, 13.6)], true);
            i.line((2.4, 15.0), (13.6, 15.0));
        }
        Spotlight => {
            // 真机是"扁的淡填充块 + 细描边"，不是双层空心框
            i.rect_fill_soft(1.0, 3.4, 15.0, 12.6, 1.6, 0.50);
            i.rect(1.0, 3.4, 15.0, 12.6, 1.6);
        }
        Mosaic => {
            for row in 0..3 {
                for col in 0..4 {
                    let x = 2.9 + col as f32 * 3.4;
                    let y = 3.4 + row as f32 * 4.4;
                    i.circle((x, y), 1.3);
                }
            }
        }
        Eraser => {
            // 斜置的橡皮块 + 分界线
            i.poly(&[(2.2, 9.4), (9.2, 3.0), (13.8, 7.6), (6.8, 14.0)], true);
            i.line((6.4, 6.0), (10.8, 10.4));
        }
        Numbered => {
            i.circle((8.0, 8.0), 6.4);
            i.text((8.0, 8.4), 8.6, "1");
        }
        Text => {
            i.text((8.0, 8.6), 11.0, "Aa");
        }
        Emoji => {
            i.circle((8.0, 8.0), 6.4);
            i.disc((5.9, 6.6), 0.85);
            i.disc((10.1, 6.6), 0.85);
            i.poly(&[(5.2, 9.4), (6.4, 10.8), (8.0, 11.2), (9.6, 10.8), (10.8, 9.4)], false);
        }
        InsertImage => {
            i.rect(1.6, 3.4, 14.4, 12.6, 2.2);
            i.poly(&[(2.6, 11.4), (6.2, 7.4), (9.0, 10.4), (11.0, 8.6), (13.4, 11.4)], false);
            i.disc((10.6, 6.0), 1.05);
        }
        ColorPicker => {
            // 吸管：斜柄 + 头部圆环 + 尖端
            i.line((6.4, 12.4), (11.4, 7.4));
            i.line((5.4, 11.4), (7.4, 13.4));
            i.circle((12.2, 5.4), 2.3);
            i.poly(&[(4.4, 13.0), (3.0, 14.2), (4.0, 14.6)], true);
        }
        Magnifier => {
            i.circle((7.0, 7.0), 4.6);
            i.line((10.4, 10.4), (13.6, 13.6));
            i.line((5.0, 7.0), (9.0, 7.0));
            i.line((7.0, 5.0), (7.0, 9.0));
        }
        Rotate => {
            // 画面框 + 右上旋转箭头
            i.rect(2.2, 5.4, 10.4, 13.6, 1.8);
            i.poly(&[(11.0, 2.6), (14.2, 4.4), (11.0, 6.2)], false);
        }
        Beautify => {
            // 一大一小两颗四角星（sparkles）
            i.poly(&[(7.0, 2.2), (8.3, 6.0), (12.0, 7.3), (8.3, 8.6), (7.0, 12.4), (5.7, 8.6), (2.0, 7.3), (5.7, 6.0)], true);
            i.poly(&[(12.4, 9.6), (13.2, 11.6), (15.2, 12.4), (13.2, 13.2), (12.4, 15.2), (11.6, 13.2), (9.6, 12.4), (11.6, 11.6)], true);
        }
        Crop => {
            i.dash_rect(2.6, 2.6, 13.4, 13.4, 2.2, 1.6, 1.3);
            for (x, y) in [(2.6, 2.6), (13.4, 2.6), (2.6, 13.4), (13.4, 13.4)] {
                i.rect_fill(x - 0.9, y - 0.9, x + 0.9, y + 0.9, 0.4);
            }
        }
        Ocr => {
            // 气泡 + 内部"字"形方块
            i.rect(1.8, 2.8, 14.2, 11.4, 2.4);
            i.poly(&[(5.0, 11.4), (5.0, 14.4), (8.4, 11.4)], false);
            i.rect(4.6, 5.4, 11.4, 9.0, 1.2);
            i.line((4.6, 7.2), (11.4, 7.2));
            i.line((7.2, 5.4), (7.2, 9.0));
        }
        ScreenshotTranslate => {
            // 两个重叠气泡：左 A，右 文
            i.rect(1.4, 2.6, 9.4, 9.2, 2.2);
            i.text((5.4, 6.0), 6.6, "A");
            i.rect(6.6, 6.6, 14.6, 13.2, 2.2);
            i.text((10.6, 10.0), 6.0, "文");
        }
        Undo => {
            i.poly(&[(2.8, 9.2), (2.8, 5.6)], false);
            i.poly(&[(2.6, 5.3), (5.9, 5.3)], false);
            i.poly(&[(2.7, 5.4), (9.4, 5.4), (12.8, 8.2), (12.9, 11.2), (10.2, 13.4), (4.6, 13.4)], false);
        }
        Redo => {
            i.poly(&[(13.2, 9.2), (13.2, 5.6)], false);
            i.poly(&[(13.4, 5.3), (10.1, 5.3)], false);
            i.poly(&[(13.3, 5.4), (6.6, 5.4), (3.2, 8.2), (3.1, 11.2), (5.8, 13.4), (11.4, 13.4)], false);
        }
        MoveSelection => {
            i.line((8.0, 2.6), (8.0, 13.4));
            i.line((2.6, 8.0), (13.4, 8.0));
            i.tri((8.0, 1.6), (6.6, 3.8), (9.4, 3.8));
            i.tri((8.0, 14.4), (6.6, 12.2), (9.4, 12.2));
            i.tri((1.6, 8.0), (3.8, 6.6), (3.8, 9.4));
            i.tri((14.4, 8.0), (12.2, 6.6), (12.2, 9.4));
        }
        ScrollCapture => {
            // 四角取景框 + 上下小箭头
            i.poly(&[(1.8, 5.6), (1.8, 3.0), (4.4, 3.0)], false);
            i.poly(&[(11.6, 3.0), (14.2, 3.0), (14.2, 5.6)], false);
            i.poly(&[(1.8, 10.4), (1.8, 13.0), (4.4, 13.0)], false);
            i.poly(&[(11.6, 13.0), (14.2, 13.0), (14.2, 10.4)], false);
            i.poly(&[(8.0, 5.2), (6.2, 7.4), (9.8, 7.4)], true);
            i.poly(&[(8.0, 10.8), (6.2, 8.6), (9.8, 8.6)], true);
        }
        Upload => {
            // 云 + 上升箭头
            i.poly(
                &[
                    (3.2, 10.6),
                    (2.0, 10.6),
                    (1.6, 8.2),
                    (2.4, 6.4),
                    (4.4, 5.6),
                    (6.0, 3.0),
                    (9.4, 2.8),
                    (11.4, 4.6),
                    (12.8, 5.0),
                    (14.0, 7.4),
                    (13.2, 10.6),
                    (12.0, 10.6),
                ],
                false,
            );
            i.line((8.0, 15.2), (8.0, 7.6));
            i.poly(&[(8.0, 6.4), (6.2, 8.8)], false);
            i.poly(&[(8.0, 6.4), (9.8, 8.8)], false);
        }
        Save => {
            // 托盘 + 向下箭头
            i.poly(&[(2.8, 9.6), (2.8, 13.2), (13.2, 13.2), (13.2, 9.6)], false);
            i.line((8.0, 2.4), (8.0, 9.6));
            i.poly(&[(8.0, 10.8), (5.8, 8.2)], false);
            i.poly(&[(8.0, 10.8), (10.2, 8.2)], false);
        }
        Pin => {
            i.line((5.6, 2.4), (10.4, 2.4));
            i.poly(&[(6.6, 2.4), (6.6, 6.6), (5.0, 8.8), (11.0, 8.8), (9.4, 6.6), (9.4, 2.4)], false);
            i.line((8.0, 8.9), (8.0, 14.0));
        }
        Record => {
            i.circle((8.0, 8.0), 6.2);
            i.disc((8.0, 8.0), 3.0);
        }
        Close => {
            i.line((3.4, 3.4), (12.6, 12.6));
            i.line((12.6, 3.4), (3.4, 12.6));
        }
        Confirm => {
            i.poly(&[(2.6, 8.4), (6.4, 12.2), (13.4, 3.8)], false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capcap_core::toolbar::ToolbarItem;

    /// 每个工具都必须有图标分支（漏一个就会画成空白格，很难发现）。
    #[test]
    fn 每个工具都有图标() {
        for item in ToolbarItem::ALL {
            let ctx = egui::Context::default();
            // egui 0.37 没有 Context::run，测试里手动 begin_pass
            ctx.begin_pass(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 100.0))),
                ..Default::default()
            });
            let p = egui::Painter::new(
                ctx.clone(),
                egui::LayerId::new(egui::Order::Foreground, egui::Id::new("icons")),
                Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0)),
            );
            // 画到画布外，避免任何形状被裁剪处理影响
            paint(
                &p,
                Rect::from_min_size(egui::Pos2::new(10.0, 10.0), egui::vec2(16.0, 16.0)),
                item,
                Color32::WHITE,
            );
        }
    }
}
