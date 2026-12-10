//! 标注绘制：工具名、单条标注光栅化、选中态高亮框。

use padada_core::i18n::tr;
use padada_core::{Annotation, AnnotationKind, Lang, Pt, Rect, Tool, SPOTLIGHT_DIM_ALPHA};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect as ERect, Shape, Stroke};

use crate::theme::{self, cr};
use crate::widgets;

pub fn tool_name(tool: Tool, lang: Lang) -> &'static str {
    match tool {
        Tool::Select => tr(lang, "选择", "Select"),
        Tool::Rect => tr(lang, "矩形", "Rectangle"),
        Tool::Ellipse => tr(lang, "椭圆", "Ellipse"),
        Tool::Line => tr(lang, "直线", "Line"),
        Tool::Arrow => tr(lang, "箭头", "Arrow"),
        Tool::Pen => tr(lang, "画笔", "Pen"),
        Tool::Highlighter => tr(lang, "高亮笔", "Highlighter"),
        Tool::Mosaic => tr(lang, "马赛克", "Mosaic"),
        Tool::Blur => tr(lang, "模糊", "Blur"),
        Tool::Spotlight => tr(lang, "聚光灯", "Spotlight"),
        Tool::Text => tr(lang, "文字", "Text"),
        Tool::Number => tr(lang, "序号", "Number"),
        Tool::Eraser => tr(lang, "橡皮擦", "Eraser"),
        Tool::Crop => tr(lang, "裁剪", "Crop"),
        Tool::Magnifier => tr(lang, "放大镜", "Magnifier"),
        Tool::Emoji => tr(lang, "表情", "Emoji"),
    }
}

/// 把一条标注画到屏幕上（草稿 / 选中态预览都用它）。
///
/// `image_rect` 是整张图在屏幕上的矩形：聚光灯需要把「亮区之外」的整张图压暗。
fn round_rect_outline(r: padada_core::Rect, radius: f32, seg: usize) -> Vec<Pt> {
    let rad = radius.min(r.w * 0.5).min(r.h * 0.5);
    if rad <= 0.5 {
        return vec![
            Pt::new(r.x, r.y),
            Pt::new(r.right(), r.y),
            Pt::new(r.right(), r.bottom()),
            Pt::new(r.x, r.bottom()),
        ];
    }
    let mut pts = Vec::with_capacity(seg * 4 + 4);
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    let (tl, tr, br, bl) = (
        Pt::new(x0 + rad, y0 + rad),
        Pt::new(x1 - rad, y0 + rad),
        Pt::new(x1 - rad, y1 - rad),
        Pt::new(x0 + rad, y1 - rad),
    );
    pts.push(Pt::new(x0 + rad, y0));
    pts.push(Pt::new(x1 - rad, y0));
    for i in 1..=seg {
        let a = -std::f32::consts::FRAC_PI_2
            + i as f32 * std::f32::consts::FRAC_PI_2 / seg as f32;
        pts.push(Pt::new(tr.x + rad * a.cos(), tr.y + rad * a.sin()));
    }
    pts.push(Pt::new(x1, y1 - rad));
    for i in 1..=seg {
        let a = i as f32 * std::f32::consts::FRAC_PI_2 / seg as f32;
        pts.push(Pt::new(br.x + rad * a.cos(), br.y + rad * a.sin()));
    }
    pts.push(Pt::new(x0 + rad, y1));
    for i in 1..=seg {
        let a = std::f32::consts::FRAC_PI_2
            + i as f32 * std::f32::consts::FRAC_PI_2 / seg as f32;
        pts.push(Pt::new(bl.x + rad * a.cos(), bl.y + rad * a.sin()));
    }
    pts.push(Pt::new(x0, y0 + rad));
    for i in 1..=seg {
        let a = std::f32::consts::PI + i as f32 * std::f32::consts::FRAC_PI_2 / seg as f32;
        pts.push(Pt::new(tl.x + rad * a.cos(), tl.y + rad * a.sin()));
    }
    pts
}


/// 用虚线笔画一条屏幕折线（dash 长度按屏幕像素给）。
fn paint_dashed(
    painter: &egui::Painter,
    pts: &[egui::Pos2],
    closed: bool,
    width: f32,
    color: Color32,
    dash_px: f32,
) {
    let core: Vec<Pt> = pts.iter().map(|p| Pt::new(p.x, p.y)).collect();
    for (a, b) in
        padada_core::annotation::dashed_segments(&core, closed, dash_px, dash_px * 0.66)
    {
        painter.line_segment(
            [egui::pos2(a.x, a.y), egui::pos2(b.x, b.y)],
            Stroke::new(width, color),
        );
    }
}

pub fn paint_annotation(
    painter: &egui::Painter,
    a: &Annotation,
    to_screen: &impl Fn(Pt) -> egui::Pos2,
    spx: f32,
    color_hint: Color32,
    image_rect: ERect,
) {
    let color = theme::to_color(a.color);
    let _ = color_hint;
    let width = (a.width * spx).max(1.0);
    let rp = |p: Pt| to_screen(a.rotate_point(p));

    match &a.kind {
        AnnotationKind::Rect => {
            if a.points.len() >= 2 {
                if a.rotation.abs() > 0.001 {
                    let ir = padada_core::Rect::from_points(a.points[0], a.points[1]);
                    let pts = round_rect_outline(ir, a.corner, 6)
                        .into_iter()
                        .map(|p| to_screen(a.rotate_point(p)))
                        .collect::<Vec<_>>();
                    if a.filled {
                        painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
                    } else if a.dash {
                        // 旋转与虚线互不排斥：导出侧早就是"先转点再切段"
                        // （core::export::shapes 的 Rect 分支），预览过去只画实线，
                        // 结果旋转一下虚线就消失了，和导出对不上。
                        paint_dashed(painter, &pts, true, width, color, (width * 3.0).max(3.0));
                    } else {
                        // 闭合轮廓用尖角连接（与导出侧矩形的 LineJoin::Miter 一致）；
                        // 圆角矩形的圆角由轮廓上的密集采样点表达，不靠 join 风格。
                        widgets::paint_outline(painter, &pts, width, color);
                    }
                } else {
                    let r = ERect::from_two_pos(to_screen(a.points[0]), to_screen(a.points[1]));
                    let radius = cr((a.corner * spx).clamp(0.0, 32.0) as u8);
                    if a.filled {
                        painter.rect_filled(r, radius, color);
                    } else if a.dash {
                        let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
                        paint_dashed(painter, &pts, true, width, color, (width * 3.0).max(3.0));
                    } else {
                        painter.rect_stroke(r, radius, Stroke::new(width, color), egui::StrokeKind::Middle);
                    }
                }
            }
        }
        AnnotationKind::Ellipse => {
            if a.points.len() >= 2 {
                let r = ERect::from_two_pos(to_screen(a.points[0]), to_screen(a.points[1]));
                if a.rotation.abs() > 0.001 {
                    let ir = padada_core::Rect::from_points(a.points[0], a.points[1]);
                    let c = ir.center();
                    let radii = Pt::new(ir.w / 2.0, ir.h / 2.0);
                    // 虚线要按段切，采样密度与不旋转时的虚线分支保持一致（64）。
                    let n = if a.dash && !a.filled { 64 } else { 48 };
                    let pts = (0..n)
                        .map(|i| {
                            let t = i as f32 / n as f32 * std::f32::consts::TAU;
                            let p = Pt::new(c.x + radii.x * t.cos(), c.y + radii.y * t.sin());
                            to_screen(a.rotate_point(p))
                        })
                        .collect::<Vec<_>>();
                    if a.filled {
                        painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
                    } else if a.dash {
                        // 同上：旋转分支也必须走虚线，否则与导出（core::export::shapes
                        // 的 Ellipse 分支）不一致。
                        paint_dashed(painter, &pts, true, width, color, (width * 3.0).max(3.0));
                    } else {
                        painter.add(egui::Shape::closed_line(pts, Stroke::new(width, color)));
                    }
                } else if a.dash {
                    let c = r.center();
                    let radii = r.size() / 2.0;
                    let pts: Vec<egui::Pos2> = (0..64)
                        .map(|i| {
                            let t = i as f32 / 64.0 * std::f32::consts::TAU;
                            egui::pos2(c.x + radii.x * t.cos(), c.y + radii.y * t.sin())
                        })
                        .collect();
                    paint_dashed(painter, &pts, true, width, color, (width * 3.0).max(3.0));
                } else if a.filled {
                    painter.add(egui::Shape::ellipse_filled(r.center(), r.size() / 2.0, color));
                } else {
                    // egui 的 ellipse_stroke 描边在外侧，导出是居中；直接画
                    // 居中描边的多边形，语义和导出完全一致，也不依赖 egui 内部实现。
                    let c = r.center();
                    let rad = r.size() / 2.0;
                    // 段数按半径加密：大圆也保持亚像素级圆滑，和导出的贝塞尔几乎无差。
                    let n = (((rad.x.max(rad.y) / 1.5) as usize).clamp(64, 256)).max(64);
                    let pts = (0..n)
                        .map(|i| {
                            let t = i as f32 / n as f32 * std::f32::consts::TAU;
                            pos2(c.x + rad.x * t.cos(), c.y + rad.y * t.sin())
                        })
                        .collect::<Vec<_>>();
                    painter.add(egui::Shape::closed_line(pts, Stroke::new(width, color)));
                }
            }
        }
        AnnotationKind::Line => {
            if a.points.len() >= 2 {
                if a.bend.abs() > 0.5 {
                    let pts: Vec<egui::Pos2> = (0..=24)
                        .filter_map(|i| a.curve_point(i as f32 / 24.0))
                        .map(|p| rp(p))
                        .collect();
                    widgets::paint_polyline(painter, &pts, false, width, color);
                } else if a.dash {
                    paint_dashed(
                        painter,
                        &[rp(a.points[0]), rp(a.points[1])],
                        false,
                        width,
                        color,
                        (width * 3.0).max(3.0),
                    );
                } else {
                    // 直线也走描边带：导出侧是 LineCap::Round，平头会让两端各短半个线宽。
                    widgets::paint_polyline(
                        painter,
                        &[rp(a.points[0]), rp(a.points[1])],
                        false,
                        width,
                        color,
                    );
                }
            }
        }
        AnnotationKind::Arrow => {
            if a.points.len() >= 2 {
                let from = rp(a.points[0]);
                let to = rp(a.points[1]);
                let curve = a.bend.abs() > 0.5;
                let tangent = if curve {
                    let c = a.curve_control().unwrap_or(a.points[1]);
                    to - rp(c)
                } else {
                    to - from
                };
                let len = tangent.length().max(0.001);
                let unit = tangent / len;
                let head_len = (a.width * 3.6 * spx).max(9.0).min(len * 0.6);
                let base = to - unit * head_len;
                if curve {
                    let pts: Vec<egui::Pos2> = (0..=24)
                        .filter_map(|i| a.curve_point(i as f32 / 24.0))
                        .map(|p| rp(p))
                        .collect();
                    widgets::paint_polyline(painter, &pts, false, width, color);
                } else if a.dash {
                    paint_dashed(
                        painter,
                        &[from, base],
                        false,
                        width,
                        color,
                        (width * 3.0).max(3.0),
                    );
                } else {
                    // 杆与折线同一套描边（圆头）：导出侧也是 LineCap::Round。
                    widgets::paint_polyline(painter, &[from, base], false, width, color);
                }
                let normal = vec2(-unit.y, unit.x) * (head_len * 0.38);
                painter.add(egui::Shape::convex_polygon(
                    vec![to, base + normal, base - normal],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        AnnotationKind::Pen | AnnotationKind::Highlighter => {
            if a.points.len() >= 2 {
                let src = if a.sketch && matches!(a.kind, AnnotationKind::Pen) {
                    a.sketch_points(0.0)
                } else {
                    a.points.clone()
                };
                let pts: Vec<egui::Pos2> = src.iter().map(|p| rp(*p)).collect();
                let w = if matches!(a.kind, AnnotationKind::Highlighter) {
                    width * 4.0
                } else {
                    width
                };
                let c = if matches!(a.kind, AnnotationKind::Highlighter) {
                    color.gamma_multiply(0.42)
                } else {
                    color
                };
                widgets::paint_polyline(painter, &pts, false, w, c);
            }
        }
        AnnotationKind::Mosaic | AnnotationKind::Blur => {
            if a.points.len() >= 2 {
                if a.rotation.abs() > 0.001 {
                    let ir = padada_core::Rect::from_points(a.points[0], a.points[1]);
                    let pts = vec![
                        a.rotate_point(Pt::new(ir.x, ir.y)),
                        a.rotate_point(Pt::new(ir.right(), ir.y)),
                        a.rotate_point(Pt::new(ir.right(), ir.bottom())),
                        a.rotate_point(Pt::new(ir.x, ir.bottom())),
                    ]
                    .into_iter()
                    .map(|p| to_screen(p))
                    .collect::<Vec<_>>();
                    let fill = if matches!(a.kind, AnnotationKind::Mosaic) {
                        Color32::from_black_alpha(40)
                    } else {
                        Color32::from_white_alpha(20)
                    };
                    painter.add(egui::Shape::convex_polygon(
                        pts.clone(),
                        fill,
                        Stroke::new(1.0, color.gamma_multiply(0.8)),
                    ));
                    return;
                }
                let r = ERect::from_two_pos(to_screen(a.points[0]), to_screen(a.points[1]));
                if matches!(a.kind, AnnotationKind::Mosaic) {
                    painter.rect_filled(r, cr(0), Color32::from_black_alpha(40));
                    let cell = (a.block * spx).max(3.0);
                    let mut y = r.min.y;
                    while y < r.max.y {
                        let mut x = r.min.x;
                        while x < r.max.x {
                            painter.rect_filled(
                                ERect::from_min_size(pos2(x, y), vec2(cell - 1.0, cell - 1.0)),
                                cr(0),
                                Color32::from_white_alpha(16),
                            );
                            x += cell;
                        }
                        y += cell;
                    }
                    painter.rect_stroke(r, cr(0), Stroke::new(1.0, color.gamma_multiply(0.8)), egui::StrokeKind::Inside);
                } else {
                    painter.rect_filled(r, cr(0), Color32::from_white_alpha(20));
                    painter.rect_stroke(r, cr(0), Stroke::new(1.0, color.gamma_multiply(0.8)), egui::StrokeKind::Inside);
                }
            }
        }
        AnnotationKind::Magnifier => {
            if a.points.len() >= 2 {
                let r = ERect::from_two_pos(to_screen(a.points[0]), to_screen(a.points[1]));
                let radius = r.width().min(r.height()) / 2.0;
                painter.circle_filled(
                    r.center(),
                    radius,
                    Color32::from_white_alpha(12),
                );
                painter.circle_stroke(r.center(), radius, Stroke::new(width, color));
                // 倍率角标：不标出来，用户不知道当前多少倍（+/- 可调）。
                painter.text(
                    r.center_top() + egui::vec2(0.0, -6.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("{:.1}×", a.zoom),
                    egui::FontId::proportional(11.0),
                    color,
                );
            }
        }
        AnnotationKind::Image => {
            if let (Some(img), Some(last)) = (a.image.as_ref(), a.points.last()) {
                let rect = ERect::from_two_pos(to_screen(a.points[0]), to_screen(*last));
                let ctx = painter.ctx();
                let id = egui::Id::unique(("annotation-image", a.id));
                let tex = ctx
                    .data(|d| d.get_temp::<egui::TextureHandle>(id))
                    .or_else(|| {
                        let handle = crate::tex::upload(ctx, format!("ann-image-{}", a.id), img);
                        ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
                        Some(handle)
                    });
                if let Some(tex) = tex {
                    if a.rotation.abs() > 0.001 {
                        let ir = padada_core::Rect::from_points(a.points[0], *last);
                        let corners = [
                            a.rotate_point(Pt::new(ir.x, ir.y)),
                            a.rotate_point(Pt::new(ir.right(), ir.y)),
                            a.rotate_point(Pt::new(ir.right(), ir.bottom())),
                            a.rotate_point(Pt::new(ir.x, ir.bottom())),
                        ];
                        let uvs = [
                            pos2(0.0, 0.0),
                            pos2(1.0, 0.0),
                            pos2(1.0, 1.0),
                            pos2(0.0, 1.0),
                        ];
                        let mut mesh = egui::Mesh::with_texture(tex.id());
                        for (p, uv) in corners.into_iter().zip(uvs) {
                            mesh.vertices.push(egui::epaint::Vertex {
                                pos: to_screen(p),
                                uv,
                                color: Color32::WHITE,
                            });
                        }
                        mesh.add_triangle(0, 1, 2);
                        mesh.add_triangle(0, 2, 3);
                        painter.add(egui::Shape::mesh(mesh));
                    } else {
                        painter.image(
                            tex.id(),
                            rect,
                            ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                }
            }
        }
        AnnotationKind::Spotlight => {
            if a.points.len() >= 2 {
                let hole = ERect::from_two_pos(to_screen(a.points[0]), to_screen(a.points[1]));
                // 圆角半径与导出同一算式（图片像素 → 屏幕点）。
                let radius = a
                    .bounds_rect()
                    .map(|r| padada_core::annotation::spotlight_radius(r) * spx)
                    .unwrap_or(0.0);
                paint_spotlight_preview(painter, image_rect, hole, radius);
            }
        }
        AnnotationKind::Text(t) => {
            if let Some(anchor) = a.points.first() {
                let pos = to_screen(*anchor);
                let fs = (a.font_size * spx).max(6.0);
                let display = if t.is_empty() { "输入文字…" } else { t.as_str() };
                let c = if t.is_empty() { color.gamma_multiply(0.6) } else { color };
                let font = if a.bold {
                    theme::title_font(fs)
                } else {
                    FontId::proportional(fs)
                };
                let pivot = to_screen(a.rotation_center());
                let text_shape = |offset: egui::Vec2, color: Color32| {
                    let galley = painter.layout_no_wrap(display.to_owned(), font.clone(), color);
                    let p = if a.rotation.abs() > 0.001 {
                        pivot + offset - galley.size() / 2.0
                    } else {
                        pos + offset
                    };
                    egui::epaint::TextShape::new(p, galley, color)
                        .with_angle_and_anchor(a.rotation, Align2::CENTER_CENTER)
                };
                if a.outline {
                    let edge = (fs * 0.06).clamp(1.0, 2.5);
                    for (dx, dy) in [(-edge, 0.0), (edge, 0.0), (0.0, -edge), (0.0, edge)] {
                        painter.add(text_shape(
                            egui::vec2(dx, dy),
                            Color32::from_black_alpha(210),
                        ));
                    }
                }
                painter.add(text_shape(egui::Vec2::ZERO, c));
            }
        }
        AnnotationKind::Number(n) => {
            if let Some(anchor) = a.points.first() {
                let c = to_screen(*anchor);
                let r = (a.badge_radius() * spx).max(8.0);
                painter.circle_filled(c, r, color);
                painter.text(
                    c,
                    Align2::CENTER_CENTER,
                    n.to_string(),
                    FontId::proportional((r * 1.15).max(8.0)),
                    Color32::WHITE,
                );
            }
        }
    }

    // 选中态：虚线包围盒 + 四角手柄
    let b = a.bounds();
    let br = ERect::from_min_max(to_screen(Pt::new(b.x, b.y)), to_screen(Pt::new(b.right(), b.bottom())));
    let _ = br;
}

/// 选中框四角手柄的中心（屏幕坐标）。
///
/// 绘制与命中必须共用这一份几何：早先画框和试命中各算一遍，
/// 拖手柄时会出现"画在这里、点在别处"的偏移。
pub fn selection_handles(
    bounds: Rect,
    to_screen: &impl Fn(Pt) -> egui::Pos2,
) -> [egui::Pos2; 4] {
    let r = ERect::from_min_max(
        to_screen(Pt::new(bounds.x, bounds.y)),
        to_screen(Pt::new(bounds.right(), bounds.bottom())),
    )
    .expand(3.0);
    [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
}

/// 聚光灯预览：整图压暗，亮区按圆角矩形挖空。
///
/// egui 没有「带洞的矩形」，用四条外环色带 + 亮区四角的圆角补丁拼出来；
/// 半径与导出同一算式（`padada_core::annotation::spotlight_radius`，按图片像素算再乘 spx 上屏）。
fn paint_spotlight_preview(painter: &egui::Painter, image: ERect, hole: ERect, radius: f32) {
    let dim = Color32::from_black_alpha(SPOTLIGHT_DIM_ALPHA);
    let h = hole.intersect(image);
    if h.width() <= 0.0 || h.height() <= 0.0 {
        painter.rect_filled(image, cr(0), dim);
        return;
    }

    // 亮区之外的四条色带（上 / 下 / 左 / 右）。
    painter.rect_filled(
        ERect::from_min_max(image.min, pos2(image.max.x, h.min.y)),
        cr(0),
        dim,
    );
    painter.rect_filled(
        ERect::from_min_max(pos2(image.min.x, h.max.y), image.max),
        cr(0),
        dim,
    );
    painter.rect_filled(
        ERect::from_min_max(pos2(image.min.x, h.min.y), pos2(h.min.x, h.max.y)),
        cr(0),
        dim,
    );
    painter.rect_filled(
        ERect::from_min_max(pos2(h.max.x, h.min.y), pos2(image.max.x, h.max.y)),
        cr(0),
        dim,
    );

    // 亮区四个圆角外部补暗（半径由调用方按导出同一算式给出）。
    let radius = radius.min(h.width() * 0.5).min(h.height() * 0.5);
    if radius <= 0.5 {
        return;
    }
    let half_pi = std::f32::consts::FRAC_PI_2;
    // (圆心, 起始角, 结束角)；角度按屏幕坐标（y 向下）。
    let corners = [
        (pos2(h.min.x + radius, h.min.y + radius), 3.0 * half_pi, 2.0 * half_pi),
        (pos2(h.max.x - radius, h.min.y + radius), 3.0 * half_pi, 4.0 * half_pi),
        (pos2(h.max.x - radius, h.max.y - radius), 0.0, half_pi),
        (pos2(h.min.x + radius, h.max.y - radius), half_pi, 2.0 * half_pi),
    ];
    let corner_of = [h.left_top(), h.right_top(), h.right_bottom(), h.left_bottom()];
    for (i, (o, a0, a1)) in corners.iter().enumerate() {
        const STEPS: usize = 8;
        let mut pts = Vec::with_capacity(STEPS + 2);
        pts.push(corner_of[i]);
        for k in 0..=STEPS {
            let t = k as f32 / STEPS as f32;
            let ang = a0 + (a1 - a0) * t;
            pts.push(pos2(o.x + radius * ang.cos(), o.y + radius * ang.sin()));
        }
        painter.add(Shape::convex_polygon(pts, dim, Stroke::NONE));
    }
}

/// 选中标注的高亮框（单独暴露，避免影响普通绘制路径）。
pub fn rotation_handle_geometry(
    a: &Annotation,
    to_screen: &impl Fn(Pt) -> egui::Pos2,
    spx: f32,
) -> Option<(egui::Pos2, egui::Pos2)> {
    let b = a.base_bounds();
    let top = a.rotate_point(Pt::new(b.center().x, b.y - 28.0 / spx.max(0.001)));
    let handle = a.rotation_handle(28.0 / spx.max(0.001))?;
    Some((to_screen(top), to_screen(handle)))
}

pub fn paint_hover_frame(
    painter: &egui::Painter,
    bounds: Rect,
    to_screen: &impl Fn(Pt) -> egui::Pos2,
) {
    let r = ERect::from_min_max(
        to_screen(Pt::new(bounds.x, bounds.y)),
        to_screen(Pt::new(bounds.right(), bounds.bottom())),
    )
    .expand(2.0);
    painter.rect_stroke(
        r,
        cr(2),
        Stroke::new(1.0, Color32::from_white_alpha(90)),
        egui::StrokeKind::Outside,
    );
}

pub fn paint_selection_frame(
    painter: &egui::Painter,
    bounds: Rect,
    to_screen: &impl Fn(Pt) -> egui::Pos2,
) {
    let r = ERect::from_min_max(
        to_screen(Pt::new(bounds.x, bounds.y)),
        to_screen(Pt::new(bounds.right(), bounds.bottom())),
    )
    .expand(3.0);
    painter.rect_stroke(
        r,
        cr(2),
        Stroke::new(1.0, theme::accent().gamma_multiply(0.9)),
        egui::StrokeKind::Outside,
    );
}

pub fn paint_selection_box(
    painter: &egui::Painter,
    bounds: Rect,
    to_screen: &impl Fn(Pt) -> egui::Pos2,
) {
    paint_selection_frame(painter, bounds, to_screen);
    for p in selection_handles(bounds, to_screen) {
        painter.rect_filled(ERect::from_center_size(p, vec2(5.0, 5.0)), cr(0), theme::accent());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use padada_core::{Annotation, AnnotationKind};

    /// 构造一条 100×100、绕中心转 0.3 弧度的标注。
    fn rotated(kind: AnnotationKind, dash: bool) -> Annotation {
        let mut a = Annotation::new(1, kind, vec![Pt::new(10.0, 10.0), Pt::new(110.0, 110.0)]);
        a.rotation = 0.3;
        a.dash = dash;
        a.width = 1.0;
        a
    }

    /// 画一遍，把这一帧产生的形状取回来。
    ///
    /// 实线是**一个**闭合路径；虚线按段切开，每段一个 `Shape::LineSegment`。
    /// 所以"段数 + 段的位置"就是判定虚线分支与旋转是否都对的证据，不靠肉眼看图。
    fn painted_shapes(a: &Annotation) -> Vec<egui::Shape> {
        let ctx = egui::Context::default();
        let screen = ERect::from_min_size(egui::Pos2::ZERO, vec2(200.0, 200.0));
        let mut out = ctx.run_pass(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                let p = egui::Painter::new(
                    ctx.clone(),
                    egui::LayerId::new(egui::Order::Middle, egui::Id::unique("annotation")),
                    screen,
                );
                paint_annotation(
                    &p,
                    a,
                    &|pt: Pt| egui::pos2(pt.x, pt.y),
                    1.0,
                    Color32::WHITE,
                    screen,
                );
            },
        );
        // egui 要求纹理增量必须被"消费"掉，否则 Drop 时 debug_assert 会炸。
        // 这里只关心形状，纹理直接丢弃。
        out.textures_delta.clear();
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    /// 点到线段的距离（用来判断虚线端点是否落在旋转后的边上）。
    fn dist_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
        let ab = b - a;
        let len2 = ab.length_sq();
        if len2 < 1e-6 {
            return (p - a).length();
        }
        let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
        (p - (a + ab * t)).length()
    }

    /// 旋转后的矩形：勾了虚线就必须是分段画，而且是沿**旋转后**的四条边分段。
    ///
    /// 这条测试对应 2026-12-10 的差异：导出侧（core::export::shapes）早就是
    /// "先按旋转后的点切段"，预览侧却只在**未旋转**时走虚线，
    /// 于是旋转一下虚线就变回实线，预览与成品不一致。
    #[test]
    fn rotated_rect_keeps_dashes() {
        let solid = painted_shapes(&rotated(AnnotationKind::Rect, false));
        assert_eq!(solid.len(), 1, "实线矩形应当是一个闭合路径，实际 {}", solid.len());

        let a = rotated(AnnotationKind::Rect, true);
        let dashed = painted_shapes(&a);
        assert!(dashed.len() > 30, "虚线矩形应当切成很多段，实际 {}", dashed.len());

        // 旋转 0.3 弧度后，四角离轴对齐包围盒约 15px；如果画的是没旋转的框，
        // 端点会明显跑出下面这四条边——差异足够被 1.5px 的容差抓到。
        let ir = padada_core::Rect::from_points(a.points[0], a.points[1]);
        let corners: Vec<egui::Pos2> = [
            Pt::new(ir.x, ir.y),
            Pt::new(ir.right(), ir.y),
            Pt::new(ir.right(), ir.bottom()),
            Pt::new(ir.x, ir.bottom()),
        ]
        .iter()
        .map(|p| {
            let r = a.rotate_point(*p);
            egui::pos2(r.x, r.y)
        })
        .collect();
        let mut segments = 0;
        for shape in &dashed {
            if let egui::Shape::LineSegment { points, .. } = shape {
                segments += 1;
                for p in points {
                    let d = (0..4)
                        .map(|i| dist_to_segment(*p, corners[i], corners[(i + 1) % 4]))
                        .fold(f32::MAX, f32::min);
                    assert!(
                        d < 1.5,
                        "虚线端点 {p:?} 不在旋转后的矩形边上（距边 {d:.2}px）"
                    );
                }
            }
        }
        assert_eq!(segments, dashed.len(), "虚线应当全部由线段组成");
    }

    /// 旋转后的椭圆同理：勾了虚线必须是分段画。
    #[test]
    fn rotated_ellipse_keeps_dashes() {
        let solid = painted_shapes(&rotated(AnnotationKind::Ellipse, false));
        assert_eq!(solid.len(), 1, "实线椭圆应当是一个闭合路径，实际 {}", solid.len());
        let dashed = painted_shapes(&rotated(AnnotationKind::Ellipse, true));
        assert!(dashed.len() > 30, "虚线椭圆应当切成很多段，实际 {}", dashed.len());
    }
}
#[cfg(test)]
mod miter_tests {
    use super::*;
    use egui::{Color32, Pos2};
    use egui::pos2;

    /// 90° 折角、线宽 20：epaint 原生 miter 的尖端在半宽 10 的 2 倍处（=20），
    /// 正确 miter 是 14.1。miter limit 之后必须明显小于 20。
    fn max_reach_from_corner(a: &Annotation, corner: Pos2) -> f32 {
        let ctx = egui::Context::default();
        let screen = ERect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 400.0));
        let mut out = ctx.run_pass(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                let p = egui::Painter::new(
                    ctx.clone(),
                    egui::LayerId::new(egui::Order::Middle, egui::Id::unique("miter")),
                    screen,
                );
                paint_annotation(
                    &p,
                    a,
                    &|pt: Pt| egui::pos2(pt.x, pt.y),
                    1.0,
                    Color32::WHITE,
                    screen,
                );
            },
        );
        out.textures_delta.clear();
        let prims = ctx.tessellate(out.shapes, 1.0);
        let mut max: f32 = 0.0;
        for prim in &prims {
            if let egui::epaint::Primitive::Mesh(mesh) = &prim.primitive {
                for v in &mesh.vertices {
                    let d = v.pos.distance(corner);
                    // 只看拐角附近的顶点：远端线段端点离得远，会把"最大距离"带偏。
                    if d < 40.0 {
                        max = max.max(d);
                    }
                }
            }
        }
        max
    }

    fn bent_line(kind: AnnotationKind) -> Annotation {
        let mut a = Annotation::new(
            1,
            kind,
            vec![Pt::new(100.0, 200.0), Pt::new(200.0, 100.0), Pt::new(300.0, 200.0)],
        );
        a.width = 20.0;
        a
    }

    /// 画笔折线的尖角不能被 epaint 的 miter 放大到 2× 半宽。
    #[test]
    fn pen_corner_is_limited() {
        let reach = max_reach_from_corner(&bent_line(AnnotationKind::Pen), pos2(200.0, 100.0));
        assert!(reach < 16.0, "拐角外扩 {reach:.1}px（半宽 10）");
        assert!(reach >= 9.0, "削过头了，只有 {reach:.1}px");
    }

    /// 旋转矩形的四个直角同理（闭合路径 epaint 不削角，直接 miter）。
    #[test]
    fn rotated_rect_corner_is_limited() {
        let mut a = Annotation::new(1, AnnotationKind::Rect, vec![Pt::new(100.0, 100.0), Pt::new(300.0, 250.0)]);
        a.width = 20.0;
        a.rotation = 0.3;
        // 角点本身也要跟着旋转，否则量的是别的点。
        let c = a.rotate_point(Pt::new(100.0, 100.0));
        let reach = max_reach_from_corner(&a, pos2(c.x, c.y));
        assert!(reach < 16.0, "矩形角外扩 {reach:.1}px");
    }
}
