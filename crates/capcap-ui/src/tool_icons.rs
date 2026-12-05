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
    /// 图标**身后**的实色。真机第 2、3 行有不少 SF Symbols 的 filled 变体
    /// （实心笑脸、实心图片框、实心气泡…），内部细节是"挖空"露底，
    /// 拿不到底色就只能当空心图，观感完全不同。
    bg: Color32,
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

    /// 指定粗细的线段（默认 `line` 用统一 W，个别图标需要更重的笔画）。
    fn line_w(&self, a: (f32, f32), b: (f32, f32), w: f32) {
        self.painter.line_segment(
            [self.p(a.0, a.1), self.p(b.0, b.1)],
            Stroke::new(self.s(w), self.color),
        );
    }

    /// 圆头线段。真机 SF Symbols 的线端是圆的；egui 的线端是平头，
    /// 所以两端各补一个半径 `w/2` 的实心小圆把方角磨圆。
    fn line_cap(&self, a: (f32, f32), b: (f32, f32), w: f32) {
        self.painter.line_segment(
            [self.p(a.0, a.1), self.p(b.0, b.1)],
            Stroke::new(self.s(w), self.color),
        );
        let r = self.s(w) * 0.5;
        self.painter.circle_filled(self.p(a.0, a.1), r, self.color);
        self.painter.circle_filled(self.p(b.0, b.1), r, self.color);
    }

    /// 用底色"挖空"一段线（实心图标里的内部细节）。
    fn cut_line(&self, a: (f32, f32), b: (f32, f32), w: f32) {
        self.painter.line_segment(
            [self.p(a.0, a.1), self.p(b.0, b.1)],
            Stroke::new(self.s(w), self.bg),
        );
    }

    /// 用底色"挖空"一个实心圆。
    fn cut_disc(&self, c: (f32, f32), r: f32) {
        self.painter.circle_filled(self.p(c.0, c.1), self.s(r), self.bg);
    }

    /// 用底色"挖空"一条折线/多边形。
    fn cut_poly(&self, pts: &[(f32, f32)], closed: bool) {
        let points: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        if closed {
            self.painter.add(Shape::closed_line(points, Stroke::new(self.s(1.3), self.bg)));
        } else {
            self.painter.add(Shape::line(points, Stroke::new(self.s(1.3), self.bg)));
        }
    }

    /// 指定粗细的圆角矩形描边（个别图标边框比统一 W 更粗）。
    fn rect_w(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, w: f32) {
        let r = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.painter.rect_stroke(
            r,
            egui::CornerRadius::same((self.s(radius) as u8).max(1)),
            Stroke::new(self.s(w), self.color),
            egui::StrokeKind::Inside,
        );
    }

    /// 用底色"挖空"一个实心三角（箭头头部常用）。
    fn cut_tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32)) {
        self.painter.add(Shape::convex_polygon(
            vec![self.p(a.0, a.1), self.p(b.0, b.1), self.p(c.0, c.1)],
            self.bg,
            Stroke::NONE,
        ));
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

}

/// 画一个工具图标。`rect` 是 16:16 的方形绘制区（调用方负责居中）。
pub fn paint(painter: &Painter, rect: Rect, item: ToolbarItem, color: Color32, bg: Color32) {
    let i = Icon {
        painter,
        rect,
        color,
        bg,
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
            // 笔身是细长斜矩形（不是方块），笔尖贴在左下尾端
            i.poly(&[(2.8, 9.6), (9.4, 3.0), (11.9, 5.5), (5.3, 12.1)], true);
            i.tri((2.8, 9.6), (5.3, 12.1), (1.3, 12.3));
            i.line_w((1.0, 14.9), (14.2, 14.9), 1.3);
        }
        Spotlight => {
            // 真机是"扁的淡填充块 + 细描边"，不是双层空心框
            i.rect_fill_soft(0.9, 3.2, 15.1, 12.8, 1.8, 0.55);
            i.rect_w(0.9, 3.2, 15.1, 12.8, 1.8, 2.0);
        }
        Mosaic => {
            for row in 0..3 {
                for col in 0..4 {
                    let x = 3.1 + col as f32 * 3.55;
                    let y = 3.5 + row as f32 * 4.55;
                    i.painter.circle_stroke(
                        i.p(x, y),
                        i.s(1.55),
                        Stroke::new(i.s(0.95), i.color),
                    );
                }
            }
        }
        Eraser => {
            // 斜置的橡皮块 + 分界线
            i.poly(&[(1.4, 9.2), (8.4, 2.2), (14.6, 8.4), (7.6, 15.4)], true);
            i.line_w((3.4, 10.4), (8.4, 5.4), 1.4);
        }
        Numbered => {
            i.circle((8.0, 8.0), 6.4);
            i.text((8.0, 8.1), 9.8, "1");
        }
        Text => {
            i.text((8.0, 8.4), 9.8, "Aa");
        }
        Emoji => {
            // 真机是实心笑脸：整圆填充，眼睛和嘴是挖空的
            i.disc((8.0, 8.0), 6.6);
            i.cut_disc((5.9, 6.3), 1.0);
            i.cut_disc((10.1, 6.3), 1.0);
            i.cut_poly(
                &[(4.7, 8.9), (5.9, 10.6), (8.0, 11.4), (10.1, 10.6), (11.3, 8.9)],
                false,
            );
        }
        InsertImage => {
            // 真机是实心白底 + 挖空的山与太阳
            i.rect_fill(1.2, 3.0, 14.8, 13.0, 2.2);
            i.cut_poly(
                &[(1.2, 13.0), (5.6, 7.4), (8.8, 11.0), (10.8, 9.2), (14.8, 13.0)],
                false,
            );
            i.cut_disc((4.6, 5.8), 1.2);
        }
        ColorPicker => {
            // 真机是实心滴管：粗斜柄 + 实心圆头 + 尖嘴
            i.poly(&[(3.9, 10.9), (9.6, 5.2), (10.7, 6.3), (5.0, 12.0)], true);
            i.poly(&[(5.2, 11.7), (10.9, 6.0)], false);
            i.disc((11.8, 4.0), 2.8);
            i.tri((4.2, 10.6), (2.2, 13.4), (3.7, 14.0));
        }
        Magnifier => {
            i.circle((7.0, 7.0), 4.6);
            i.line((10.4, 10.4), (13.6, 13.6));
            i.line((5.0, 7.0), (9.0, 7.0));
            i.line((7.0, 5.0), (7.0, 9.0));
        }
        Rotate => {
            // 画面框 + 右上角朝外的斜箭头（真机箭头是"↗ + 两条短臂"，不是三角）
            i.rect(2.4, 6.2, 10.2, 14.0, 1.7);
            i.line((9.6, 5.0), (13.8, 1.6));
            i.poly(&[(14.0, 1.4), (14.0, 5.0)], false);
            i.poly(&[(14.0, 1.4), (10.4, 1.4)], false);
        }
        Beautify => {
            // 真机是**实心**四角星（描边星星观感完全不同）。
            // 凹多边形不能直接用 convex_polygon，用四个三角形从中心拼。
            four_point_star(i, (6.4, 6.6), 5.4, 1.6);
            four_point_star(i, (13.0, 12.6), 2.6, 0.85);
        }
        Crop => {
            // 真机：四角是**圆头短括号**（臂长仅 2.6 格、端点圆润），
            // 中间是一块淡灰的"马赛克图"（实心淡填充 + 4×4 细缝），不是空心方框。
            // 顺序：先马赛克、后括号 —— 反过来括号会被淡填充盖住。
            i.rect_fill_soft(5.3, 5.2, 10.7, 10.8, 0.55, 0.26);
            for k in 1..4 {
                let kf = k as f32;
                let x = 5.3 + kf * 1.8;
                let y = 5.2 + kf * 1.867;
                i.cut_line((x, 5.2), (x, 10.8), 0.5);
                i.cut_line((5.3, y), (10.7, y), 0.5);
            }
            let w = 1.35;
            for (hx, hy, sx, sy) in [
                (3.8f32, 3.8f32, 1.0f32, 1.0f32),
                (12.2, 3.8, -1.0, 1.0),
                (3.8, 12.2, 1.0, -1.0),
                (12.2, 12.2, -1.0, -1.0),
            ] {
                i.line_cap((hx, hy), (hx + sx * 2.2, hy), w);
                i.line_cap((hx, hy), (hx, hy + sy * 2.2), w);
            }
        }
        Ocr => {
            // 真机是实心气泡 + 挖空的"文"（田字近似）
            i.rect_fill(2.0, 3.0, 14.0, 11.2, 2.2);
            i.tri((4.6, 11.0), (4.6, 14.2), (8.0, 11.0));
            // 注意：不能用 cut_rect —— 它是实心填充，会把内部整块挖空。
            i.cut_line((4.9, 5.3), (11.1, 5.3), 1.3);
            i.cut_line((4.9, 9.3), (11.1, 9.3), 1.3);
            i.cut_line((4.9, 5.3), (4.9, 9.3), 1.3);
            i.cut_line((11.1, 5.3), (11.1, 9.3), 1.3);
            i.cut_line((8.0, 5.3), (8.0, 9.3), 1.3);
            i.cut_line((4.9, 7.3), (11.1, 7.3), 1.3);
        }
        ScreenshotTranslate => {
            // 真机：左气泡是**细描边**框（A 也是描边），右气泡是实心白 + 挖空星。
            // 先画右（实心），再画左（描边），左框压住右的左上角形成剪影分隔。
            i.rect_fill(7.0, 5.8, 14.3, 13.0, 2.0);
            i.tri((9.9, 13.0), (10.6, 14.6), (11.4, 13.0));
            four_point_star_cut(i, (10.6, 9.3), 2.05, 0.7);
            i.rect_w(1.4, 1.6, 9.4, 9.0, 2.1, 1.3);
            i.poly(&[(3.2, 9.0), (3.2, 11.0), (6.2, 9.0)], false);
            i.poly(&[(4.3, 7.6), (5.5, 3.7), (6.7, 7.6)], false);
            i.line_cap((4.8, 6.3), (6.2, 6.3), 1.0);
        }
        Undo => {
            // 真机是"↰"：弧从左上绕经上、右、下，收在底部中间；箭头 V 在左上端。
            arc_arrow(i, (8.6, 7.2), 5.0, 145.0, -122.0, false);
            i.poly(&[(3.6, 2.6), (1.0, 5.6), (3.8, 7.2)], false);
        }
        Redo => {
            arc_arrow(i, (7.4, 7.2), 5.0, 35.0, 302.0, false);
            i.poly(&[(12.4, 2.6), (15.0, 5.6), (12.2, 7.2)], false);
        }
        MoveSelection => {
            i.line_w((8.0, 3.6), (8.0, 12.4), 1.4);
            i.line_w((3.6, 8.0), (12.4, 8.0), 1.4);
            i.tri((8.0, 1.6), (6.1, 4.4), (9.9, 4.4));
            i.tri((8.0, 14.4), (6.1, 11.6), (9.9, 11.6));
            i.tri((1.6, 8.0), (4.4, 6.1), (4.4, 9.9));
            i.tri((14.4, 8.0), (11.6, 6.1), (11.6, 9.9));
        }
        ScrollCapture => {
            // 四角取景框 + 上下小箭头
            // 四角取景括号（短、圆角感）+ 中央向下箭头
            for (hx, hy, sx, sy) in [
                (2.6f32, 5.4f32, 1.0f32, -1.0f32),
                (13.4, 5.4, -1.0, -1.0),
                (2.6, 10.6, 1.0, 1.0),
                (13.4, 10.6, -1.0, 1.0),
            ] {
                i.line_w((hx, hy), (hx + sx * 3.0, hy), 1.5);
                i.line_w((hx, hy), (hx, hy + sy * 3.0), 1.5);
            }
            i.line_w((8.0, 5.2), (8.0, 9.4), 1.4);
            i.tri((8.0, 11.4), (6.7, 9.2), (9.3, 9.2));
        }
        Upload => {
            // 云 + 上升箭头
            // 实心云（三球 + 底块），中间挖空一支上升箭头
            // 真机：描边云轮廓 + 描边白箭头，箭头穿过云线处有底色缝
            i.poly(
                &[
                    (2.2, 12.0), (0.8, 10.0), (1.8, 7.4), (3.8, 6.4),
                    (4.5, 4.9), (5.8, 2.6), (7.9, 1.6), (10.0, 2.1),
                    (11.4, 3.6), (12.4, 5.3), (13.8, 6.1), (15.4, 7.1),
                    (16.1, 9.2), (15.4, 12.0),
                ],
                true,
            );
            // 先把箭头位置的云线挖掉（缝），再压白色箭头
            i.cut_line((8.0, 14.8), (8.0, 4.4), 3.8);
            i.cut_tri((8.0, 1.9), (5.2, 6.4), (10.8, 6.4));
            i.line_w((8.0, 14.6), (8.0, 4.8), 1.9);
            i.tri((8.0, 2.4), (5.8, 6.4), (10.2, 6.4));
        }
        Save => {
            // 托盘 + 向下箭头
            i.poly(&[(2.6, 9.4), (2.6, 13.4), (13.4, 13.4), (13.4, 9.4)], false);
            i.line_w((8.0, 2.6), (8.0, 9.8), 1.5);
            i.poly(&[(8.0, 11.6), (5.6, 8.6)], false);
            i.poly(&[(8.0, 11.6), (10.4, 8.6)], false);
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
                egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("icons")),
                Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0)),
            );
            // 画到画布外，避免任何形状被裁剪处理影响
            paint(
                &p,
                Rect::from_min_size(egui::Pos2::new(10.0, 10.0), egui::vec2(16.0, 16.0)),
                item,
                Color32::WHITE,
                Color32::BLACK,
            );
        }
    }
}

/// 实心四角星：四个三角形从中心拼出来（凹多边形不能直接用 convex_polygon）。
fn four_point_star(i: &Icon<'_>, c: (f32, f32), arm: f32, waist: f32) {
    let (cx, cy) = c;
    i.tri((cx, cy - arm), (cx + waist, cy), (cx - waist, cy));
    i.tri((cx, cy + arm), (cx - waist, cy), (cx + waist, cy));
    i.tri((cx - arm, cy), (cx, cy - waist), (cx, cy + waist));
    i.tri((cx + arm, cy), (cx, cy - waist), (cx, cy + waist));
}

/// 四角星（用底色挖空，用于实心气泡里的装饰）。
fn four_point_star_cut(i: &Icon<'_>, c: (f32, f32), arm: f32, waist: f32) {
    let (cx, cy) = c;
    // 描边星在 16px 下会糊成两条斜线，必须用四个实心三角拼
    i.cut_tri((cx, cy - arm), (cx + waist, cy), (cx - waist, cy));
    i.cut_tri((cx, cy + arm), (cx - waist, cy), (cx + waist, cy));
    i.cut_tri((cx - arm, cy), (cx, cy - waist), (cx, cy + waist));
    i.cut_tri((cx + arm, cy), (cx, cy - waist), (cx, cy + waist));
}

/// 圆弧箭头（撤销 / 重做）。`from`/`to` 是角度（度，屏幕坐标 y 向下），
/// 用折线近似圆弧；`mirror` 只影响视觉方向，弧本身按角度生成。
fn arc_arrow(i: &Icon<'_>, c: (f32, f32), r: f32, from: f32, to: f32, mirror: bool) {
    let steps = 22;
    let mut pts = Vec::with_capacity(steps + 1);
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let mut a = (from + (to - from) * t).to_radians();
        if mirror {
            a = std::f32::consts::PI - a;
        }
        // 屏幕坐标 y 向下：数学角度的"上"要取负
        pts.push((c.0 + a.cos() * r, c.1 - a.sin() * r));
    }
    i.poly(&pts, false);
}
