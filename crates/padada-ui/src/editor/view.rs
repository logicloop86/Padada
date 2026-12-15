//! 编辑器主视图：画布布局、浮动工具栏、侧栏与样式条。

use padada_core::i18n::tr;
use padada_core::settings::{FONT_SIZE_MAX, FONT_SIZE_MIN};
use padada_core::toolbar::{effective_shortcut, ToolbarItem};
use padada_core::{AnnotationKind, Pt, Tool};
use egui::{pos2, vec2, Color32, FontId, Id, Rect as ERect, Sense, Stroke, Ui, Vec2};

use crate::widgets;
use crate::theme::{self, cr};

use super::bars::{layout_bars, BarSizes};
use super::{paint_annotation, paint_spotlights, EditorAction, EditorFrame, EditorView};

// 尺寸只认 `layout::editor`。比真机 32pt 大一档，方便点，也方便认图标。
const TILE: f32 = crate::layout::editor::TOOL_TILE;
const GAP: f32 = crate::layout::editor::TOOL_GAP;
const PAD: f32 = crate::layout::editor::TOOL_PAD;
const TOOL_ICON: f32 = crate::layout::editor::TOOL_ICON;
const ROW_GAP: f32 = crate::layout::editor::TOOL_ROW_GAP;
const GROUP_GAP: f32 = 8.0;
/// 马赛克一键预设胶囊：三个按钮 + 两个间隙。
const PRESET_W: f32 = 34.0;
const PRESET_GAP: f32 = 4.0;
const MOSAIC_PRESET_BLOCK: f32 = 3.0 * PRESET_W + 2.0 * PRESET_GAP;
/// 凭证模式两枚 32pt 胶囊的宽度。
const CRED_MASK_W: f32 = 168.0;
const CRED_WM_W: f32 = 96.0;

pub fn show(ui: &mut Ui, view: &EditorView) -> EditorFrame {
    let full = ui.max_rect();
    let painter = ui.painter_at(full);
    let mut actions = Vec::new();
    let toolbar_rect;
    let mut color_panel_opt: Option<ERect> = None;

    // ---------- 画布布局 ----------
    // 画布布局只经 Viewport（缩放 + 平移一个入口），和 CapCap 的滚动视图对齐。
    let vp = crate::editor::Viewport::new(view.zoom, view.canvas_offset);
    let (canvas_rect, spx) = match &view.beautify {
        Some(b) => vp.canvas_rect(view.preferred_rect, b.output_size, full),
        None => vp.canvas_rect(view.preferred_rect, view.image_size, full),
    };
    // 美化时整张输出图（背景+内边距+投影）占据画布；源截图在内层，
    // 标注与输入命中仍用 image_rect，所以映射公式与未美化时一致。
    let image_rect = match &view.beautify {
        Some(b) => ERect::from_min_size(
            canvas_rect.min
                + vec2(
                    b.content_offset.0 as f32 * spx,
                    b.content_offset.1 as f32 * spx,
                ),
            vec2(
                view.image_size.0 as f32 * spx,
                view.image_size.1 as f32 * spx,
            ),
        ),
        None => canvas_rect,
    };
    let frame_preview_geo = view.frame_preview.as_ref().map(|preview| {
        let (frozen_screen, live_frame) = crate::editor::frame_preview_rects(
            image_rect,
            spx,
            preview.old_selection,
            preview.new_selection,
            preview.frozen_size,
        );
        (preview, frozen_screen, live_frame)
    });
    // 拖选区时虚线框跟指针走，截图本身留在 image_rect；
    // 实时裁剪预览下，框与内容共用同一个由冻结帧坐标推出的屏幕矩形。
    let selection_frame = if let Some((_, _, live_frame)) = &frame_preview_geo {
        *live_frame
    } else {
        view.frame_crop
            .map(|r| {
                ERect::from_min_max(
                    pos2(image_rect.min.x + r.x * spx, image_rect.min.y + r.y * spx),
                    pos2(
                        image_rect.min.x + r.right() * spx,
                        image_rect.min.y + r.bottom() * spx,
                    ),
                )
            })
            .or_else(|| view.frame_rect.map(|r| r.translate(view.canvas_offset)))
            .unwrap_or(image_rect)
    };
    // 手形按在选区窗口上是改选区，不是把整张图拖走。
    // 整图平移只留给工具栏上的手形按钮，以及选区外面的空白。
    let mut pan_started = false;
    // 全屏选区时浮动工具栏会落在图片内部：把底部工具条那条带从画布拖拽区里
    // 挖掉，否则 hand-canvas 会抢走工具按钮的点击，表现为“所有工具都点不动”。
    let mut hand_hit = canvas_rect.intersect(full);
    if hand_hit.max.y > full.max.y - 80.0 {
        hand_hit.max.y = (full.max.y - 80.0).max(hand_hit.min.y);
    }
    if view.hand_tool {
        pan_started = ui
            .interact(hand_hit, Id::unique("hand-canvas"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::Grab)
            .drag_started_by(egui::PointerButton::Primary);
    }

    if let Some((preview, _, live_frame)) = &frame_preview_geo {
        // 实时裁剪：背景仍由 app 层铺好整屏冻结帧并压暗，这里再按普通画布
        // 同口径补一层压暗（与松手后的观感一致），新框内画对应 UV 的原图，
        // 再把旧画布（含已烘焙标注/水印）裁进新框与旧画布的交集。
        painter.rect_filled(full, egui::CornerRadius::ZERO, Color32::from_black_alpha(140));
        if let Some(frozen) = preview.frozen {
            let uv = crate::map::selection_uv(preview.new_selection, preview.frozen_size);
            painter.image(frozen.id(), *live_frame, uv, Color32::WHITE);
        }
        let clip = image_rect.intersect(*live_frame).intersect(full);
        if clip.width() > 0.0 && clip.height() > 0.0 {
            painter.with_clip_rect(clip).image(
                view.texture.id,
                image_rect,
                view.texture.uv,
                Color32::WHITE,
            );
        }
    } else {
        // D19：缩放 <100% 时画布外统一压暗，别露出 window_bg 让人误认成桌面。
        if canvas_rect.width() < full.width() - 2.0
            || canvas_rect.height() < full.height() - 2.0
        {
            painter.rect_filled(full, egui::CornerRadius::ZERO, Color32::from_black_alpha(140));
        }
        if let Some(drag) = &view.capture_drag {
            painter.image(drag.frozen.id(), image_rect, drag.uv, Color32::WHITE);
            if let Some(original) = drag.original_preview_rect {
                painter.with_clip_rect(image_rect).image(
                    view.texture.id, original, view.texture.uv, Color32::WHITE,
                );
            }
        } else if let Some(b) = &view.beautify {
            painter.image(b.texture.id, canvas_rect, b.texture.uv, Color32::WHITE);
        } else {
            painter.image(view.texture.id, image_rect, view.texture.uv, Color32::WHITE);
        }
    }
    if view.preferred_rect.is_some() {
        // 浮动编辑态与框选态共用同一套选区外观：绿色虚线 + 圆手柄 + 尺寸标签。
        // 拖动选区时这套外观跟虚线框走，不跟停在原地的截图走。
        // 全屏时边框内缩 1.5px，否则会被屏幕边裁掉（D19）。
        let frame_visual = if selection_frame.width() >= full.width() - 3.0
            && selection_frame.height() >= full.height() - 3.0
        {
            selection_frame.shrink(1.5)
        } else {
            selection_frame
        };
        crate::widgets::paint_selection_border(&painter, frame_visual);
        if view.frame_editable {
            crate::widgets::paint_selection_handles(&painter, frame_visual);
        }
        let live_size = frame_preview_geo
            .as_ref()
            .map(|(p, _, _)| {
                (
                    p.new_selection.w.round() as u32,
                    p.new_selection.h.round() as u32,
                )
            })
            .unwrap_or(view.image_size);
        let text = format!("{} × {}", live_size.0, live_size.1);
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

    let map = crate::map::ImageMap::new(image_rect.min, spx);
    let to_screen = |p: Pt| map.to_screen(p);

    // ---------- 草稿标注 ----------
    // 放大镜的实时镜片采样这张画布纹理；其余标注忽略它。
    let canvas = view.capture_drag.is_none().then_some(view.texture);
    let content_clip = match &frame_preview_geo {
        Some((_, _, live_frame)) => image_rect.intersect(*live_frame).intersect(full),
        None => image_rect,
    };
    let annotation_painter = painter.with_clip_rect(content_clip);
    // 聚光灯单独合成：所有洞共用一张暗化层，避免多个聚光灯 alpha 叠加成全黑。
    let mut spotlights: Vec<&padada_core::Annotation> = view
        .pending
        .iter()
        .copied()
        .filter(|a| matches!(a.kind, AnnotationKind::Spotlight))
        .collect();
    if let Some(a) = view
        .drafting
        .filter(|draft| !view.pending.iter().any(|pending| pending.id == draft.id))
    {
        if matches!(a.kind, AnnotationKind::Spotlight) {
            spotlights.push(a);
        }
    }
    paint_spotlights(&annotation_painter, &spotlights, &to_screen, image_rect, canvas);
    for a in view.pending {
        if view.text_editing == Some(a.id) || matches!(a.kind, AnnotationKind::Spotlight) {
            continue;
        }
        paint_annotation(&annotation_painter, a, &to_screen, spx, view.color, view.lang, image_rect, canvas);
    }
    if let Some(a) = view
        .drafting
        .filter(|draft| !view.pending.iter().any(|pending| pending.id == draft.id))
    {
        if view.text_editing != Some(a.id) && !matches!(a.kind, AnnotationKind::Spotlight) {
            paint_annotation(&painter, a, &to_screen, spx, view.color, view.lang, image_rect, canvas);
        }
    }

    // ---------- 店铺水印预览 ----------
    if let Some(wm) = view.watermark.as_ref() {
        paint_watermark(
            &annotation_painter,
            wm,
            image_rect,
            spx,
            view.image_size,
        );
    }

    // ---------- 对齐参考线 ----------
    // `distance` 是图片像素；乘 `spx` 折成逻辑点后再比阈值，
    // 这样缩放画布不会改变"贴到多近才显示"。
    if let Some(guides) = &view.guides {
        use crate::layout::editor::{GUIDE_DISTANCE, GUIDE_WIDTH};
        for line in guides
            .iter()
            .filter(|line| line.distance * spx <= GUIDE_DISTANCE)
        {
            annotation_painter.line_segment(
                line.ends.map(to_screen),
                Stroke::new(GUIDE_WIDTH, theme::accent()),
            );
        }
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
    // padada 的工具栏就是设置页里配置的那一份（默认主 18 / 侧 6）。
    // 顺序、显隐都跟设置一致；未实现的工具置灰（铁律：能力缺失降级）。
    //
    // 换行规则（人体工程学）：单行放不下时**保持工具顺序**换到第二行，
    // 行内居中；不滚动、不缩小图标（Fitts 定律：按钮尺寸与可预测位置
    // 比"少占地方"重要）。正常屏幕一行即可，窄屏才会看到两行。
    let primary: Vec<ToolbarItem> = view
        .toolbar
        .primary
        .iter()
        .copied()
        .filter(|item| item_supported(*item))
        .collect();
    let primary = &primary;
    let n = primary.len();
    let margin = crate::layout::editor::SCREEN_MARGIN;
    let max_w = (full.width() - margin * 2.0).max(TILE + PAD * 2.0);
    let (per_row, rows) = toolbar_rows(n, max_w);
    let group_count = primary
        .iter()
        .skip(1)
        .zip(primary.iter())
        .filter(|(a, b)| tool_group(**a) != tool_group(**b))
        .count();
    let bar_w = PAD * 2.0
        + n as f32 * TILE
        + n.saturating_sub(1) as f32 * GAP
        + group_count as f32 * GROUP_GAP
        + 24.0; // 主条末端「⋯ 设置」入口
    let bar_h = PAD * 2.0 + rows as f32 * TILE + rows.saturating_sub(1) as f32 * ROW_GAP;

    // 样式条的内容由当前工具决定：宽度先在这里算出，位置与其余三条一起排。
    let effective_tool = if view.hand_tool {
        Tool::Select
    } else if view.tool == Tool::Select {
        view.selected_tool.unwrap_or(Tool::Select)
    } else {
        view.tool
    };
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
    } else if effective_tool.is_mosaic_family() {
        // 三个一键预设 + 粒度滑块 + 数值；凭证模式再追加两枚胶囊。
        MOSAIC_PRESET_BLOCK
            + 6.0
            + 84.0
            + 56.0
            + PAD * 2.0
            + if view.credential_mode {
                CRED_MASK_W + 8.0 + CRED_WM_W + 12.0
            } else {
                0.0
            }
    } else {
        9.0 * 26.0 + 132.0 + PAD * 2.0 + 12.0 + extra as f32 * 30.0
    };
    // 调色盘尺寸（展开时才有）：位置同样交给浮动条布局统一避让。
    let palette_size = if view.color_panel && !emoji_mode && !effective_tool.is_mosaic_family() {
        let cols = 8usize;
        let cell = 24.0;
        let gap = 2.0;
        let palette_rows = theme::PALETTE.len().div_ceil(cols);
        Some(vec2(
            cols as f32 * (cell + gap) + gap,
            palette_rows as f32 * (cell + gap) + gap,
        ))
    } else {
        None
    };

    // 与选区锚定的四条（工具栏/动作栏/竖栏/样式条）一起排：
    // 横竖屏切换后选区会变成窄高，各条单独贴边必然互相压住，必须统一避让。
    // 美化时浮动条围着整张输出卡片排，不压进背景/投影区域；
    // 绿框与手柄仍贴着内层截图，和输入命中保持同一套几何。
    let anchor = if view.beautify.is_some() && frame_preview_geo.is_none() {
        canvas_rect
    } else {
        selection_frame
    };
    let bars = layout_bars(
        full,
        anchor,
        &BarSizes {
            toolbar: vec2(bar_w, bar_h),
            style: style_visible(effective_tool).then_some(vec2(style_w, style_h)),
            action: action_bar_size(full, view.toolbar.side.len()),
            // 左侧两键竖栏已删除，选择并入主条首位。
            side: egui::Vec2::ZERO,
            palette: palette_size,
        },
    );
    let bar = bars.toolbar;
    let placed_above = bar.max.y <= anchor.min.y + 0.5;
    toolbar_rect = Some(bar);

    widgets::paint_elevation(&painter, bar, 12, widgets::Elevation::Float);
    painter.rect_filled(bar, cr(12), theme::toolbar_bg());
    painter.rect_stroke(bar, cr(12), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);

    // 主条末端「⋯」：右键菜单入口的可见替代（设置）。
    let more = ERect::from_min_size(
        pos2(bar.max.x - PAD - 18.0, bar.center().y - 9.0),
        vec2(18.0, 18.0),
    );
    let more_resp = ui
        .interact(more, Id::unique("toolbar-more-settings"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tr(view.lang, "设置", "Settings"));
    if more_resp.hovered() {
        painter.rect_filled(more, cr(5), theme::tile_hover());
    }
    widgets::text_ink_centered(
        &painter,
        more,
        "⋯",
        FontId::proportional(14.0),
        theme::text_secondary(),
        more.width(),
    );
    if more_resp.clicked() {
        actions.push(EditorAction::OpenSettings);
    }

    let mut hand_button = None;
    // ---------- 主工具栏（用户配置的 primary 列表） ----------
    for (idx, item) in primary.iter().enumerate() {
        let row = idx / per_row;
        let col = idx % per_row;
        let row_len = (n - row * per_row).min(per_row);
        let row_start = row * per_row;
        let row_transitions = primary[row_start + 1..row_start + row_len]
            .iter()
            .zip(primary[row_start..row_start + row_len - 1].iter())
            .filter(|(a, b)| tool_group(**a) != tool_group(**b))
            .count();
        let row_w = row_len as f32 * TILE
            + row_len.saturating_sub(1) as f32 * GAP
            + row_transitions as f32 * GROUP_GAP;
        // 行在「bar 减去末端 ⋯ 入口」的区域里居中，避免 ⋯ 与最后一格重叠。
        let row_area_center = bar.min.x + (bar.width() - 24.0) / 2.0;
        let row_x = row_area_center - row_w / 2.0;
        // 工具栏翻到选区上方时，第一行仍贴选区（在 bar 底边），后续行向上叠。
        let row_y = if placed_above {
            bar.max.y - PAD - TILE - row as f32 * (TILE + ROW_GAP)
        } else {
            bar.min.y + PAD + row as f32 * (TILE + ROW_GAP)
        };
        let extra_before = primary[row_start + 1..=idx]
            .iter()
            .zip(primary[row_start..idx].iter())
            .filter(|(a, b)| tool_group(**a) != tool_group(**b))
            .count() as f32
            * GROUP_GAP;
        let rect = ERect::from_min_size(
            pos2(row_x + col as f32 * (TILE + GAP) + extra_before, row_y),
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
        // 主条 4 组：选择 / 形状 / 绘制 / 内容+历史；只在同组断点画细分隔线。
        if let Some(next) = primary.get(idx + 1) {
            if tool_group(*item) != tool_group(*next) && (idx + 1) % per_row != 0 {
                let x = rect.right() + GAP / 2.0 + GROUP_GAP / 2.0;
                painter.line_segment(
                    [pos2(x, rect.center().y - 9.0), pos2(x, rect.center().y + 9.0)],
                    Stroke::new(1.0, theme::text_secondary().gamma_multiply(0.7)),
                );
            }
        }
    }

    // ---------- 样式条 ----------
    // 选中标注时也显示样式条：用标注对应的工具决定填充/字号/圆角等控件。
    if let Some(style_bar) = bars.style {
        widgets::paint_elevation(&painter, style_bar, 12, widgets::Elevation::Float);
        painter.rect_filled(style_bar, cr(12), theme::toolbar_bg());
        painter.rect_stroke(style_bar, cr(12), Stroke::new(1.0, theme::toolbar_border()), egui::StrokeKind::Inside);

        // 展开的调色盘：位置由浮动条布局统一避让（不许压住任何一条）。
        if let Some(panel) = bars.palette {
            color_panel_opt = Some(panel);
            let cols = 8usize;
            let cell = 24.0;
            let gap = 2.0;
            widgets::paint_elevation(&painter, panel, 14, widgets::Elevation::Float);
            painter.rect_filled(panel, cr(14), theme::toolbar_bg());
            painter.rect_stroke(
                panel,
                cr(14),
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
            // 马赛克/模糊只需要粒度：颜色、调色盘、线宽都不适用。
            let mosaic_family = effective_tool.is_mosaic_family();
            if !mosaic_family {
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
            } // !mosaic_family

            // 马赛克/模糊的一键预设：小 / 中 / 大，点一下立即应用到新标注与当前选中。
            if mosaic_family {
                let mut px = sx;
                for (i, preset) in padada_core::annotation::MOSAIC_BLOCK_PRESETS
                    .iter()
                    .copied()
                    .enumerate()
                {
                    let rect = ERect::from_min_size(pos2(px, sy), vec2(PRESET_W, 20.0));
                    let resp = ui.interact(rect, Id::unique(("mosaic-preset", i)), Sense::click());
                    let active = (view.block - preset).abs() < 0.5;
                    if active {
                        painter.rect_filled(rect, cr(5), theme::select_blue());
                    } else if resp.hovered() {
                        painter.rect_filled(rect, cr(5), theme::tile_hover());
                    }
                    let label = match i {
                        0 => tr(view.lang, "小", "S"),
                        1 => tr(view.lang, "中", "M"),
                        _ => tr(view.lang, "大", "L"),
                    };
                    crate::widgets::text_ink_centered(
                        &painter,
                        rect,
                        label,
                        FontId::proportional(11.0),
                        if active { Color32::WHITE } else { theme::text() },
                        PRESET_W,
                    );
                    if resp.clicked() {
                        actions.push(EditorAction::Block(preset));
                    }
                    px += PRESET_W + PRESET_GAP;
                }
                sx = px + 6.0;
            }

            // 凭证模式：两枚 32pt 胶囊（自动打码 / 凭证水印），贴样式条右端。
            if mosaic_family && view.credential_mode {
                let h = 32.0;
                let y = style_bar.center().y - h / 2.0;
                let wm_rect = ERect::from_min_size(
                    pos2(style_bar.max.x - PAD - CRED_WM_W, y),
                    vec2(CRED_WM_W, h),
                );
                let mask_rect = ERect::from_min_size(
                    pos2(wm_rect.min.x - 8.0 - CRED_MASK_W, y),
                    vec2(CRED_MASK_W, h),
                );
                let mask_resp =
                    ui.interact(mask_rect, Id::unique("auto-mask"), Sense::click());
                painter.rect_filled(
                    mask_rect,
                    cr(8),
                    if mask_resp.hovered() {
                        theme::tile_hover()
                    } else {
                        theme::control_bg()
                    },
                );
                painter.rect_stroke(
                    mask_rect,
                    cr(8),
                    Stroke::new(1.0, theme::border_card()),
                    egui::StrokeKind::Inside,
                );
                crate::widgets::text_ink_centered(
                    &painter,
                    mask_rect,
                    tr(view.lang, "✦ 自动打码敏感项", "✦ Auto-mask"),
                    FontId::proportional(11.0),
                    theme::text(),
                    CRED_MASK_W - 8.0,
                );
                if mask_resp.clicked() {
                    actions.push(EditorAction::AutoMask);
                }

                let wm_resp = ui.interact(wm_rect, Id::unique("credential-watermark"), Sense::click());
                if view.credential_watermark {
                    painter.rect_filled(wm_rect, cr(8), theme::select_blue());
                } else {
                    painter.rect_filled(
                        wm_rect,
                        cr(8),
                        if wm_resp.hovered() {
                            theme::tile_hover()
                        } else {
                            theme::control_bg()
                        },
                    );
                    painter.rect_stroke(
                        wm_rect,
                        cr(8),
                        Stroke::new(1.0, theme::border_card()),
                        egui::StrokeKind::Inside,
                    );
                }
                crate::widgets::text_ink_centered(
                    &painter,
                    wm_rect,
                    tr(view.lang, "✓ 凭证水印", "✓ Watermark"),
                    FontId::proportional(11.0),
                    if view.credential_watermark {
                        Color32::WHITE
                    } else {
                        theme::text()
                    },
                    CRED_WM_W - 6.0,
                );
                if wm_resp.clicked() {
                    actions.push(EditorAction::ToggleCredentialWatermark);
                }
            }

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
                widgets::text_ink_left(
                    &painter,
                    ERect::from_min_size(
                        pos2(sx + 92.0, style_bar.center().y - 8.0),
                        vec2(40.0, 16.0),
                    ),
                    &format!("{:.0}", view.font_size),
                    FontId::proportional(11.0),
                    theme::text_secondary(),
                    f32::INFINITY,
                );
            } else if effective_tool.is_mosaic_family() {
                let val = slider_value(ui, slider_rect, view.block, padada_core::annotation::MOSAIC_BLOCK_MIN, padada_core::annotation::MOSAIC_BLOCK_MAX, Id::unique("mosaic-block"));
                if (val - view.block).abs() > 0.01 {
                    actions.push(EditorAction::Block(val));
                }
                widgets::text_ink_left(
                    &painter,
                    ERect::from_min_size(
                        pos2(sx + 92.0, style_bar.center().y - 8.0),
                        vec2(48.0, 16.0),
                    ),
                    &format!("{:.0}", view.block),
                    FontId::proportional(11.0),
                    theme::text_secondary(),
                    f32::INFINITY,
                );
            } else if effective_tool == Tool::Magnifier {
                let val = slider_value(ui, slider_rect, view.magnifier_zoom, 1.5, 8.0, Id::unique("magnifier-zoom"));
                if (val - view.magnifier_zoom).abs() > 0.01 {
                    actions.push(EditorAction::MagnifierZoom(val));
                }
                widgets::text_ink_left(
                    &painter,
                    ERect::from_min_size(
                        pos2(sx + 92.0, style_bar.center().y - 8.0),
                        vec2(48.0, 16.0),
                    ),
                    &format!("{:.1}×", view.magnifier_zoom),
                    FontId::proportional(11.0),
                    theme::text_secondary(),
                    f32::INFINITY,
                );
                // 环宽独立于线宽滑块，单独给放大镜。
                let ring_rect = ERect::from_min_size(
                    pos2(sx + 132.0, style_bar.center().y - 2.0),
                    vec2(64.0, 4.0),
                );
                let w = slider_value(ui, ring_rect, view.width, 1.0, 16.0, Id::unique("magnifier-ring"));
                if (w - view.width).abs() > 0.01 {
                    actions.push(EditorAction::Width(w));
                }
                painter.circle_stroke(
                    pos2(sx + 210.0, style_bar.center().y),
                    6.0,
                    Stroke::new(view.width.max(1.0), view.color),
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
    let action_bar = paint_action_bar(ui, &painter, view, bars.action, &mut actions);

    // ---------- 底部快捷键提示 ----------
    let hint = view
        .scale_hint
        .as_deref()
        .unwrap_or_else(|| {
            tr(
                view.lang,
                "Ctrl+滚轮 缩放 · Space 拖动 · Enter 复制 · Ctrl+S 保存 · Esc 取消",
                "Ctrl+wheel zoom · Space pan · Enter copy · Ctrl+S save · Esc cancel",
            )
        });
    let galley = painter.layout_no_wrap(
        hint.to_string(),
        FontId::proportional(11.0),
        Color32::WHITE,
    );
    // 半透明深色胶囊底衬，离任务栏留出空间。
    let chip_pad = vec2(14.0, 8.0);
    let chip_size = galley.size() + chip_pad * 2.0;
    let hint_x = full.center().x - chip_size.x / 2.0;
    let hint_h = chip_size.y;
    // 避让对象 = 工具栏 + 其余所有已落位的条（动作栏可能已被挪到页面上方）。
    let blockers: Vec<ERect> = std::iter::once(bar).chain(bars.others()).collect();
    let mut hint_y = full.max.y - 56.0 - chip_size.y;
    // 逐个避让：抬到工具栏上方后可能又压到样式条，必须重新检查，
    // 直到不再和任何遮挡物相交（最多几层）。
    for _ in 0..4 {
        let rect = ERect::from_min_size(pos2(hint_x, hint_y), chip_size);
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
        let chip = ERect::from_min_size(pos2(hint_x, hint_y), chip_size);
        painter.rect_filled(chip, cr(9), Color32::from_black_alpha(185));
        painter.rect_stroke(
            chip,
            cr(9),
            Stroke::new(1.0, Color32::from_white_alpha(28)),
            egui::StrokeKind::Inside,
        );
        painter.galley(chip.min + chip_pad, galley, Color32::WHITE);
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

    // 统一光标：画布内十字/移动/手形；工具栏等控件保留各自指针。
    if let Some(p) = ui.input(|i| i.pointer.hover_pos()) {
        let over_controls = bar.contains(p)
            || bars.action.is_some_and(|r| r.contains(p))
            || bars.style.is_some_and(|r| r.contains(p))
            || bars.palette.is_some_and(|r| r.contains(p));
        if !over_controls && image_rect.contains(p) {
            let cursor = if view.hand_tool {
                if ui.input(|i| i.pointer.primary_down()) {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                }
            } else if view.tool == Tool::Select && view.hover_bounds.is_some() {
                egui::CursorIcon::Move
            } else {
                egui::CursorIcon::Crosshair
            };
            ui.ctx().set_cursor_icon(cursor);
        }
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


fn style_visible(tool: Tool) -> bool {
    !matches!(tool, Tool::Select | Tool::Eraser | Tool::Spotlight | Tool::Crop)
}

/// 主条分组：0 选择、1 形状、2 绘制、3 内容与历史。
fn tool_group(item: ToolbarItem) -> u8 {
    use ToolbarItem::*;
    match item {
        Select | MoveSelection => 0,
        Rectangle | Ellipse | Line | Arrow => 1,
        Blur | Pen | Marker | Spotlight | Mosaic | Eraser => 2,
        _ => 3,
    }
}

/// 水印预览：几何与导出共用 `core::watermark::overlay_origin`，字号/图片缩放也共用
/// `scaled_overlay_size`。这里只把「图片像素」换成屏幕点。
fn paint_watermark(
    painter: &egui::Painter,
    wm: &super::WatermarkPreview<'_>,
    image_rect: ERect,
    spx: f32,
    image_size: (u32, u32),
) {
    let base = (image_size.0, image_size.1);
    let draw_image = wm.image.map(|(tex, size)| {
        (
            tex,
            padada_core::watermark::scaled_overlay_size(base, size),
        )
    });
    let overlay = match draw_image {
        Some((_, size)) => size,
        None if !wm.text.trim().is_empty() => (
            wm.text_size.0.ceil().max(1.0) as u32,
            wm.text_size.1.ceil().max(1.0) as u32,
        ),
        None => return,
    };
    let (ox, oy) = padada_core::watermark::overlay_origin(base, overlay, wm.position, wm.margin);
    let rect = ERect::from_min_size(
        pos2(
            image_rect.min.x + ox as f32 * spx,
            image_rect.min.y + oy as f32 * spx,
        ),
        vec2(overlay.0 as f32 * spx, overlay.1 as f32 * spx),
    );
    let alpha = (wm.opacity.min(100) as f32 * 2.55).round() as u8;
    if let Some((tex, _)) = draw_image {
        painter.image(
            tex,
            rect,
            ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
        );
    } else {
        crate::widgets::text_ink_left(
            painter,
            rect,
            wm.text,
            FontId::proportional((wm.font_size * spx).max(4.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            f32::INFINITY,
        );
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

/// 动作竖栏的尺寸：侧栏过高（用户把很多工具拖进来）时压缩槽高，保证整条可见。
fn action_bar_size(full: ERect, count: usize) -> Option<Vec2> {
    use crate::layout::editor as L;
    if count == 0 {
        return None;
    }
    let slot = L::ACTION_SLOT
        .min((full.height() - 16.0 - L::ACTION_PAD * 2.0) / count as f32)
        .max(8.0);
    Some(vec2(
        L::ACTION_W,
        L::ACTION_PAD * 2.0 + count as f32 * slot,
    ))
}

/// 右侧动作竖栏：渲染用户配置的 side 列表（默认 7 项，与 padada 一致）。
///
/// 未实现的动作置灰（铁律五·4：能力缺失降级，不报错）；
/// 位置由 `layout_bars` 算好（底沿锚在选区底上方、与其余浮动条互相避让）。
fn paint_action_bar(
    ui: &mut Ui,
    painter: &egui::Painter,
    view: &EditorView,
    rect: Option<ERect>,
    actions: &mut Vec<EditorAction>,
) -> Option<ERect> {
    use crate::layout::editor as L;

    let side = &view.toolbar.side;
    let bar = rect?;
    let slot = (bar.height() - L::ACTION_PAD * 2.0) / side.len() as f32;
    widgets::paint_elevation(&painter, bar, 12, widgets::Elevation::Float);
    painter.rect_filled(bar, cr(12), theme::toolbar_bg());
    painter.rect_stroke(
        bar,
        cr(12),
        Stroke::new(1.0, theme::toolbar_border()),
        egui::StrokeKind::Inside,
    );

    let disabled_color = theme::text_dim().gamma_multiply(0.55);

    for (i, item) in side.iter().enumerate() {
        let cy = bar.min.y + L::ACTION_PAD + slot * (i as f32 + 0.5);
        // 热区与图标分两套几何：图标按槽位居中（视觉不变），热区铺满整栏，
        // 见 action_hit_rect。最后一项就是「确认」（✓），热区一直铺到栏底。
        let hit = action_hit_rect(bar, slot, i, side.len());
        let resp = ui.interact(hit, Id::unique(("action-bar", i)), Sense::click());
        let enabled = item_enabled(*item, view);
        if enabled && resp.hovered() {
            painter.rect_filled(hit.shrink2(vec2(1.0, 0.0)), cr(8), theme::tile_hover());
        }
        let color = if !enabled {
            disabled_color
        } else {
            match item.tint_role() {
                padada_core::toolbar::IconRole::Danger => theme::traffic_close(),
                padada_core::toolbar::IconRole::Accent => theme::capture_accent(),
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

/// 动作竖栏里第 index 项的**热区**（视觉仍按槽位画，不改外观）。
///
/// 真机（padada）的动作格是 38pt 的方块，图标只有 17pt。按 Fitts 定律那等于要
/// 瞄准，Windows 上鼠标擦边就点不中。这里把热区与视觉解耦：
/// - 横向铺满整条竖栏（40pt），不再留 1pt 死边；
/// - 纵向铺满整槽，首项与末项**吃掉竖栏的上下内边距**（各多 10pt）。
///   末项是确认键（✓），于是它一直铺到栏底，鼠标压在栏底也能点到；
/// - 项与项之间严丝合缝、不重叠（相邻项共用边界），由单测钉死。
fn action_hit_rect(bar: ERect, slot: f32, index: usize, count: usize) -> ERect {
    use crate::layout::editor as L;
    let top = bar.min.y + L::ACTION_PAD + slot * index as f32;
    let bottom = top + slot;
    let y0 = if index == 0 { bar.min.y } else { top };
    let y1 = if index + 1 == count { bar.max.y } else { bottom };
    ERect::from_min_max(pos2(bar.min.x, y0), pos2(bar.max.x, y1))
}

/// ToolbarItem → 标注工具；尚未实现的返回 None（图标置灰）。
fn tool_for_item(item: ToolbarItem) -> Option<Tool> {
    use ToolbarItem::*;
    Some(match item {
        Select => Tool::Select,
        Rectangle => Tool::Rect,
        Ellipse => Tool::Ellipse,
        Line => Tool::Line,
        Arrow => Tool::Arrow,
        Pen => Tool::Pen,
        Marker => Tool::Highlighter,
        Mosaic => Tool::Mosaic,
        Blur => Tool::Blur,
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
        Select
            | Rectangle
            | Ellipse
            | Line
            | Arrow
            | Pen
            | Marker
            | Mosaic
            | Blur
            | Spotlight
            | Eraser
            | Numbered
            | Text
            | Crop
            | InsertImage
            | Magnifier
            | Emoji
            | Ocr
            | ScreenshotTranslate
            | Beautify
            | Upload
            | Record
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
    let shortcut = effective_shortcut(item, view.shortcuts)
        .map(|t| t.label_compact(view.lang, view.mac));
    let with_shortcut = |text: String| match &shortcut {
        Some(key) if !key.is_empty() => format!("{text}  {key}"),
        _ => text,
    };
    if item == ToolbarItem::MoveSelection {
        return with_shortcut(tr(view.lang, "手形移动 · Space", "Hand tool · Space").into());
    }
    if enabled {
        with_shortcut(item.title(view.lang).to_string())
    } else {
        match item {
            ToolbarItem::Undo => with_shortcut(tr(view.lang, "没有可撤销的操作", "Nothing to undo").into()),
            ToolbarItem::Redo => with_shortcut(tr(view.lang, "没有可重做的操作", "Nothing to redo").into()),
            _ => format!(
                "{} {}",
                item.title(view.lang),
                tr(view.lang, "（暂未支持）", "(not yet supported)")
            ),
        }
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
        widgets::paint_vertical_gradient(painter, rect, theme::nav_active_top(), theme::nav_active_bottom());
        widgets::paint_corner_arcs(painter, rect, 8.0, theme::toolbar_bg());
    } else if hovered {
        painter.rect_filled(rect, cr(8), theme::tile_hover());
    }
    let color = if !enabled {
        theme::text_dim().gamma_multiply(0.45)
    } else if active {
        theme::text_on_accent()
    } else {
        theme::text()
    };
    let icon_rect = ERect::from_center_size(rect.center(), vec2(TOOL_ICON, TOOL_ICON));
    let cut_bg = if active { theme::accent() } else { theme::toolbar_bg() };
    crate::tool_icons::paint(painter, icon_rect, item, color, cut_bg);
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
    // CapCap 圆形色珠：主色圆 + 左上高光，选中蓝环。
    let r = rect.width() * 0.42;
    painter.circle_filled(rect.center(), r, color);
    painter.circle_filled(
        rect.center() - vec2(r * 0.28, r * 0.28),
        r * 0.42,
        Color32::from_white_alpha(46),
    );
    if selected {
        painter.circle_stroke(rect.center(), rect.width() * 0.53, Stroke::new(2.0, theme::accent()));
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
    fn default_main_toolbar_fits_720pt_in_four_groups() {
        let layout = padada_core::toolbar::ToolbarLayout::default_layout();
        let n = layout.primary.len();
        let groups = layout
            .primary
            .windows(2)
            .filter(|w| tool_group(w[0]) != tool_group(w[1]))
            .count();
        // 与 show() 的 bar_w 同一公式：18 格 + 17 间隙 + 组间隙 + 末端 ⋯ 24。
        let w = PAD * 2.0
            + n as f32 * TILE
            + n.saturating_sub(1) as f32 * GAP
            + groups as f32 * GROUP_GAP
            + 24.0;
        assert!(w <= 720.0, "默认主条真实宽度 {w}pt 应 ≤720pt");
        assert_eq!(n, 18);
        assert_eq!(groups + 1, 4);
    }

    #[test]
    fn toolbar_fits_in_one_row_on_wide_screens() {
        // 34pt 格 + 2pt 间隙：默认 18 个工具一行，加上组分隔与 ⋯ 仍 ≤720pt。
        assert_eq!(toolbar_rows(18, 720.0), (18, 1));
        assert_eq!(toolbar_rows(23, 1520.0), (23, 1));
        assert_eq!(toolbar_rows(0, 800.0), (1, 1));
    }

    #[test]
    fn toolbar_wraps_preserving_order_when_narrow() {
        // 800pt：k = floor((800 − 12 + 4) / 36) = 22 → 两行（22 + 1）。
        assert_eq!(toolbar_rows(23, 800.0), (22, 2));
        // 600pt：k = floor(592 / 36) = 16 → 两行（16 + 7）。
        assert_eq!(toolbar_rows(23, 600.0), (16, 2));
        // 300pt：k = floor(292 / 36) = 8 → 三行（8 + 8 + 7）。
        assert_eq!(toolbar_rows(23, 300.0), (8, 3));
        // 极窄也要至少每行 1 个，不许除零。
        assert_eq!(toolbar_rows(23, 10.0), (1, 23));
    }

    /// 动作竖栏的热区：铺满整栏、首尾吃掉内边距、项与项之间不重叠也不留缝。
    ///
    /// 期望值全部由几何推导（栏高 = PAD×2 + 槽×个数），不是从实现里抄常量。
    #[test]
    fn action_hit_rects_tile_the_bar_and_the_confirm_reaches_the_bottom() {
        let pad = crate::layout::editor::ACTION_PAD;
        let count = 7;
        let slot = 38.0_f32;
        let bar = ERect::from_min_size(
            pos2(100.0, 200.0),
            vec2(crate::layout::editor::ACTION_W, pad * 2.0 + slot * count as f32),
        );
        let bands: Vec<ERect> = (0..count).map(|i| action_hit_rect(bar, slot, i, count)).collect();

        // 1) 横向铺满整栏（不再比视觉矩形窄 1pt）。
        for b in &bands {
            assert_eq!(b.min.x, bar.min.x);
            assert_eq!(b.max.x, bar.max.x);
        }
        // 2) 首尾吃掉上下内边距：上沿贴栏顶，确认键贴栏底。
        assert!((bands[0].min.y - bar.min.y).abs() < 0.01);
        assert!((bands[count - 1].max.y - bar.max.y).abs() < 0.01);
        // 3) 相邻项共用边界：不留缝，也不重叠（重叠会让命中跑到邻居身上）。
        for pair in bands.windows(2) {
            assert!((pair[0].max.y - pair[1].min.y).abs() < 0.01);
        }
        // 4) 确认键（最后一项）比视觉槽多出 PAD 的高度，正好等于栏底内边距。
        assert!((bands[count - 1].height() - (slot + pad)).abs() < 0.01);
        assert!((bands[0].height() - (slot + pad)).abs() < 0.01);
        // 5) 中间项仍是整槽高，不许被首尾挤小。
        for b in &bands[1..count - 1] {
            assert!((b.height() - slot).abs() < 0.01);
        }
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
