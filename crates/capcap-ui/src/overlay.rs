//! 框选遮罩视图。
//!
//! 采用「冻结帧」方案：进入遮罩时把整个虚拟桌面截成一张图当背景，
//! 之后所有绘制都是在这张图上做，不再实时合成桌面——
//! 这样 4K 多屏也能稳定 60fps，且框选过程中画面不会因为桌面变化而「跳」。

use capcap_core::i18n::tr;
use capcap_core::{Lang, Pt, Rect};
use egui::{pos2, vec2, Align2, Color32, FontId, Response, Sense, Stroke, Ui};

use crate::theme::{self, cr};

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

    // 2. 暗化（有选区时挖洞）
    if let Some(sel) = view.selection {
        let r = view.rect_to_screen(base, sel).intersect(full);
        // 上
        painter.rect_filled(
            egui::Rect::from_min_max(full.min, pos2(full.max.x, r.min.y)),
            0,
            dim,
        );
        // 下
        painter.rect_filled(
            egui::Rect::from_min_max(pos2(full.min.x, r.max.y), full.max),
            0,
            dim,
        );
        // 左
        painter.rect_filled(
            egui::Rect::from_min_max(pos2(full.min.x, r.min.y), pos2(r.min.x, r.max.y)),
            0,
            dim,
        );
        // 右
        painter.rect_filled(
            egui::Rect::from_min_max(pos2(r.max.x, r.min.y), pos2(full.max.x, r.max.y)),
            0,
            dim,
        );
        // 选区边框
        painter.rect_stroke(r, 0, Stroke::new(1.5, theme::accent()), egui::StrokeKind::Outside);

        if !view.confirmed {
            // 8 个手柄
            for (i, h) in view.selection_handles(base, sel).iter().enumerate() {
                let _ = i;
                painter.rect_filled(
                    egui::Rect::from_center_size(*h, vec2(7.0, 7.0)),
                    cr(1),
                    Color32::WHITE,
                );
                painter.rect_stroke(
                    egui::Rect::from_center_size(*h, vec2(7.0, 7.0)),
                    cr(1),
                    Stroke::new(1.0, theme::accent()),
                    egui::StrokeKind::Inside,
                );
            }
        }
    } else {
        painter.rect_filled(full, 0, dim);
    }

    // 3. 悬停窗口高亮
    if view.selection.is_none() {
        if let Some((rect, title)) = &view.hover {
            let r = view.rect_to_screen(base, *rect);
            painter.rect_filled(r, cr(2), theme::sel_hint());
            painter.rect_stroke(r, cr(2), Stroke::new(1.5, theme::accent()), egui::StrokeKind::Outside);

            let label = if title.is_empty() { "窗口" } else { title.as_str() };
            let short: String = label.chars().take(28).collect();
            let galley = painter.layout_no_wrap(short, FontId::proportional(11.5), theme::text());
            let chip = egui::Rect::from_min_size(
                pos2(r.min.x, (r.min.y - 22.0).max(base.y + 2.0)),
                galley.size() + vec2(14.0, 8.0),
            );
            painter.rect_filled(chip, cr(4), theme::toolbar_bg());
            painter.galley(chip.min + vec2(7.0, 4.0), galley, theme::text());
        }
    }

    // 4. 十字准星
    if let (Some(c), None) = (view.cursor, view.selection) {
        let p = view.to_screen(base, c);
        let line = Stroke::new(1.0, Color32::from_white_alpha(90));
        painter.line_segment([pos2(full.min.x, p.y), pos2(full.max.x, p.y)], line);
        painter.line_segment([pos2(p.x, full.min.y), pos2(p.x, full.max.y)], line);
    }

    // 5. 尺寸标签
    if view.show_size_label {
        if let Some(sel) = view.selection {
            let r = view.rect_to_screen(base, sel);
            let text = format!("{} × {}", sel.w.round() as i32, sel.h.round() as i32);
            let galley = painter.layout_no_wrap(text, FontId::proportional(11.5), theme::text());
            let chip = egui::Rect::from_min_size(
                pos2(r.min.x, (r.min.y - 24.0).max(base.y + 2.0)),
                galley.size() + vec2(14.0, 8.0),
            );
            painter.rect_filled(chip, cr(4), theme::toolbar_bg());
            painter.galley(chip.min + vec2(7.0, 4.0), galley, theme::text());
        }
    }

    // 6. 底部提示条（首次框选时给操作指引，与 capcap 的 toast 一致）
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
                capcap_core::aspect::label(ratio)
            );
            let g = painter.layout_no_wrap(text, FontId::proportional(12.0), theme::accent());
            let c = egui::Rect::from_center_size(
                pos2(full.center().x, full.max.y - 76.0),
                g.size() + vec2(18.0, 10.0),
            );
            painter.rect_filled(c, cr(8), theme::toolbar_bg());
            painter.rect_stroke(c, cr(8), Stroke::new(1.0, theme::accent_dim()), egui::StrokeKind::Inside);
            painter.galley(c.min + vec2(9.0, 5.0), g, theme::accent());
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

impl<'a> OverlayView<'a> {
    fn selection_handles(&self, base: egui::Pos2, sel: Rect) -> [egui::Pos2; 8] {
        sel.handles().map(|p| self.to_screen(base, p))
    }
}

fn draw_magnifier(painter: &egui::Painter, view: &OverlayView, full: egui::Rect, base: egui::Pos2, c: Pt) {
    let size = vec2(150.0, 150.0 / view.zoom.max(2.0) * 2.2);
    let mut origin = pos2(
        base.x + c.x * view.scale + 26.0,
        base.y + c.y * view.scale + 26.0,
    );
    if origin.x + size.x > full.max.x - 8.0 {
        origin.x = base.x + c.x * view.scale - size.x - 26.0;
    }
    if origin.y + size.y > full.max.y - 8.0 {
        origin.y = base.y + c.y * view.scale - size.y - 26.0;
    }
    let rect = egui::Rect::from_min_size(origin, size);

    // 采样区域（物理像素）→ uv
    let (iw, ih) = (view.image_size.0 as f32, view.image_size.1 as f32);
    let half_w = size.x / view.scale / view.zoom / 2.0;
    let half_h = size.y / view.scale / view.zoom / 2.0;
    let u0 = ((c.x - half_w) / iw).clamp(0.0, 1.0);
    let v0 = ((c.y - half_h) / ih).clamp(0.0, 1.0);
    let u1 = ((c.x + half_w) / iw).clamp(0.0, 1.0);
    let v1 = ((c.y + half_h) / ih).clamp(0.0, 1.0);

    painter.rect_filled(rect.expand(2.0), cr(6), theme::toolbar_bg());
    painter.image(
        view.texture.id(),
        rect,
        egui::Rect::from_min_max(pos2(u0, v0), pos2(u1, v1)),
        Color32::WHITE,
    );
    painter.rect_stroke(rect, cr(4), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);

    // 中心准星
    let ctr = rect.center();
    painter.line_segment([pos2(ctr.x - 6.0, ctr.y), pos2(ctr.x + 6.0, ctr.y)], Stroke::new(1.0, Color32::from_white_alpha(200)));
    painter.line_segment([pos2(ctr.x, ctr.y - 6.0), pos2(ctr.x, ctr.y + 6.0)], Stroke::new(1.0, Color32::from_white_alpha(200)));

    // 颜色 / 坐标信息
    let mut info = format!("{}×{}  {:.0},{:.0}", view.zoom.round(), view.zoom.round(), c.x, c.y);
    if let Some(px) = view.pixel {
        info = format!("#{:02X}{:02X}{:02X}", px.r(), px.g(), px.b());
        let sw = egui::Rect::from_min_size(
            rect.min + vec2(6.0, 6.0),
            vec2(12.0, 12.0),
        );
        painter.rect_filled(sw, cr(2), px);
        painter.rect_stroke(sw, cr(2), Stroke::new(1.0, Color32::from_white_alpha(120)), egui::StrokeKind::Inside);
    }
    let galley = painter.layout_no_wrap(info, FontId::proportional(11.0), theme::text());
    let bar = egui::Rect::from_min_size(
        pos2(rect.min.x, rect.max.y + 4.0),
        galley.size() + vec2(12.0, 6.0),
    );
    painter.rect_filled(bar, cr(4), theme::toolbar_bg());
    painter.galley(bar.min + vec2(6.0, 3.0), galley, theme::text());

    // 十字对准提示（居中锚点）
    painter.text(
        pos2(rect.center().x, rect.min.y - 12.0),
        Align2::CENTER_CENTER,
        "◎",
        FontId::proportional(10.0),
        theme::text_dim(),
    );
}