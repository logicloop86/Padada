//! 编辑器主视图：画布布局、浮动工具栏、侧栏与样式条。

use capcap_core::i18n::tr;
use capcap_core::{Pt, Tool};
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Rect as ERect, Sense, Stroke, Ui};

use crate::icons::{self, Icon};
use crate::theme::{self, cr};

use super::{paint_annotation, tool_name, EditorAction, EditorFrame, EditorView};

const TILE: f32 = 34.0;
const GAP: f32 = 4.0;
const PAD: f32 = 6.0;

pub fn show(ui: &mut Ui, view: &EditorView) -> EditorFrame {
    let full = ui.max_rect();
    let painter = ui.painter_at(full);
    let mut actions = Vec::new();

    // ---------- 画布布局 ----------
    let (iw, ih) = (
        view.image_size.0.max(1) as f32,
        view.image_size.1.max(1) as f32,
    );
    let (image_rect, spx) = match view.preferred_rect {
        // 浮动编辑：画布就地贴在选区上（与截图时的屏幕位置、物理像素 1:1）。
        Some(r) => (r, (r.width() / iw).max(0.0001)),
        None => {
            let margin = 92.0;
            let avail = vec2(full.width() - margin * 2.0, full.height() - margin * 2.0);
            let spx = (avail.x / iw).min(avail.y / ih).min(1.0);
            let draw_size = vec2(iw * spx, ih * spx);
            (
                ERect::from_center_size(pos2(full.center().x, full.center().y - 8.0), draw_size),
                spx,
            )
        }
    };

    painter.image(
        view.texture.id(),
        image_rect,
        ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    if view.preferred_rect.is_some() {
        // 浮动编辑态与框选态共用同一套选区外观：绿色虚线 + 圆手柄 + 尺寸标签。
        crate::widgets::paint_selection_border(&painter, image_rect);
        crate::widgets::paint_selection_handles(&painter, image_rect);
        let text = format!("{} × {}", view.image_size.0, view.image_size.1);
        crate::widgets::paint_size_chip(
            &painter,
            pos2(
                image_rect.min.x,
                (image_rect.min.y - 24.0).max(full.min.y + 2.0),
            ),
            &text,
        );
    } else {
        // 历史图再编辑：没有选区，只有一圈极细描边。
        painter.rect_stroke(
            image_rect,
            cr(2),
            Stroke::new(1.0, Color32::from_white_alpha(28)),
            egui::StrokeKind::Outside,
        );
    }

    let to_screen = |p: Pt| pos2(image_rect.min.x + p.x * spx, image_rect.min.y + p.y * spx);

    // ---------- 草稿标注 ----------
    if let Some(a) = view.drafting {
        paint_annotation(&painter, a, &to_screen, spx, view.color);
    }

    // ---------- 工具栏布局 ----------
    let tools = [
        (Tool::Rect, Icon::Rect),
        (Tool::Ellipse, Icon::Ellipse),
        (Tool::Line, Icon::Line),
        (Tool::Arrow, Icon::Arrow),
        (Tool::Pen, Icon::Pen),
        (Tool::Highlighter, Icon::Highlighter),
        (Tool::Mosaic, Icon::Mosaic),
        (Tool::Blur, Icon::Blur),
        (Tool::Text, Icon::Text),
        (Tool::Number, Icon::Number),
    ];

    let tool_w = tools.len() as f32 * (TILE + GAP);
    // 底部工具条 = 工具组 + 分隔线 + 撤销/重做；输出动作在右侧竖栏（capcap 布局）。
    let bar_w = PAD * 2.0 + tool_w + 16.0 + 2.0 * (TILE + GAP);
    let bar_h = TILE + PAD * 2.0;

    let above_y = image_rect.min.y - bar_h - 12.0;
    let below_y = image_rect.max.y + 12.0;
    // capcap 的浮动工具栏默认贴在选区**下方**，下方放不下才翻到上方。
    let bar_y = if below_y + bar_h < full.max.y - 8.0 {
        below_y
    } else if above_y > full.min.y + 8.0 {
        above_y
    } else {
        (full.max.y - bar_h - 8.0).max(full.min.y + 8.0)
    };
    let bar = ERect::from_min_size(
        pos2((full.center().x - bar_w / 2.0).max(full.min.x + 8.0), bar_y),
        vec2(bar_w, bar_h),
    );

    painter.rect_filled(bar, cr(12), theme::toolbar_bg());
    painter.rect_stroke(bar, cr(12), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);

    let mut x = bar.min.x + PAD;
    let y = bar.min.y + PAD;

    // ---------- 工具组 ----------
    for (idx, (tool, icon)) in tools.iter().enumerate() {
        let rect = ERect::from_min_size(pos2(x, y), vec2(TILE, TILE));
        let active = view.tool == *tool;
        let tip = tool_name(*tool, view.lang);
        if tile(ui, &painter, rect, *icon, active, true, tip, Id::unique(("tool", idx))) {
            actions.push(EditorAction::SetTool(*tool));
        }
        x += TILE + GAP;
    }

    x += 4.0;
    separator(&painter, x, y, TILE);
    x += 12.0;

    // ---------- 撤销 / 重做 ----------
    let undo_rect = ERect::from_min_size(pos2(x, y), vec2(TILE, TILE));
    if tile(ui, &painter, undo_rect, Icon::Undo, false, view.can_undo, tr(view.lang, "撤销 (Ctrl+Z)", "Undo (Ctrl+Z)"), Id::unique("undo")) {
        actions.push(EditorAction::Undo);
    }
    x += TILE + GAP;
    let redo_rect = ERect::from_min_size(pos2(x, y), vec2(TILE, TILE));
    if tile(ui, &painter, redo_rect, Icon::Redo, false, view.can_redo, tr(view.lang, "重做 (Ctrl+Y)", "Redo (Ctrl+Y)"), Id::unique("redo")) {
        actions.push(EditorAction::Redo);
    }

    // ---------- 样式条 ----------
    if view.tool != Tool::Select {
        let style_h = 36.0;
        let style_w = 8.0 * 26.0 + 132.0 + PAD * 2.0 + 12.0;
        // 样式条放在「工具栏的对侧」：工具栏在选区下方就放选区上方，
        // 否则右下角会和右侧动作竖栏、选区底边叠在一起。
        let style_top = if bar_y >= image_rect.max.y {
            (image_rect.min.y - style_h - 6.0).max(full.min.y + 6.0)
        } else {
            (image_rect.max.y + 6.0).min(full.max.y - style_h - 6.0)
        };
        let style_bar = ERect::from_min_size(
            pos2(bar.center().x - style_w / 2.0, style_top),
            vec2(style_w, style_h),
        );
        painter.rect_filled(style_bar, cr(10), theme::toolbar_bg());
        painter.rect_stroke(style_bar, cr(10), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);

        let mut sx = style_bar.min.x + PAD;
        let sy = style_bar.min.y + (style_h - 20.0) / 2.0;
        for (i, c) in theme::SWATCHES.iter().enumerate() {
            let rect = ERect::from_min_size(pos2(sx, sy), vec2(20.0, 20.0));
            let color = theme::to_color(*c);
            let selected = view.color == color;
            if tile_swatch(ui, &painter, rect, color, selected, Id::unique(("sw", i))) {
                actions.push(EditorAction::Color(color));
            }
            sx += 26.0;
        }

        sx += 6.0;
        separator(&painter, sx - 6.0, style_bar.min.y + 8.0, style_h - 16.0);
        sx += 6.0;

        // 线宽 / 字号滑块
        let slider_rect = ERect::from_min_size(
            pos2(sx, style_bar.center().y - 2.0),
            vec2(84.0, 4.0),
        );
        if view.tool.is_text_like() {
            let val = slider_value(ui, slider_rect, view.font_size, 10.0, 100.0, Id::unique("fontsize"));
            if (val - view.font_size).abs() > 0.01 {
                actions.push(EditorAction::FontSize(val));
            }
            painter.text(
                pos2(sx + 92.0, style_bar.center().y),
                Align2::LEFT_CENTER,
                format!("{:.0}", view.font_size),
                FontId::proportional(11.0),
                theme::text_dim(),
            );
        } else {
            let val = slider_value(ui, slider_rect, view.width, 1.0, 16.0, Id::unique("width"));
            if (val - view.width).abs() > 0.01 {
                actions.push(EditorAction::Width(val));
            }
            // 线宽预览：一段粗细可变的线
            let cy = style_bar.center().y;
            painter.line_segment(
                [pos2(sx + 92.0, cy), pos2(sx + 116.0, cy)],
                Stroke::new(view.width, view.color),
            );
        }
    }

    // ---------- 右侧动作竖栏（capcap：长截图/上传/保存/钉图/录屏/取消/确认） ----------
    paint_action_bar(ui, &painter, view, image_rect, full, &mut actions);

    // ---------- 左侧竖栏 ----------
    let side_w = TILE + PAD * 2.0;
    let side_h = 4.0 * (TILE + GAP) + PAD * 2.0;
    let side_x = (image_rect.min.x - side_w - 12.0).max(full.min.x + 8.0);
    let side = ERect::from_min_size(pos2(side_x, image_rect.min.y), vec2(side_w, side_h));
    painter.rect_filled(side, cr(12), theme::toolbar_bg());
    painter.rect_stroke(side, cr(12), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);

    let mut sy2 = side.min.y + PAD;
    let sx2 = side.min.x + PAD;
    let side_buttons = [
        (Icon::Select, tr(view.lang, "选择 / 移动标注", "Select / Move"), view.tool == Tool::Select, Id::unique("side-select"), 0u8),
        (Icon::Eraser, tr(view.lang, "橡皮擦", "Eraser"), view.tool == Tool::Eraser, Id::unique("side-eraser"), 1u8),
        (Icon::Eyedropper, tr(view.lang, "取色器", "Color picker"), view.eyedropper, Id::unique("side-pick"), 2u8),
        (Icon::Settings, tr(view.lang, "设置", "Settings"), false, Id::unique("side-settings"), 3u8),
    ];
    for (icon, tip, active, id, which) in side_buttons {
        let rect = ERect::from_min_size(pos2(sx2, sy2), vec2(TILE, TILE));
        if tile(ui, &painter, rect, icon, active, true, tip, id) {
            match which {
                0 => actions.push(EditorAction::SetTool(Tool::Select)),
                1 => actions.push(EditorAction::SetTool(Tool::Eraser)),
                2 => actions.push(EditorAction::ToggleEyedropper),
                _ => actions.push(EditorAction::OpenSettings),
            }
        }
        sy2 += TILE + GAP;
    }

    // ---------- 底部快捷键提示 ----------
    let hint = view
        .scale_hint
        .unwrap_or_else(|| tr(view.lang, "Enter 复制 · Ctrl+S 保存 · Esc 取消", "Enter to copy · Ctrl+S save · Esc cancel"));
    let galley = painter.layout_no_wrap(hint.to_string(), FontId::proportional(11.0), theme::text_dim());
    painter.galley(
        pos2(full.center().x - galley.size().x / 2.0, full.max.y - 28.0),
        galley,
        theme::text_dim(),
    );

    // ---------- toast ----------
    if let Some(msg) = view.toast {
        let galley = painter.layout_no_wrap(msg.to_string(), FontId::proportional(12.0), theme::text());
        let chip = ERect::from_center_size(
            pos2(full.center().x, full.max.y - 64.0),
            galley.size() + vec2(24.0, 14.0),
        );
        painter.rect_filled(chip, cr(8), theme::toolbar_bg());
        painter.rect_stroke(chip, cr(8), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);
        painter.galley(chip.min + vec2(12.0, 7.0), galley, theme::text());
    }

    EditorFrame {
        actions,
        image_rect,
        spx,
    }
}

/// 右侧动作竖栏（capcap `images/editor.png`：长截图/上传/保存/钉图/录屏/取消/确认）。
///
/// 未实现的动作置灰（铁律五·4：能力缺失降级，不报错）；
/// 竖栏底沿锚在选区底上方 4pt，右侧与选区留 8.5pt 间隙。
fn paint_action_bar(
    ui: &mut Ui,
    painter: &egui::Painter,
    view: &EditorView,
    image_rect: ERect,
    full: ERect,
    actions: &mut Vec<EditorAction>,
) {
    use crate::layout::editor as L;

    let ax = (image_rect.max.x + L::ACTION_GAP).min(full.max.x - L::ACTION_W - 8.0);
    let ay = (image_rect.max.y - L::ACTION_BOTTOM_INSET - L::ACTION_H).max(full.min.y + 8.0);
    let bar = ERect::from_min_size(pos2(ax, ay), vec2(L::ACTION_W, L::ACTION_H));
    painter.rect_filled(bar, cr(L::ACTION_RADIUS), theme::toolbar_bg());
    painter.rect_stroke(
        bar,
        cr(L::ACTION_RADIUS),
        Stroke::new(1.0, theme::toolbar_border()),
        egui::StrokeKind::Inside,
    );

    let enabled_color = theme::text();
    let disabled_color = theme::text_dim().gamma_multiply(0.55);
    let items: [(Icon, bool, Color32, &str); 7] = [
        (
            Icon::Scroll,
            false,
            disabled_color,
            tr(view.lang, "长截图（暂未支持）", "Scrolling capture (not yet supported)"),
        ),
        (
            Icon::Upload,
            false,
            disabled_color,
            tr(view.lang, "上传到图床（暂未支持）", "Upload to image host (not yet supported)"),
        ),
        (
            Icon::Save,
            true,
            enabled_color,
            tr(view.lang, "保存为 PNG (Ctrl+S)", "Save PNG (Ctrl+S)"),
        ),
        (
            Icon::Pin,
            true,
            enabled_color,
            tr(view.lang, "钉在屏幕上 (Ctrl+P)", "Pin on screen (Ctrl+P)"),
        ),
        (
            Icon::Record,
            false,
            disabled_color,
            tr(view.lang, "录屏（暂未支持）", "Record screen (not yet supported)"),
        ),
        (
            Icon::Close,
            true,
            theme::traffic_close(),
            tr(view.lang, "取消 (Esc)", "Cancel (Esc)"),
        ),
        (
            Icon::Check,
            true,
            theme::accent(),
            tr(view.lang, "复制到剪贴板 (Enter)", "Copy (Enter)"),
        ),
    ];

    for (i, (icon, enabled, color, tip)) in items.iter().enumerate() {
        let cy = bar.min.y + L::ACTION_PAD + L::ACTION_SLOT * (i as f32 + 0.5);
        let hit = ERect::from_center_size(
            pos2(bar.center().x, cy),
            vec2(L::ACTION_SLOT, L::ACTION_SLOT),
        );
        let resp = ui.interact(hit, Id::unique(("action-bar", i)), Sense::click());
        if *enabled && resp.hovered() {
            painter.rect_filled(hit, cr(8), theme::tile_hover());
        }
        let icon_rect = ERect::from_center_size(
            pos2(bar.center().x, cy),
            vec2(L::ACTION_ICON, L::ACTION_ICON),
        );
        icons::paint(painter, *icon, icon_rect, *color);
        if *enabled && resp.on_hover_text(*tip).clicked() {
            match i {
                2 => actions.push(EditorAction::Save),
                3 => actions.push(EditorAction::Pin),
                5 => actions.push(EditorAction::Cancel),
                6 => actions.push(EditorAction::Copy),
                _ => {}
            }
        }
    }
}

fn separator(painter: &egui::Painter, x: f32, y: f32, h: f32) {
    painter.line_segment(
        [pos2(x, y + 6.0), pos2(x, y + h - 6.0)],
        Stroke::new(1.0, theme::toolbar_border()),
    );
}

/// 方形工具按钮：返回是否被点击。
fn tile(
    ui: &mut Ui,
    painter: &egui::Painter,
    rect: ERect,
    icon: Icon,
    active: bool,
    enabled: bool,
    tooltip: &str,
    id: Id,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let hovered = resp.hovered() && enabled;
    if active {
        painter.rect_filled(rect, cr(8), theme::tile_active());
    } else if hovered {
        painter.rect_filled(rect, cr(8), theme::tile_hover());
    }
    let color = if !enabled {
        theme::text_dim().gamma_multiply(0.45)
    } else if active {
        theme::accent()
    } else {
        theme::text()
    };
    icons::paint(painter, icon, rect, color);
    if active {
        // 左侧 2px 强调条
        painter.rect_filled(
            ERect::from_min_size(pos2(rect.min.x + 1.0, rect.center().y - 7.0), vec2(2.0, 14.0)),
            cr(1),
            theme::accent(),
        );
    }
    if enabled {
        let resp = resp.on_hover_text(tooltip);
        resp.clicked()
    } else {
        false
    }
}

fn tile_swatch(
    ui: &mut Ui,
    painter: &egui::Painter,
    rect: ERect,
    color: Color32,
    selected: bool,
    id: Id,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    if resp.hovered() {
        painter.rect_filled(rect.expand(2.0), cr(6), theme::tile_hover());
    }
    painter.circle_filled(rect.center(), rect.width() * 0.42, color);
    if selected {
        painter.circle_stroke(rect.center(), rect.width() * 0.52, Stroke::new(2.0, theme::accent()));
    }
    resp.clicked()
}

/// 自定义细滑块：画轨道 + 圆点，拖动回传数值。
fn slider_value(ui: &mut Ui, rect: ERect, value: f32, min: f32, max: f32, id: Id) -> f32 {
    let hit = rect.expand2(vec2(6.0, 10.0));
    let resp = ui.interact(hit, id, Sense::click_and_drag());
    let mut v = value;
    if resp.is_pointer_button_down_on() {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let t = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
            v = min + t * (max - min);
        }
    }
    v = v.clamp(min, max);
    let t = (v - min) / (max - min);
    let painter = ui.painter();
    painter.line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(3.0, Color32::from_white_alpha(24)),
    );
    let knob = pos2(rect.min.x + rect.width() * t, rect.center().y);
    painter.line_segment(
        [rect.left_center(), pos2(knob.x, knob.y)],
        Stroke::new(3.0, theme::accent().gamma_multiply(0.9)),
    );
    painter.circle_filled(knob, 6.0, Color32::WHITE);
    v
}

/// 兼容旧调用（保留签名，避免上层改动）
#[allow(dead_code)]
fn slider(_ui: &mut Ui, _rect: ERect, _v: &mut f32, _min: f32, _max: f32, _id: Id) -> bool {
    false
}

