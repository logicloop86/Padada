//! 图标绘制上下文：设计网格 16×16 的坐标换算与基本图元。

use egui::{Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

pub(crate) struct Icon<'a> {
    pub(super) painter: &'a Painter,
    pub(super) rect: Rect,
    pub(super) color: Color32,
    /// 图标**身后**的实色。真机第 2、3 行有不少 SF Symbols 的 filled 变体
    /// （实心笑脸、实心图片框、实心气泡…），内部细节是"挖空"露底，
    /// 拿不到底色就只能当空心图，观感完全不同。
    pub(super) bg: Color32,
    /// 设计网格边长（描边宽度按它换算）
    pub(super) stroke_w: f32,
}

impl<'a> Icon<'a> {
    pub(super) fn p(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(
            self.rect.min.x + x / 16.0 * self.rect.width(),
            self.rect.min.y + y / 16.0 * self.rect.height(),
        )
    }

    pub(super) fn s(&self, v: f32) -> f32 {
        v / 16.0 * self.rect.width().min(self.rect.height())
    }

    pub(super) fn stroke(&self) -> Stroke {
        Stroke::new(self.s(self.stroke_w), self.color)
    }

    pub(super) fn line(&self, a: (f32, f32), b: (f32, f32)) {
        self.painter
            .line_segment([self.p(a.0, a.1), self.p(b.0, b.1)], self.stroke());
    }

    pub(super) fn poly(&self, pts: &[(f32, f32)], closed: bool) {
        let points: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        if closed {
            self.painter.add(Shape::closed_line(points, self.stroke()));
        } else {
            self.painter.add(Shape::line(points, self.stroke()));
        }
    }

    pub(super) fn circle(&self, c: (f32, f32), r: f32) {
        self.painter
            .circle_stroke(self.p(c.0, c.1), self.s(r), self.stroke());
    }

    pub(super) fn disc(&self, c: (f32, f32), r: f32) {
        self.painter
            .circle_filled(self.p(c.0, c.1), self.s(r), self.color);
    }

    pub(super) fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) {
        let r = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.painter.rect_stroke(
            r,
            egui::CornerRadius::same((self.s(radius).round() as u8).max(1)),
            self.stroke(),
            StrokeKind::Middle,
        );
    }

    pub(super) fn rect_fill(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) {
        let r = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.painter.rect_filled(
            r,
            egui::CornerRadius::same((self.s(radius).round() as u8).max(1)),
            self.color,
        );
    }

    /// 半透明填充的圆角矩形（真机里"高亮块""遮罩块"这类图标是淡填充 + 描边）。
    pub(super) fn rect_fill_soft(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, alpha: f32) {
        let r = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.painter.rect_filled(
            r,
            egui::CornerRadius::same((self.s(radius).round() as u8).max(1)),
            self.color.gamma_multiply(alpha),
        );
    }

    /// 指定粗细的线段（默认 `line` 用统一 W，个别图标需要更重的笔画）。
    pub(super) fn line_w(&self, a: (f32, f32), b: (f32, f32), w: f32) {
        self.painter.line_segment(
            [self.p(a.0, a.1), self.p(b.0, b.1)],
            Stroke::new(self.s(w), self.color),
        );
    }

    /// 圆头线段。真机 SF Symbols 的线端是圆的；egui 的线端是平头，
    /// 所以两端各补一个半径 `w/2` 的实心小圆把方角磨圆。
    pub(super) fn line_cap(&self, a: (f32, f32), b: (f32, f32), w: f32) {
        self.painter.line_segment(
            [self.p(a.0, a.1), self.p(b.0, b.1)],
            Stroke::new(self.s(w), self.color),
        );
        let r = self.s(w) * 0.5;
        self.painter.circle_filled(self.p(a.0, a.1), r, self.color);
        self.painter.circle_filled(self.p(b.0, b.1), r, self.color);
    }

    /// 用底色"挖空"一段线（实心图标里的内部细节）。
    pub(super) fn cut_line(&self, a: (f32, f32), b: (f32, f32), w: f32) {
        self.painter.line_segment(
            [self.p(a.0, a.1), self.p(b.0, b.1)],
            Stroke::new(self.s(w), self.bg),
        );
    }

    /// 用底色"挖空"一个实心圆。
    pub(super) fn cut_disc(&self, c: (f32, f32), r: f32) {
        self.painter.circle_filled(self.p(c.0, c.1), self.s(r), self.bg);
    }

    /// 用底色"挖空"一条折线/多边形。
    pub(super) fn cut_poly(&self, pts: &[(f32, f32)], closed: bool) {
        let points: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        if closed {
            self.painter.add(Shape::closed_line(points, Stroke::new(self.s(1.3), self.bg)));
        } else {
            self.painter.add(Shape::line(points, Stroke::new(self.s(1.3), self.bg)));
        }
    }

    /// 指定粗细的圆角矩形描边（个别图标边框比统一 W 更粗）。
    pub(super) fn rect_w(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, w: f32) {
        let r = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.painter.rect_stroke(
            r,
            egui::CornerRadius::same((self.s(radius).round() as u8).max(1)),
            Stroke::new(self.s(w), self.color),
            egui::StrokeKind::Inside,
        );
    }

    /// 用底色"挖空"一个实心三角（箭头头部常用）。
    pub(super) fn cut_tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32)) {
        self.painter.add(Shape::convex_polygon(
            vec![self.p(a.0, a.1), self.p(b.0, b.1), self.p(c.0, c.1)],
            self.bg,
            Stroke::NONE,
        ));
    }

    /// 三角形填充（箭头头部、图钉尖、光标）。
    pub(super) fn tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32)) {
        self.painter.add(Shape::convex_polygon(
            vec![self.p(a.0, a.1), self.p(b.0, b.1), self.p(c.0, c.1)],
            self.color,
            Stroke::NONE,
        ));
    }

    /// 圆角多边形的采样点：每个顶点用二次贝塞尔倒角。
    ///
    /// 真机 SF Symbols 里"橡皮、气泡、人物"这类图标全是**圆角多边形**，
    /// 圆角必须走这**一份**实现，禁止每个图标各写一套手算折线
    /// （手算折线已经连续两版把橡皮的四个角算成缺口）。
    pub(super) fn round_path(&self, pts: &[(f32, f32)], radius: f32, samples: usize) -> Vec<Pos2> {
        let n = pts.len();
        let mut out = Vec::with_capacity(n * (samples + 1));
        for k in 0..n {
            let prev = pts[(k + n - 1) % n];
            let cur = pts[k];
            let next = pts[(k + 1) % n];
            let d1 = (prev.0 - cur.0, prev.1 - cur.1);
            let d2 = (next.0 - cur.0, next.1 - cur.1);
            let l1 = (d1.0 * d1.0 + d1.1 * d1.1).sqrt().max(1e-6);
            let l2 = (d2.0 * d2.0 + d2.1 * d2.1).sqrt().max(1e-6);
            let r = radius.min(l1 * 0.45).min(l2 * 0.45);
            let a = (cur.0 + d1.0 / l1 * r, cur.1 + d1.1 / l1 * r);
            let b = (cur.0 + d2.0 / l2 * r, cur.1 + d2.1 / l2 * r);
            for smp in 0..=samples {
                let t = smp as f32 / samples as f32;
                let mt = 1.0 - t;
                out.push(self.p(
                    mt * mt * a.0 + 2.0 * mt * t * cur.0 + t * t * b.0,
                    mt * mt * a.1 + 2.0 * mt * t * cur.1 + t * t * b.1,
                ));
            }
        }
        out
    }

    /// 圆角闭合折线（配合 `round_path`）。
    pub(super) fn round_poly(&self, pts: &[(f32, f32)], radius: f32) {
        self.painter.add(Shape::closed_line(
            self.round_path(pts, radius, 4),
            self.stroke(),
        ));
    }

    /// 图标内的文字（序号、Aa）。字号按网格换算，居中于给定点。
    pub(super) fn text(&self, at: (f32, f32), size: f32, text: &str) {
        let center = self.p(at.0, at.1);
        crate::widgets::text_ink_centered(
            self.painter,
            Rect::from_center_size(
                center,
                egui::vec2(self.s(size) * 4.0, self.s(size) * 4.0),
            ),
            text,
            FontId::proportional(self.s(size)),
            self.color,
            f32::INFINITY,
        );
    }

}
