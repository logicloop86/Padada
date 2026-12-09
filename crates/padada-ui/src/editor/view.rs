//! 编辑器主视图：画布布局、浮动工具栏、侧栏与样式条。

use padada_core::i18n::tr;
use padada_core::settings::{FONT_SIZE_MAX, FONT_SIZE_MIN};
use padada_core::toolbar::ToolbarItem;
use padada_core::{Pt, Tool};
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Rect as ERect, Sense, Stroke, Ui};

use crate::icons::{self, Icon};
use crate::theme::{self, cr};

use super::{paint_annotation, EditorAction, EditorFrame, EditorView};

// 尺寸只认 `layout::editor`。比真机 32pt 大一档，方便点，也方便认图标。
const TILE: f32 = crate::layout::editor::TOOL_TILE;
const GAP: f32 = crate::layout::editor::TOOL_GAP;
const PAD: f32 = crate::layout::editor::TOOL_PAD;
const TOOL_ICON: f32 = crate::layout::editor::TOOL_ICON;
const BAR_GAP: f32 = crate::layout::editor::TOOL_BAR_GAP;
const ROW_GAP: f32 = crate::layout::editor::TOOL_ROW_GAP;

pub fn show(ui: &mut Ui, view: &EditorView) -> EditorFrame {
    let full = ui.max_rect();
    let painter = ui.painter_at(full);
    let mut actions = Vec::new();
    let toolbar_rect;
    let mut style_rect_opt: Option<ERect> = None;
    let mut color_panel_opt: Option<ERect> = None;

    // ---------- 画布布局 ----------
    let (iw, ih) = (
        view.image_size.0.max(1) as f32,
        view.image_size.1.max(1) as f32,
    );
    let zoom = view.zoom.clamp(0.1, 8.0);
    let (image_rect, spx) = match view.preferred_rect {
        // 浮动编辑：画布就地贴在选区上（与截图时的屏幕位置、物理像素 1:1）。
        // 必须按图片宽高比等比缩放：只拿 r.width()/iw 会在 r 与图片比例不一致时
        // 把图纵向拉伸，指针映射用同一个 spx 就出现“越往下画越偏上”。
        Some(r) => {
            let base = (r.width() / iw).min(r.height() / ih).max(0.0001);
            let spx = base * zoom;
            (
                ERect::from_center_size(r.center(), vec2(iw * spx, ih * spx)),
                spx,
            )
        }
        None => {
            let margin = 92.0;
            let avail = vec2(full.width() - margin * 2.0, full.height() - margin * 2.0);
            let spx = ((avail.x / iw).min(avail.y / ih).min(1.0)) * zoom;
            let draw_size = vec2(iw * spx, ih * spx);
            (
                ERect::from_center_size(pos2(full.center().x, full.center().y - 8.0), draw_size),
                spx,
            )
        }
    };
    let image_rect = image_rect.translate(view.canvas_offset);
    // 拖选区时虚线框跟指针走，截图本身留在 image_rect。
    let selection_frame = view
        .frame_rect
        .map(|r| r.translate(view.canvas_offset))
        .unwrap_or(image_rect);
    // 手形按在选区窗口上是改选区，不是把整张图拖走。
    // 整图平移只留给工具栏上的手形按钮，以及选区外面的空白。
    let tol = crate::layout::editor::SELECTION_HIT;
    let inside_window = view.preferred_rect.is_some()
        && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| {
            image_rect.expand(tol).contains(p) || selection_frame.expand(tol).contains(p)
        });
    let mut pan_started = false;
    // 全屏选区时浮动工具栏会落在图片内部：把底部工具条那条带从画布拖拽区里
    // 挖掉，否则 hand-canvas 会抢走工具按钮的点击，表现为“所有工具都点不动”。
    let mut hand_hit = image_rect.intersect(full);
    if hand_hit.max.y > full.max.y - 80.0 {
        hand_hit.max.y = (full.max.y - 80.0).max(hand_hit.min.y);
    }
    if view.hand_tool && !inside_window {
        pan_started = ui
            .interact(hand_hit, Id::unique("hand-canvas"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::Grab)
            .drag_started_by(egui::PointerButton::Primary);
    }

    let full_uv = ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if let Some(drag) = &view.capture_drag {
        painter.image(drag.frozen.id(), image_rect, drag.uv, Color32::WHITE);
        if let Some(original) = drag.original_preview_rect {
            painter.with_clip_rect(image_rect).image(
                view.texture.id(), original, full_uv, Color32::WHITE,
            );
        }
    } else {
        painter.image(view.texture.id(), image_rect, full_uv, Color32::WHITE);
    }
    if view.preferred_rect.is_some() {
        // 浮动编辑态与框选态共用同一套选区外观：绿色虚线 + 圆手柄 + 尺寸标签。
        // 拖动选区时这套外观跟虚线框走，不跟停在原地的截图走。
        crate::widgets::paint_selection_border(&painter, selection_frame);
        crate::widgets::paint_selection_handles(&painter, selection_frame);
        let text = format!("{} × {}", view.image_size.0, view.image_size.1);
        crate::widgets::paint_size_chip(
            &painter,
            pos2(
                selection_frame.min.x,
                (selection_frame.min.y - 24.0).max(full.min.y + 2.0),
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
        paint_annotation(&painter, a, &to_screen, spx, view.color, image_rect);
    }

    // ---------- 裁剪框 ----------
    if let Some(r) = view.crop_draft {
        let screen = ERect::from_min_max(
            to_screen(Pt::new(r.x, r.y)),
            to_screen(Pt::new(r.right(), r.bottom())),
        );
        paint_crop_draft(&painter, screen, full);
    }

    // ---------- 工具栏布局 ----------
    // padada 的工具栏就是设置页里配置的那一份（默认主 23 / 侧 7），
    // 顺序、显隐都跟设置一致；未实现的工具置灰（铁律：能力缺失降级）。
    //
    // 换行规则（人体工程学）：单行放不下时**保持工具顺序**换到第二行，
    // 行内居中；不滚动、不缩小图标（Fitts 定律：按钮尺寸与可预测位置
    // 比"少占地方"重要）。正常屏幕一行即可，窄屏才会看到两行。
    let primary = &view.toolbar.primary;
    let n = primary.len();
    let margin = 8.0;
    let max_w = (full.width() - margin * 2.0).max(TILE + PAD * 2.0);
    let (per_row, rows) = toolbar_rows(n, max_w);
    let bar_w = PAD * 2.0 + per_row as f32 * TILE + per_row.saturating_sub(1) as f32 * GAP;
    let bar_h = PAD * 2.0 + rows as f32 * TILE + rows.saturating_sub(1) as f32 * ROW_GAP;

    // 拖虚线框时工具栏跟着框走，不留在原地的截图上。
    let anchor = selection_frame;
    let above_y = anchor.min.y - bar_h - BAR_GAP;
    let below_y = anchor.max.y + BAR_GAP;
    // padada 的浮动工具栏默认贴在选区**下方**，下方放不下才翻到上方。
    let bar_y = if below_y + bar_h < full.max.y - 8.0 {
        below_y
    } else if above_y > full.min.y + 8.0 {
        above_y
    } else {
        (full.max.y - bar_h - 8.0).max(full.min.y + 8.0)
    };
    let placed_above = bar_y < anchor.min.y;
    // 贴着选区水平居中，再夹回屏幕。不要钉在屏幕中央，否则选区在边上时还得先找工具栏。
    let bar_x = (anchor.center().x - bar_w / 2.0)
        .clamp(full.min.x + margin, (full.max.x - bar_w - margin).max(full.min.x + margin));
    let bar = ERect::from_min_size(pos2(bar_x, bar_y), vec2(bar_w, bar_h));
    toolbar_rect = Some(bar);

    painter.rect_filled(bar, cr(8), theme::toolbar_bg());
    painter.rect_stroke(bar, cr(8), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);

    let mut hand_button = None;
    // ---------- 主工具栏（用户配置的 primary 列表） ----------
    for (idx, item) in primary.iter().enumerate() {
        let row = idx / per_row;
        let col = idx % per_row;
        let row_len = (n - row * per_row).min(per_row);
        let row_w = row_len as f32 * TILE + row_len.saturating_sub(1) as f32 * GAP;
        let row_x = bar.center().x - row_w / 2.0;
        // 工具栏翻到选区上方时，第一行仍贴选区（在 bar 底边），后续行向上叠。
        let row_y = if placed_above {
            bar.max.y - PAD - TILE - row as f32 * (TILE + ROW_GAP)
        } else {
            bar.min.y + PAD + row as f32 * (TILE + ROW_GAP)
        };
        let rect = ERect::from_min_size(
            pos2(row_x + col as f32 * (TILE + GAP), row_y),
            vec2(TILE, TILE),
        );
        let enabled = item_enabled(*item, view);
        let tip = item_tip(*item, view, enabled);
        let resp = tool_tile(ui, &painter, rect, *item, item_active(*item, view), enabled, &tip, Id::unique(("tool", idx)));
        if enabled && resp.clicked() {
            if let Some(action) = item_action(*item) {
                actions.push(action);
            }
        }
        if *item == ToolbarItem::MoveSelection {
            hand_button = Some(rect);
            pan_started |= resp.drag_started_by(egui::PointerButton::Primary);
        }
    }

    // ---------- 样式条 ----------
    // 选中标注时也显示样式条：用标注对应的工具决定填充/字号/圆角等控件。
    let effective_tool = if view.hand_tool {
        Tool::Select
    } else if view.tool == Tool::Select {
        view.selected_tool.unwrap_or(Tool::Select)
    } else {
        view.tool
    };
    if effective_tool != Tool::Select {
        let style_h = 36.0;
        const EMOJIS: [&str; 8] = ["😀", "😂", "😍", "😎", "😭", "😡", "👍", "❤️"];
        let emoji_mode = effective_tool == Tool::Emoji;
        let fillable = matches!(effective_tool, Tool::Rect | Tool::Ellipse);
        let boldable = effective_tool == Tool::Text;
        let roundable = effective_tool == Tool::Rect;
        let outlineable = effective_tool == Tool::Text;
        let sketchable = effective_tool == Tool::Pen;
        let dashable = matches!(
            effective_tool,
            Tool::Rect | Tool::Ellipse | Tool::Line | Tool::Arrow
        );
        // 虚线按钮比普通 24×24 开关宽（48），按两格给它留位置。
        let extra = fillable as u8
            + boldable as u8
            + roundable as u8
            + outlineable as u8
            + sketchable as u8
            + dashable as u8 * 3;
        let style_w = if emoji_mode {
            EMOJIS.len() as f32 * 28.0 + PAD * 2.0
        } else {
            9.0 * 26.0 + 132.0 + PAD * 2.0 + 12.0 + extra as f32 * 30.0
        };
        // 样式条放在「工具栏的对侧」：工具栏在选区下方就放选区上方，
        // 否则右下角会和右侧动作竖栏、选区底边叠在一起。
        let style_top = if bar_y >= anchor.max.y {
            (anchor.min.y - style_h - 6.0).max(full.min.y + 6.0)
        } else {
            (anchor.max.y + 6.0).min(full.max.y - style_h - 6.0)
        };
        let mut style_bar = ERect::from_min_size(
            pos2(bar.center().x - style_w / 2.0, style_top),
            vec2(style_w, style_h),
        );
        // 全屏选区时工具栏贴在屏幕底边，样式条按 anchor 会落在同一位置：
        // 样式条（以及展开的调色盘）会压住工具栏，整条上移到工具栏上方。
        if style_bar.intersects(bar) {
            let y = (bar.min.y - style_h - 6.0).max(full.min.y + 6.0);
            style_bar = ERect::from_min_size(pos2(style_bar.min.x, y), style_bar.size());
        }
        style_rect_opt = Some(style_bar);
        painter.rect_filled(style_bar, cr(10), theme::toolbar_bg());
        painter.rect_stroke(style_bar, cr(10), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);

        // 展开的调色盘：贴在样式条上方，放不下就翻到下方。
        if view.color_panel && !emoji_mode {
            let cols = 8usize;
            let cell = 24.0;
            let gap = 2.0;
            let rows = theme::PALETTE.len().div_ceil(cols);
            let pw = cols as f32 * (cell + gap) + gap;
            let ph = rows as f32 * (cell + gap) + gap;
            let mut px = style_bar.center().x - pw / 2.0;
            let mut py = style_bar.min.y - ph - 6.0;
            if py < full.min.y + 4.0 {
                py = style_bar.max.y + 6.0;
            }
            px = px.clamp(full.min.x + 4.0, (full.max.x - pw - 4.0).max(full.min.x + 4.0));
            let panel = ERect::from_min_size(pos2(px, py), vec2(pw, ph));
            color_panel_opt = Some(panel);
            painter.rect_filled(panel, cr(10), theme::toolbar_bg());
            painter.rect_stroke(
                panel,
                cr(10),
                Stroke::new(1.0, theme::toolbar_border()),
                egui::StrokeKind::Inside,
            );
            for (i, c) in theme::PALETTE.iter().enumerate() {
                let cx = panel.min.x + gap + (i % cols) as f32 * (cell + gap);
                let cy = panel.min.y + gap + (i / cols) as f32 * (cell + gap);
                let rect = ERect::from_min_size(pos2(cx, cy), vec2(cell, cell));
                let color = theme::to_color(*c);
                let selected = view.color == color;
                if tile_swatch(ui, &painter, rect, color, selected, Id::unique(("palette", i))) {
                    actions.push(EditorAction::Color(color));
                }
            }
        }

        if emoji_mode {
            // 表情选择：8 个常用表情，选中项描边高亮。
            for (i, e) in EMOJIS.iter().enumerate() {
                let rect = ERect::from_min_size(
                    pos2(style_bar.min.x + PAD + i as f32 * 28.0, style_bar.min.y + (style_h - 24.0) / 2.0),
                    vec2(24.0, 24.0),
                );
                let resp = ui.interact(rect, Id::unique(("emoji-pick", i)), Sense::click());
                if resp.hovered() {
                    painter.rect_filled(rect, cr(5), theme::tile_hover());
                }
                if view.emoji == *e {
                    painter.rect_stroke(rect, cr(5), Stroke::new(1.5, theme::accent()), egui::StrokeKind::Inside);
                }
                crate::widgets::text_ink_centered(
                    &painter,
                    rect,
                    e,
                    FontId::proportional(18.0),
                    theme::text(),
                    rect.width(),
                );
                if resp.clicked() {
                    actions.push(EditorAction::Emoji((*e).to_owned()));
                }
            }
        } else {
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

            // 调色盘开关：一个小四色格子，展开后是 8×5 的颜色面板。
            if tile_color_panel(
                ui,
                &painter,
                ERect::from_min_size(pos2(sx, sy), vec2(20.0, 20.0)),
                view.color_panel,
                Id::unique("color-panel"),
            ) {
                actions.push(EditorAction::ToggleColorPanel);
            }
            sx += 26.0;

            sx += 6.0;
            separator(&painter, sx - 6.0, style_bar.min.y + 8.0, style_h - 16.0);
            sx += 6.0;

            // 线宽 / 字号滑块
            let slider_rect = ERect::from_min_size(
                pos2(sx, style_bar.center().y - 2.0),
                vec2(84.0, 4.0),
            );
            if effective_tool.is_text_like() {
                let val = slider_value(
                    ui,
                    slider_rect,
                    view.font_size,
                    FONT_SIZE_MIN,
                    FONT_SIZE_MAX,
                    Id::unique("fontsize"),
                );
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

            // 虚线/实线放在最右侧，做成 48×26 的文字按钮，避免 24×24 太难点。
            let dash_w = 66.0;
            let dash_x = style_bar.max.x - PAD - dash_w;
            let fill_x = if dashable {
                dash_x - 30.0
            } else {
                style_bar.max.x - PAD - 24.0
            };

            if fillable {
                let rect = ERect::from_min_size(
                    pos2(fill_x, style_bar.center().y - 12.0),
                    vec2(24.0, 24.0),
                );
                let resp = ui
                    .interact(rect, Id::unique("fill-toggle"), Sense::click())
                    .on_hover_text(tr(view.lang, "填充", "Fill"));
                if resp.hovered() {
                    painter.rect_filled(rect, cr(5), theme::tile_hover());
                }
                let inner = rect.shrink(5.0);
                if view.filled {
                    painter.rect_filled(inner, cr(2), view.color);
                } else {
                    painter.rect_stroke(
                        inner,
                        cr(2),
                        Stroke::new(1.5, view.color),
                        egui::StrokeKind::Inside,
                    );
                }
                if resp.clicked() {
                    actions.push(EditorAction::Filled(!view.filled));
                }
            }

            if dashable {
                let bw = 32.0;
                let bh = 26.0;
                let by = style_bar.center().y - bh / 2.0;
                let solid = ERect::from_min_size(pos2(dash_x, by), vec2(bw, bh));
                let dashed =
                    ERect::from_min_size(pos2(dash_x + bw + 2.0, by), vec2(bw, bh));
                let solid_resp = ui
                    .interact(solid, Id::unique("dash-solid"), Sense::click())
                    .on_hover_text(tr(view.lang, "实线", "Solid"));
                let dashed_resp = ui
                    .interact(dashed, Id::unique("dash-dashed"), Sense::click())
                    .on_hover_text(tr(view.lang, "虚线", "Dashed"));
                for (rect, active, hovered) in [
                    (solid, !view.dash, solid_resp.hovered()),
                    (dashed, view.dash, dashed_resp.hovered()),
                ] {
                    if active {
                        painter.rect_filled(rect, cr(6), theme::accent());
                    } else {
                        if hovered {
                            painter.rect_filled(rect, cr(6), theme::tile_hover());
                        }
                        painter.rect_stroke(
                            rect,
                            cr(6),
                            Stroke::new(1.0, theme::toolbar_border()),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
                let cy = solid.center().y;
                let ink_solid = if view.dash {
                    theme::text()
                } else {
                    egui::Color32::WHITE
                };
                let ink_dash = if view.dash {
                    egui::Color32::WHITE
                } else {
                    theme::text()
                };
                painter.line_segment(
                    [pos2(solid.left() + 5.0, cy), pos2(solid.right() - 5.0, cy)],
                    Stroke::new(2.0, ink_solid),
                );
                for k in 0..3 {
                    let x0 = dashed.left() + 5.0 + k as f32 * 7.0;
                    painter.line_segment(
                        [pos2(x0, cy), pos2(x0 + 4.0, cy)],
                        Stroke::new(2.0, ink_dash),
                    );
                }
                if solid_resp.clicked() {
                    actions.push(EditorAction::Dash(false));
                }
                if dashed_resp.clicked() {
                    actions.push(EditorAction::Dash(true));
                }
            }


            if boldable {
                let rect = ERect::from_min_size(
                    pos2(style_bar.max.x - PAD - 24.0, style_bar.center().y - 12.0),
                    vec2(24.0, 24.0),
                );
                let resp = ui
                    .interact(rect, Id::unique("bold-toggle"), Sense::click())
                    .on_hover_text(tr(view.lang, "加粗", "Bold"));
                if view.bold {
                    painter.rect_filled(rect, cr(5), theme::accent());
                } else if resp.hovered() {
                    painter.rect_filled(rect, cr(5), theme::tile_hover());
                }
                crate::widgets::text_ink_centered(
                    &painter,
                    rect,
                    "B",
                    theme::title_font(13.0),
                    if view.bold {
                        egui::Color32::WHITE
                    } else {
                        theme::text()
                    },
                    20.0,
                );
                if resp.clicked() {
                    actions.push(EditorAction::Bold(!view.bold));
                }
            }

            if roundable {
                let round_x = if dashable {
                    fill_x - 30.0
                } else {
                    style_bar.max.x - PAD - 54.0
                };
                let rect = ERect::from_min_size(
                    pos2(round_x, style_bar.center().y - 12.0),
                    vec2(24.0, 24.0),
                );
                let resp = ui
                    .interact(rect, Id::unique("round-toggle"), Sense::click())
                    .on_hover_text(tr(view.lang, "圆角矩形", "Rounded corners"));
                if view.rounded {
                    painter.rect_filled(rect, cr(5), theme::accent());
                } else if resp.hovered() {
                    painter.rect_filled(rect, cr(5), theme::tile_hover());
                }
                let inner = ERect::from_center_size(rect.center(), vec2(14.0, 10.0));
                let fg = if view.rounded {
                    egui::Color32::WHITE
                } else {
                    view.color
                };
                painter.rect_stroke(inner, cr(4), Stroke::new(1.5, fg), egui::StrokeKind::Inside);
                if resp.clicked() {
                    actions.push(EditorAction::Rounded(!view.rounded));
                }
            }

            if sketchable {
                let rect = ERect::from_min_size(
                    pos2(style_bar.max.x - PAD - 24.0, style_bar.center().y - 12.0),
                    vec2(24.0, 24.0),
                );
                let resp = ui
                    .interact(rect, Id::unique("sketch-toggle"), Sense::click())
                    .on_hover_text(tr(view.lang, "手绘笔触", "Sketch stroke"));
                if view.sketch {
                    painter.rect_filled(rect, cr(5), theme::accent());
                } else if resp.hovered() {
                    painter.rect_filled(rect, cr(5), theme::tile_hover());
                }
                crate::widgets::text_ink_centered(
                    &painter,
                    rect,
                    "S",
                    theme::title_font(13.0),
                    if view.sketch {
                        egui::Color32::WHITE
                    } else {
                        theme::text()
                    },
                    20.0,
                );
                if resp.clicked() {
                    actions.push(EditorAction::Sketch(!view.sketch));
                }
            }

            if outlineable {
                let rect = ERect::from_min_size(
                    pos2(style_bar.max.x - PAD - 24.0 - 30.0, style_bar.center().y - 12.0),
                    vec2(24.0, 24.0),
                );
                let resp = ui
                    .interact(rect, Id::unique("outline-toggle"), Sense::click())
                    .on_hover_text(tr(view.lang, "文字描边", "Text outline"));
                if view.outline {
                    painter.rect_filled(rect, cr(5), theme::accent());
                } else if resp.hovered() {
                    painter.rect_filled(rect, cr(5), theme::tile_hover());
                }
                crate::widgets::text_ink_centered(
                    &painter,
                    rect,
                    "O",
                    theme::title_font(13.0),
                    if view.outline {
                        egui::Color32::WHITE
                    } else {
                        theme::text()
                    },
                    20.0,
                );
                if resp.clicked() {
                    actions.push(EditorAction::Outline(!view.outline));
                }
            }
        }
    }

    // ---------- 右侧动作竖栏（padada：长截图/上传/保存/钉图/录屏/取消/确认） ----------
    let action_bar = paint_action_bar(ui, &painter, view, anchor, full, &mut actions);

    // ---------- 左侧竖栏（padada 没有这一条；我方保留「选择/设置」两个功能入口） ----------
    let side_w = TILE + PAD * 2.0;
    let side_h = 2.0 * (TILE + GAP) + PAD * 2.0;
    let side_x = (anchor.min.x - side_w - 12.0).max(full.min.x + 8.0);
    let side = ERect::from_min_size(pos2(side_x, anchor.min.y), vec2(side_w, side_h));
    painter.rect_filled(side, cr(9), theme::toolbar_bg());
    painter.rect_stroke(side, cr(9), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);

    let mut sy2 = side.min.y + PAD;
    let sx2 = side.min.x + PAD;
    // 橡皮擦/取色器已进主工具栏（用户可配置），这里只留「选择（移动标注）」与「设置」。
    let side_buttons = [
        (Icon::Select, tr(view.lang, "选择 / 移动标注", "Select / Move"), view.tool == Tool::Select && !view.hand_tool, Id::unique("side-select"), 0u8),
        (Icon::Settings, tr(view.lang, "设置", "Settings"), false, Id::unique("side-settings"), 1u8),
    ];
    for (icon, tip, active, id, which) in side_buttons {
        let rect = ERect::from_min_size(pos2(sx2, sy2), vec2(TILE, TILE));
        if tile(ui, &painter, rect, icon, active, true, tip, id) {
            match which {
                0 => actions.push(EditorAction::SetTool(Tool::Select)),
                _ => actions.push(EditorAction::OpenSettings),
            }
        }
        sy2 += TILE + GAP;
    }

    // ---------- 底部快捷键提示 ----------
    let hint = view
        .scale_hint
        .unwrap_or_else(|| {
            tr(
                view.lang,
                "Shift 多选 · Enter 复制 · Ctrl+S 保存 · 滚轮缩放 · Esc 取消",
                "Shift multi-select · Enter copy · Ctrl+S save · Esc cancel",
            )
        });
    let galley = painter.layout_no_wrap(hint.to_string(), FontId::proportional(11.0), theme::text_dim());
    // 全屏/窗口选区时工具栏贴在屏幕底部，提示文字原来画在 max.y-28，
    // 正好被工具栏压住。与工具栏相交时整体上移到工具栏上方。
    let hint_x = full.center().x - galley.size().x / 2.0;
    let hint_h = galley.size().y;
    let blockers: Vec<ERect> = [toolbar_rect, style_rect_opt, color_panel_opt]
        .into_iter()
        .flatten()
        .collect();
    let mut hint_y = full.max.y - 28.0;
    // 逐个避让：抬到工具栏上方后可能又压到样式条，必须重新检查，
    // 直到不再和任何遮挡物相交（最多几层）。
    for _ in 0..4 {
        let rect = ERect::from_min_size(pos2(hint_x, hint_y), galley.size());
        let next = blockers
            .iter()
            .filter(|b| b.intersects(rect))
            .map(|b| (b.min.y - hint_h - 6.0).max(full.min.y + 8.0))
            .filter(|y| *y < hint_y)
            .reduce(f32::min);
        match next {
            Some(y) => hint_y = y,
            None => break,
        }
    }
    // 调色盘展开时不画快捷键提示：调色盘是从样式条向上展开的临时浮层，
    // 提示留着只会被它压住。收起调色盘后提示自动回来，位置不变。
    if color_panel_opt.is_none() {
        painter.galley(pos2(hint_x, hint_y), galley, theme::text_dim());
    }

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
        pan_started,
        hand_button,
        action_bar,
        toolbar: toolbar_rect,
    }
}


/// 裁剪框：框外压暗 + 绿色虚线边。只画，不做任何命中/业务判断。
fn paint_crop_draft(painter: &egui::Painter, rect: ERect, full: ERect) {
    let dim = Color32::from_black_alpha(120);
    let r = rect.intersect(full);
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return;
    }
    for band in [
        ERect::from_min_max(full.min, pos2(full.max.x, r.min.y)),
        ERect::from_min_max(pos2(full.min.x, r.max.y), full.max),
        ERect::from_min_max(pos2(full.min.x, r.min.y), pos2(r.min.x, r.max.y)),
        ERect::from_min_max(pos2(r.max.x, r.min.y), pos2(full.max.x, r.max.y)),
    ] {
        painter.rect_filled(band, egui::CornerRadius::ZERO, dim);
    }
    let stroke = Stroke::new(1.5, theme::accent());
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    for i in 0..4 {
        painter.add(egui::Shape::dashed_line(
            &[corners[i], corners[(i + 1) % 4]],
            stroke,
            6.0,
            4.0,
        ));
    }
}

/// 右侧动作竖栏：渲染用户配置的 side 列表（默认 7 项，与 padada 一致）。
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
) -> Option<ERect> {
    use crate::layout::editor as L;

    let side = &view.toolbar.side;
    if side.is_empty() {
        return None;
    }
    // 侧栏过高（用户把很多工具拖进来）时压缩槽高，保证整条可见。
    let slot = L::ACTION_SLOT
        .min((full.height() - 16.0 - L::ACTION_PAD * 2.0) / side.len() as f32)
        .max(8.0);
    let bar_h = L::ACTION_PAD * 2.0 + side.len() as f32 * slot;
    let ax = (image_rect.max.x + L::ACTION_GAP).min(full.max.x - L::ACTION_W - 8.0);
    let ay = (image_rect.max.y - L::ACTION_BOTTOM_INSET - bar_h).max(full.min.y + 8.0);
    let bar = ERect::from_min_size(pos2(ax, ay), vec2(L::ACTION_W, bar_h));
    painter.rect_filled(bar, cr(L::ACTION_RADIUS), theme::toolbar_bg());
    painter.rect_stroke(
        bar,
        cr(L::ACTION_RADIUS),
        Stroke::new(1.0, theme::toolbar_border()),
        egui::StrokeKind::Inside,
    );

    let disabled_color = theme::text_dim().gamma_multiply(0.55);

    for (i, item) in side.iter().enumerate() {
        let cy = bar.min.y + L::ACTION_PAD + slot * (i as f32 + 0.5);
        let hit = ERect::from_center_size(pos2(bar.center().x, cy), vec2(slot, slot));
        let resp = ui.interact(hit, Id::unique(("action-bar", i)), Sense::click());
        let enabled = item_enabled(*item, view);
        if enabled && resp.hovered() {
            painter.rect_filled(hit, cr(8), theme::tile_hover());
        }
        let color = if !enabled {
            disabled_color
        } else {
            match item.tint_role() {
                padada_core::toolbar::IconRole::Danger => theme::traffic_close(),
                padada_core::toolbar::IconRole::Accent => theme::accent(),
                padada_core::toolbar::IconRole::Normal => theme::text(),
            }
        };
        let icon_rect = ERect::from_center_size(
            pos2(bar.center().x, cy),
            vec2(L::ACTION_ICON, L::ACTION_ICON),
        );
        crate::tool_icons::paint(painter, icon_rect, *item, color, theme::toolbar_bg());
        // 置灰项同样带提示（含「暂未支持」后缀），见 tool_tile 的同一规则。
        let resp = resp.on_hover_text(item_tip(*item, view, enabled));
        if enabled && resp.clicked() {
            if let Some(action) = item_action(*item) {
                actions.push(action);
            }
        }
    }
    Some(bar)
}

/// ToolbarItem → 标注工具；尚未实现的返回 None（图标置灰）。
fn tool_for_item(item: ToolbarItem) -> Option<Tool> {
    use ToolbarItem::*;
    Some(match item {
        Rectangle => Tool::Rect,
        Ellipse => Tool::Ellipse,
        Line => Tool::Line,
        Arrow => Tool::Arrow,
        Pen => Tool::Pen,
        Marker => Tool::Highlighter,
        Mosaic => Tool::Mosaic,
        Spotlight => Tool::Spotlight,
        Eraser => Tool::Eraser,
        Numbered => Tool::Number,
        Text => Tool::Text,
        Crop => Tool::Crop,
        Magnifier => Tool::Magnifier,
        Emoji => Tool::Emoji,
        _ => return None,
    })
}

/// 是否已经有可用行为（未实现的工具置灰，不弹错误）。
fn item_supported(item: ToolbarItem) -> bool {
    use ToolbarItem::*;
    matches!(
        item,
        Rectangle
            | Ellipse
            | Line
            | Arrow
            | Pen
            | Marker
            | Mosaic
            | Spotlight
            | Eraser
            | Numbered
            | Text
            | Crop
            | Beautify
            | InsertImage
            | Magnifier
            | Emoji
            | Ocr
            | ScreenshotTranslate
            | Upload
            | Record
            | ScrollCapture
            | ColorPicker
            | Undo
            | Redo
            | Rotate
            | MoveSelection
            | Save
            | Pin
            | Close
            | Confirm
    )
}

fn item_enabled(item: ToolbarItem, view: &EditorView) -> bool {
    match item {
        ToolbarItem::Undo => view.can_undo,
        ToolbarItem::Redo => view.can_redo,
        _ => item_supported(item),
    }
}

fn item_active(item: ToolbarItem, view: &EditorView) -> bool {
    match item {
        ToolbarItem::MoveSelection => view.hand_tool,
        ToolbarItem::ColorPicker => view.eyedropper,
        ToolbarItem::Record => view.recording,
        _ => !view.hand_tool && tool_for_item(item).is_some_and(|t| view.tool == t),
    }
}

/// 工具项对应的编辑动作（供 app 层的快捷键分发复用，避免第二套映射）。
pub fn toolbar_action(item: ToolbarItem) -> Option<EditorAction> {
    item_action(item)
}

fn item_action(item: ToolbarItem) -> Option<EditorAction> {
    if let Some(tool) = tool_for_item(item) {
        return Some(EditorAction::SetTool(tool));
    }
    match item {
        ToolbarItem::ColorPicker => Some(EditorAction::ToggleEyedropper),
        ToolbarItem::MoveSelection => Some(EditorAction::ToggleHandTool),
        ToolbarItem::Undo => Some(EditorAction::Undo),
        ToolbarItem::Redo => Some(EditorAction::Redo),
        ToolbarItem::Rotate => Some(EditorAction::Rotate),
        ToolbarItem::Beautify => Some(EditorAction::Beautify),
        ToolbarItem::InsertImage => Some(EditorAction::InsertImage),
        ToolbarItem::Ocr => Some(EditorAction::Ocr),
        ToolbarItem::ScreenshotTranslate => Some(EditorAction::ScreenshotTranslate),
        ToolbarItem::Upload => Some(EditorAction::Upload),
        ToolbarItem::Record => Some(EditorAction::Record),
        ToolbarItem::ScrollCapture => Some(EditorAction::ScrollCapture),
        ToolbarItem::Save => Some(EditorAction::Save),
        ToolbarItem::Pin => Some(EditorAction::Pin),
        ToolbarItem::Close => Some(EditorAction::Cancel),
        ToolbarItem::Confirm => Some(EditorAction::Copy),
        _ => None,
    }
}

fn item_tip(item: ToolbarItem, view: &EditorView, enabled: bool) -> String {
    if item == ToolbarItem::MoveSelection {
        return tr(view.lang, "手形移动 · 点选后拖动画布", "Hand tool · Select, then drag the canvas").into();
    }
    if enabled {
        item.title(view.lang).to_string()
    } else {
        format!(
            "{} {}",
            item.title(view.lang),
            tr(view.lang, "（暂未支持）", "(not yet supported)")
        )
    }
}

/// 工具栏格的统一绘制：用 `tool_icons` 的 30 个工具图形（与设置页工具格同源）。
fn tool_tile(
    ui: &mut Ui,
    painter: &egui::Painter,
    rect: ERect,
    item: ToolbarItem,
    active: bool,
    enabled: bool,
    tooltip: &str,
    id: Id,
) -> egui::Response {
    let resp = if item == ToolbarItem::MoveSelection {
        ui.interact(rect, id, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Grab)
    } else {
        ui.interact(rect, id, Sense::click())
    };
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
    let icon_rect = ERect::from_center_size(rect.center(), vec2(TOOL_ICON, TOOL_ICON));
    crate::tool_icons::paint(painter, icon_rect, item, color, theme::toolbar_bg());
    if active {
        let mark_h = rect.height() * 0.44;
        painter.rect_filled(
            ERect::from_min_size(
                pos2(rect.min.x + 1.0, rect.center().y - mark_h / 2.0),
                vec2(2.0, mark_h),
            ),
            cr(1),
            theme::accent(),
        );
    }
    // 置灰的工具也要带提示（提示文案里已追加「暂未支持」）：
    // 灰色图标连名字都没有时，用户无法知道它是什么、为什么点不动。
    // 注意不能用 `on_disabled_hover_text`——那要求 response 本身是禁用态，
    // 而这里的格子都是用 `ui.interact` 手绘的，response 永远 enabled；
    // 提示文案已经说明了「暂未支持」，普通 tooltip 足够。
    resp.on_hover_text(tooltip)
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
        let mark_h = rect.height() * 0.44;
        painter.rect_filled(
            ERect::from_min_size(
                pos2(rect.min.x + 1.0, rect.center().y - mark_h / 2.0),
                vec2(2.0, mark_h),
            ),
            cr(1),
            theme::accent(),
        );
    }
    if enabled {
        let resp = resp.on_hover_text(tooltip);
        resp.clicked()
    } else {
        // 手绘格子的 response 永远是 enabled，见 tool_tile 同一说明。
        resp.on_hover_text(tooltip);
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

/// 工具栏换行：单行放得下返回 `(count, 1)`；否则返回 `(每行个数, 行数)`。
///
/// 只做"按屏幕宽度换行"，不滚动、不缩小图标：工具顺序保持不变，
/// 行内居中，第一行始终最靠近选区。
fn toolbar_rows(count: usize, available: f32) -> (usize, usize) {
    let one_row_w = PAD * 2.0 + count as f32 * TILE + count.saturating_sub(1) as f32 * GAP;
    if one_row_w <= available || count == 0 {
        return (count.max(1), 1);
    }
    let k = (((available - PAD * 2.0 + GAP) / (TILE + GAP)).floor() as usize).max(1);
    (k, count.div_ceil(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_fits_in_one_row_on_wide_screens() {
        // 44pt 格 + 8pt 间隙：23 个工具一行约 1200pt，1536 宽的桌面仍然一行。
        assert_eq!(toolbar_rows(23, 1520.0), (23, 1));
        assert_eq!(toolbar_rows(23, 1200.0), (23, 1));
        assert_eq!(toolbar_rows(0, 800.0), (1, 1));
    }

    #[test]
    fn toolbar_wraps_preserving_order_when_narrow() {
        // 800pt：k = floor((800 − 12 + 8) / 52) = 15 → 两行（15 + 8）。
        assert_eq!(toolbar_rows(23, 800.0), (15, 2));
        // 600pt：k = floor(596 / 52) = 11 → 三行（11 + 11 + 1）。
        assert_eq!(toolbar_rows(23, 600.0), (11, 3));
        // 300pt：k = floor(296 / 52) = 5 → 五行。
        assert_eq!(toolbar_rows(23, 300.0), (5, 5));
        // 极窄也要至少每行 1 个，不许除零。
        assert_eq!(toolbar_rows(23, 10.0), (1, 23));
    }
}

/// 调色盘开关：四色小方格，打开时描边高亮。
fn tile_color_panel(
    ui: &mut Ui,
    painter: &egui::Painter,
    rect: ERect,
    open: bool,
    id: Id,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    if resp.hovered() || open {
        painter.rect_filled(rect.expand(2.0), cr(6), theme::tile_hover());
    }
    let c = rect.center();
    let swatch = [
        (pos2(c.x - 4.0, c.y - 4.0), theme::to_color([255, 59, 48, 255])),
        (pos2(c.x + 4.0, c.y - 4.0), theme::to_color([255, 204, 0, 255])),
        (pos2(c.x - 4.0, c.y + 4.0), theme::to_color([52, 199, 89, 255])),
        (pos2(c.x + 4.0, c.y + 4.0), theme::to_color([0, 122, 255, 255])),
    ];
    for (p, color) in swatch {
        painter.rect_filled(ERect::from_center_size(p, vec2(6.0, 6.0)), cr(2), color);
    }
    if open {
        painter.rect_stroke(
            rect.expand(2.0),
            cr(6),
            Stroke::new(1.0, theme::accent()),
            egui::StrokeKind::Inside,
        );
    }
    resp.clicked()
}
