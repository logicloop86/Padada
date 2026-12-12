//! 框选遮罩视图。
//!
//! 采用「冻结帧」方案：进入遮罩时把整个虚拟桌面截成一张图当背景，
//! 之后所有绘制都是在这张图上做，不再实时合成桌面——
//! 这样 4K 多屏也能稳定 60fps，且框选过程中画面不会因为桌面变化而「跳」。

use padada_core::i18n::tr;
use padada_core::{Lang, Pt, Rect};
use egui::{pos2, vec2, Color32, FontId, Response, Sense, Stroke, Ui};

use crate::theme::{self, cr};
use crate::widgets;

pub struct OverlayView<'a> {
    pub texture: &'a egui::TextureHandle,
    pub image_size: (u32, u32),
    /// 窗口逻辑点 / 图像物理像素（由窗口实际尺寸推导，不依赖 DPI 假设）
    pub scale: f32,
    /// 物理像素选区（相对于冻结帧左上角）
    pub selection: Option<Rect>,
    /// 悬停窗口：矩形 + 标题
    pub hover: Option<(Rect, String)>,
    pub cursor: Option<Pt>,
    pub magnifier: bool,
    pub zoom: f32,
    /// 光标处的像素颜色
    pub pixel: Option<Color32>,
    /// 冻结帧原图（放大镜按源像素逐格绘制，NEAREST 且不拉伸边缘）。
    pub image: &'a image::RgbaImage,
    /// 当前是否按住 Shift（临时 1:1 比例锁）。
    pub shift: bool,
    pub show_size_label: bool,
    /// 选区宽高比锁定（None = 自由）
    pub aspect: Option<f32>,
    pub lang: Lang,
    /// 是否已经完成框选（进入编辑态）
    pub confirmed: bool,
}

impl<'a> OverlayView<'a> {
    fn to_screen(&self, base: egui::Pos2, p: Pt) -> egui::Pos2 {
        pos2(base.x + p.x * self.scale, base.y + p.y * self.scale)
    }

    fn rect_to_screen(&self, base: egui::Pos2, r: Rect) -> egui::Rect {
        egui::Rect::from_min_max(
            self.to_screen(base, Pt::new(r.x, r.y)),
            self.to_screen(base, Pt::new(r.right(), r.bottom())),
        )
    }
}

/// 绘制整个遮罩。返回覆盖全屏的交互响应（供上层做鼠标判定）。
pub fn draw(ui: &mut Ui, view: &OverlayView) -> Response {
    let full = ui.max_rect();
    let base = full.min;
    let painter = ui.painter_at(full);
    let response = ui.interact(full, ui.scope_id().with("overlay_surface"), Sense::click_and_drag());

    // 1. 冻结帧
    let img_rect = egui::Rect::from_min_size(
        base,
        vec2(
            view.image_size.0 as f32 * view.scale,
            view.image_size.1 as f32 * view.scale,
        ),
    );
    painter.image(
        view.texture.id(),
        img_rect,
        egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );

    let dim = Color32::from_black_alpha(140);

    // 2. 暗化
    if let Some(sel) = view.selection {
        let r = view.rect_to_screen(base, sel).intersect(full);
        // 全屏压暗一块（静态），再把选区那块原图提亮。
        // 以前用「上下左右四条矩形」挖洞：选区一变，四条大矩形的包围盒就是整屏，
        // 脏矩形拿不到任何收益；改成「整屏暗 + 选区提亮」后，变化只在选区附近。
        painter.rect_filled(full, 0, dim);
        let iw = view.image_size.0.max(1) as f32;
        let ih = view.image_size.1.max(1) as f32;
        let uv = egui::Rect::from_min_max(
            pos2(sel.x / iw, sel.y / ih),
            pos2(sel.right() / iw, sel.bottom() / ih),
        );
        painter.image(view.texture.id(), r, uv, Color32::WHITE);
        // 选区边框（padada：绿色虚线 + 绿色圆手柄）
        // 贴满整屏时内缩 1.5px：线正好压在屏幕边界会被裁掉，用户看不到已吸附全屏。
        let border = if r.min.x <= full.min.x + 1.0
            && r.min.y <= full.min.y + 1.0
            && r.max.x >= full.max.x - 1.0
            && r.max.y >= full.max.y - 1.0
        {
            r.shrink(1.5)
        } else {
            r
        };
        widgets::paint_selection_border(&painter, border);

        if !view.confirmed {
            // 全屏选区时手柄内缩 4pt，避免被屏幕边缘裁掉一半。
            let handle_rect = if border != r { r.shrink(4.0) } else { r };
            widgets::paint_selection_handles(&painter, handle_rect);
        }
    } else {
        painter.rect_filled(full, 0, dim);
    }

    // 3. 悬停窗口高亮
    if view.selection.is_none() {
        if let Some((rect, title)) = &view.hover {
            let r = view.rect_to_screen(base, *rect);
            painter.rect_filled(r, cr(2), theme::sel_hint());
            // 整屏高亮时描边必须画在里侧，否则 1.5px 全被屏幕边缘裁掉，
            // 用户看不到“已吸附全屏”的绿线。
            let full_bleed = r.min.x <= full.min.x + 1.0
                && r.min.y <= full.min.y + 1.0
                && r.max.x >= full.max.x - 1.0
                && r.max.y >= full.max.y - 1.0;
            let kind = if full_bleed {
                egui::StrokeKind::Inside
            } else {
                egui::StrokeKind::Outside
            };
            painter.rect_stroke(r, cr(2), Stroke::new(2.0, theme::capture_accent()), kind);

            let fallback = tr(view.lang, "窗口", "Window");
            let label = if title.is_empty() { fallback } else { title.as_str() };
            let short: String = label.chars().take(28).collect();
            let text = format!("{} · {} × {}", short, rect.w.round() as i32, rect.h.round() as i32);
            let galley = painter.layout_no_wrap(text, FontId::proportional(11.5), theme::text_primary());
            let w = (galley.size().x + 14.0).min(full.width() - 4.0);
            let x = r.min.x.min(full.max.x - w - 2.0).max(full.min.x + 2.0);
            let chip = egui::Rect::from_min_size(
                pos2(x, (r.min.y - 22.0).max(base.y + 2.0)),
                vec2(w, galley.size().y + 8.0),
            );
            painter.rect_filled(chip, cr(4), theme::toolbar_bg());
            painter.galley(chip.min + vec2(7.0, 4.0), galley, theme::text());
        }
    }

    // 4. 十字准星
    if let (Some(c), None) = (view.cursor, view.selection) {
        let p = view.to_screen(base, c);
        // 双对比度：1px 黑描边 + 1px 白内芯，白底/深底壁纸都看得见。
        let black = Stroke::new(1.0, Color32::from_black_alpha(150));
        let white = Stroke::new(1.0, Color32::from_white_alpha(220));
        for dy in [-1.0_f32, 1.0] {
            painter.line_segment([pos2(full.min.x, p.y + dy), pos2(full.max.x, p.y + dy)], black);
            painter.line_segment([pos2(p.x + dy, full.min.y), pos2(p.x + dy, full.max.y)], black);
        }
        painter.line_segment([pos2(full.min.x, p.y), pos2(full.max.x, p.y)], white);
        painter.line_segment([pos2(p.x, full.min.y), pos2(p.x, full.max.y)], white);
    }

    // 5. 尺寸标签
    if view.show_size_label {
        if let Some(sel) = view.selection {
            let r = view.rect_to_screen(base, sel);
            let ratio = if view.shift {
                Some(1.0)
            } else {
                view.aspect
            };
            let text = match ratio {
                Some(r) => format!(
                    "{} × {}  [{}]",
                    sel.w.round() as i32,
                    sel.h.round() as i32,
                    padada_core::aspect::label(r)
                ),
                None => format!("{} × {}", sel.w.round() as i32, sel.h.round() as i32),
            };
            widgets::paint_size_chip(
                &painter,
                pos2(r.min.x, (r.min.y - 24.0).max(base.y + 2.0)),
                &text,
            );
        }
    }

    // 6. 底部提示条（首次框选时给操作指引，与 padada 的 toast 一致）
    if !view.confirmed {
        let hint = match view.selection {
            None => tr(view.lang, "拖拽选择区域 · 单击选中窗口 · Esc 退出", "Drag to select · Click a window · Esc to exit"),
            Some(_) => tr(view.lang, "拖动调整 · 双击确认 · Esc 取消", "Drag to adjust · Double-click to confirm · Esc to cancel"),
        };
        let galley = painter.layout_no_wrap(hint.to_string(), FontId::proportional(12.0), theme::text());
        let chip = egui::Rect::from_center_size(
            pos2(full.center().x, full.max.y - 44.0),
            galley.size() + vec2(22.0, 12.0),
        );
        painter.rect_filled(chip, cr(8), theme::toolbar_bg());
        painter.rect_stroke(chip, cr(8), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);
        painter.galley(chip.min + vec2(11.0, 6.0), galley, theme::text());

        // 锁定比例时在上方多一条状态条，明确当前比例与切换键
        if let Some(ratio) = view.aspect {
            let text = format!(
                "{} {} · R",
                tr(view.lang, "锁定比例", "Ratio locked"),
                padada_core::aspect::label(ratio)
            );
            let g = painter.layout_no_wrap(text, FontId::proportional(12.0), theme::text());
            let c = egui::Rect::from_center_size(
                pos2(full.center().x, full.max.y - 76.0),
                g.size() + vec2(18.0, 10.0),
            );
            painter.rect_filled(c, cr(8), theme::toolbar_bg());
            painter.rect_stroke(c, cr(8), Stroke::new(1.0, theme::capture_accent()), egui::StrokeKind::Inside);
            painter.galley(c.min + vec2(9.0, 5.0), g, theme::text());
        }
    }

    // 7. 放大镜
    if view.magnifier && !view.confirmed {
        if let Some(c) = view.cursor {
            draw_magnifier(&painter, view, full, base, c);
        }
    }

    response
}

/// 放大镜里一个源像素占的屏幕点数（至少 1pt）。
fn loupe_cell(scale: f32, zoom: f32) -> f32 {
    (scale * zoom).max(1.0)
}

fn draw_magnifier(
    painter: &egui::Painter,
    view: &OverlayView,
    full: egui::Rect,
    base: egui::Pos2,
    c: Pt,
) {
    const VIEW: f32 = 144.0;
    const BAR_H: f32 = 48.0;
    let total = vec2(VIEW, VIEW + BAR_H);
    let mut origin = pos2(
        base.x + c.x * view.scale + 26.0,
        base.y + c.y * view.scale + 26.0,
    );
    if origin.x + total.x > full.max.x - 8.0 {
        origin.x = base.x + c.x * view.scale - total.x - 26.0;
    }
    if origin.y + total.y > full.max.y - 8.0 {
        origin.y = base.y + c.y * view.scale - total.y - 26.0;
    }
    origin.x = origin.x.clamp(full.min.x + 8.0, (full.max.x - total.x - 8.0).max(full.min.x + 8.0));
    origin.y = origin.y.clamp(full.min.y + 8.0, (full.max.y - total.y - 8.0).max(full.min.y + 8.0));
    let body = egui::Rect::from_min_size(origin, total);
    let lens = egui::Rect::from_min_size(origin, vec2(VIEW, VIEW));
    widgets::paint_elevation(painter, body, 8, widgets::Elevation::Float);
    painter.rect_filled(body, cr(8), theme::bg_overlay_bar());
    painter.rect_stroke(body, cr(8), Stroke::new(1.0, theme::border_popover()), egui::StrokeKind::Inside);

    // 每个源像素画成一个小方块：NEAREST、不拉伸边缘；越界画棋盘格。
    let cell = loupe_cell(view.scale, view.zoom);
    let half = VIEW / 2.0 / cell;
    let left = c.x - half;
    let top = c.y - half;
    let clip = painter.with_clip_rect(lens.shrink(1.0));
    let start_x = left.floor() as i64;
    let start_y = top.floor() as i64;
    let cols = (VIEW / cell).ceil() as i64 + 2;
    for row in 0..cols {
        for col in 0..cols {
            let sx = start_x + col;
            let sy = start_y + row;
            let x0 = lens.min.x + (sx as f32 - left) * cell;
            let y0 = lens.min.y + (sy as f32 - top) * cell;
            let r = egui::Rect::from_min_size(pos2(x0, y0), vec2(cell + 0.5, cell + 0.5));
            if !r.intersects(lens) {
                continue;
            }
            let color = if sx >= 0
                && sy >= 0
                && (sx as u32) < view.image.width()
                && (sy as u32) < view.image.height()
            {
                let p = view.image.get_pixel(sx as u32, sy as u32).0;
                Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])
            } else if (sx + sy) & 1 == 0 {
                theme::control_disabled()
            } else {
                theme::bg_popover()
            };
            clip.rect_filled(r, 0, color);
        }
    }
    if cell >= 4.0 {
        // 双色网格：白/深底都能看见（先白光后黑光叠成中性灰）。
        let grid_white = Stroke::new(1.0, Color32::from_white_alpha(70));
        let grid_black = Stroke::new(1.0, Color32::from_black_alpha(70));
        let mut k = start_x as f32;
        while k <= start_x as f32 + cols as f32 {
            let x = lens.min.x + (k - left) * cell;
            if x > lens.min.x && x < lens.max.x {
                clip.line_segment([pos2(x, lens.min.y), pos2(x, lens.max.y)], grid_white);
                clip.line_segment([pos2(x, lens.min.y), pos2(x, lens.max.y)], grid_black);
            }
            k += 1.0;
        }
        let mut k = start_y as f32;
        while k <= start_y as f32 + cols as f32 {
            let y = lens.min.y + (k - top) * cell;
            if y > lens.min.y && y < lens.max.y {
                clip.line_segment([pos2(lens.min.x, y), pos2(lens.max.x, y)], grid_white);
                clip.line_segment([pos2(lens.min.x, y), pos2(lens.max.x, y)], grid_black);
            }
            k += 1.0;
        }
    }
    let cx0 = lens.min.x + (c.x.floor() - left) * cell;
    let cy0 = lens.min.y + (c.y.floor() - top) * cell;
    let center = egui::Rect::from_min_size(pos2(cx0, cy0), vec2(cell, cell));
    clip.rect_stroke(
        center.expand(1.0),
        0,
        Stroke::new(1.0, Color32::from_black_alpha(200)),
        egui::StrokeKind::Outside,
    );
    clip.rect_stroke(
        center,
        0,
        Stroke::new(1.0, Color32::from_white_alpha(240)),
        egui::StrokeKind::Inside,
    );

    let bar = egui::Rect::from_min_size(pos2(origin.x, lens.max.y), vec2(VIEW, BAR_H));
    let px = view.pixel;
    let mut x = bar.min.x + 8.0;
    if let Some(px) = px {
        let sw = egui::Rect::from_min_size(pos2(x, bar.min.y + 8.0), vec2(12.0, 12.0));
        painter.rect_filled(sw, cr(2), px);
        painter.rect_stroke(sw, cr(2), Stroke::new(1.0, theme::border_input()), egui::StrokeKind::Inside);
        x += 16.0;
        widgets::text_ink_left(
            painter,
            egui::Rect::from_min_max(pos2(x, bar.min.y + 6.0), pos2(bar.max.x - 6.0, bar.min.y + 22.0)),
            &format!("#{:02X}{:02X}{:02X}", px.r(), px.g(), px.b()),
            theme::text_micro_mono(),
            theme::text_primary(),
            f32::INFINITY,
        );
        widgets::text_ink_right(
            painter,
            egui::Rect::from_min_max(pos2(x, bar.min.y + 6.0), pos2(bar.max.x - 6.0, bar.min.y + 22.0)),
            &format!("{},{},{}", px.r(), px.g(), px.b()),
            theme::text_micro_mono(),
            theme::text_secondary(),
            f32::INFINITY,
        );
    }
    widgets::text_ink_left(
        painter,
        egui::Rect::from_min_max(pos2(bar.min.x + 8.0, bar.min.y + 24.0), pos2(bar.max.x - 34.0, bar.min.y + BAR_H - 2.0)),
        &format!("({}, {})  {:.0}×", c.x.round() as i32, c.y.round() as i32, view.zoom),
        theme::text_micro_mono(),
        theme::text_secondary(),
        f32::INFINITY,
    );
    widgets::text_ink_right(
        painter,
        egui::Rect::from_min_max(pos2(bar.min.x + 8.0, bar.min.y + 24.0), pos2(bar.max.x - 6.0, bar.min.y + BAR_H - 2.0)),
        tr(view.lang, "C 复制", "C Copy"),
        theme::text_micro(),
        theme::text_muted(),
        f32::INFINITY,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loupe_cell_scales_with_zoom_and_never_below_one_point() {
        assert_eq!(loupe_cell(2.0, 2.0), 4.0);
        assert_eq!(loupe_cell(0.5, 8.0), 4.0);
        assert_eq!(loupe_cell(1.0, 4.0), 4.0);
        // 极小倍率也至少 1pt，避免零尺寸采样。
        assert_eq!(loupe_cell(0.1, 1.0), 1.0);
    }
}
