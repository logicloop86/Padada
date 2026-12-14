//! 组件总览（仅调试）：`padada --settings --components` 打开。
//!
//! 目的只有一个：在 100% / 150% DPI 下把**所有替换过的控件与状态**排在一页里截图，
//! 任何圆角、描边、文字裁切、开关锯齿都能在并排对比里一眼看出。
//! 本模块不持有业务状态，也不进入正常页面导航。

use egui::{pos2, vec2, Align, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Ui};
use padada_core::i18n::tr;
use padada_core::Lang;

use crate::theme::{self, cr};
use crate::widgets;

fn heading(ui: &mut Ui, title: &str, sub: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    widgets::text_ink_left(
        ui.painter(),
        rect,
        title,
        theme::title_font(16.0),
        theme::text_primary(),
        f32::INFINITY,
    );
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    widgets::text_ink_left(
        ui.painter(),
        rect,
        sub,
        theme::text_sub(),
        theme::text_secondary(),
        f32::INFINITY,
    );
    ui.add_space(8.0);
}

fn state_header(ui: &mut Ui, labels: &[&str], w: f32) {
    ui.horizontal(|ui| {
        ui.add_space(96.0);
        for l in labels {
            let (r, _) = ui.allocate_exact_size(vec2(w, 16.0), Sense::hover());
            widgets::text_ink_centered(
                ui.painter(),
                r,
                l,
                theme::text_caption(),
                theme::text_muted(),
                r.width(),
            );
        }
    });
}

/// 页面主体。调用方负责给它一个带内边距、可滚动的 Ui。
///
/// `page = None` 显示连续长页；`Some(n)` 只显示第 n 页（截图用，每页都能装进 150% DPI 视口）。
pub fn show(ui: &mut Ui, lang: Lang, page: Option<usize>) {
    ui.spacing_mut().item_spacing = vec2(0.0, 18.0);
    if let Some(n) = page {
        heading(
            ui,
            &format!(
                "{} ({}/{})",
                tr(lang, "组件总览", "Component gallery"),
                n + 1,
                6
            ),
            tr(
                lang,
                "调试页：--components --gallery-page=N；100% / 150% DPI 下检查圆角、描边、状态与文字裁切",
                "Debug: --components --gallery-page=N; check radii, borders, states and clipping at 100% / 150% DPI",
            ),
        );
        match n {
            0 => {
                buttons(ui, lang);
                inputs(ui, lang);
            }
            1 => {
                dropdowns(ui, lang);
                toggles(ui, lang);
                selection(ui, lang);
            }
            2 => {
                sliders(ui, lang);
                segmented_section(ui, lang);
                tabs_section(ui, lang);
                scrollbar(ui, lang);
            }
            3 => {
                badges_and_keys(ui, lang);
                tooltip_toast(ui, lang);
                dialog(ui, lang);
            }
            4 => {
                dialog(ui, lang);
                rows(ui, lang);
            }
            _ => {
                menus(ui, lang);
            }
        }
        return;
    }
    heading(
        ui,
        tr(lang, "组件总览", "Component gallery"),
        tr(
            lang,
            "调试页：--components；100% / 150% DPI 下检查圆角、描边、状态与文字裁切",
            "Debug only: --components; check radii, borders, states and text clipping at 100% / 150% DPI",
        ),
    );

    buttons(ui, lang);
    inputs(ui, lang);
    dropdowns(ui, lang);
    toggles(ui, lang);
    selection(ui, lang);
    sliders(ui, lang);
    segmented_section(ui, lang);
    tabs_section(ui, lang);
    scrollbar(ui, lang);
    badges_and_keys(ui, lang);
    tooltip_toast(ui, lang);
    dialog(ui, lang);
    rows(ui, lang);
    menus(ui, lang);
}

fn buttons(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "按钮 Buttons", "Buttons"),
        tr(
            lang,
            "Primary / Secondary / Ghost / Danger × Normal / Hover / Active / Focus / Disabled",
            "Primary / Secondary / Ghost / Danger × states",
        ),
    );
    use widgets::{ButtonSize, ButtonState, ButtonVariant};
    let states = [
        ("Normal", ButtonState::Normal),
        ("Hover", ButtonState::Hover),
        ("Active", ButtonState::Active),
        ("Focus", ButtonState::Focus),
        ("Disabled", ButtonState::Disabled),
    ];
    let variants = [
        ("Primary", ButtonVariant::Primary),
        ("Secondary", ButtonVariant::Secondary),
        ("Ghost", ButtonVariant::Ghost),
        ("Danger", ButtonVariant::Danger),
    ];
    state_header(ui, &states.iter().map(|s| s.0).collect::<Vec<_>>(), 92.0);
    for (name, variant) in variants {
        ui.horizontal(|ui| {
            let (lr, _) = ui.allocate_exact_size(vec2(96.0, 32.0), Sense::hover());
            widgets::text_ink_left(
                ui.painter(),
                lr,
                name,
                theme::text_sub(),
                theme::text_secondary(),
                f32::INFINITY,
            );
            for (_, state) in states {
                let (rect, _) = ui.allocate_exact_size(vec2(92.0, 32.0), Sense::hover());
                let p = ui.painter();
                widgets::paint_button(
                    p,
                    rect.shrink2(vec2(7.0, 0.0)),
                    name,
                    variant,
                    ButtonSize::Md,
                    state,
                    state == ButtonState::Focus,
                );
            }
        });
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(96.0);
        if widgets::button(
            ui,
            tr(lang, "图标按钮 +", "Icon button +"),
            widgets::ButtonVariant::Secondary,
            widgets::ButtonSize::Md,
        )
        .clicked()
        {}
        if widgets::button(
            ui,
            tr(lang, "危险操作", "Danger"),
            widgets::ButtonVariant::Danger,
            widgets::ButtonSize::Md,
        )
        .clicked()
        {}
        // 图标按钮：32×32、16px 线性 +。
        let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        widgets::paint_button(
            ui.painter(),
            rect,
            "",
            widgets::ButtonVariant::Ghost,
            widgets::ButtonSize::Md,
            widgets::ButtonState::Normal,
            false,
        );
        let c = rect.center();
        let sk = Stroke::new(1.4, theme::text_secondary());
        ui.painter().line_segment([pos2(c.x - 5.0, c.y), pos2(c.x + 5.0, c.y)], sk);
        ui.painter().line_segment([pos2(c.x, c.y - 5.0), pos2(c.x, c.y + 5.0)], sk);
    });
}

fn inputs(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "输入框 Inputs", "Inputs"),
        tr(
            lang,
            "默认 / 悬停 / 聚焦 / 禁用 / 错误；搜索框与密码框同源",
            "Default / Hover / Focus / Disabled / Error; search and password share the frame",
        ),
    );
    use widgets::FieldState;
    let states = [
        ("Default", FieldState::Normal),
        ("Hover", FieldState::Hover),
        ("Focus", FieldState::Focus),
        ("Disabled", FieldState::Disabled),
        ("Error", FieldState::Error),
    ];
    state_header(ui, &states.iter().map(|s| s.0).collect::<Vec<_>>(), 160.0);
    ui.horizontal(|ui| {
        let (lr, _) = ui.allocate_exact_size(vec2(96.0, 32.0), Sense::hover());
        widgets::text_ink_left(
            ui.painter(),
            lr,
            tr(lang, "文本", "Text"),
            theme::text_sub(),
            theme::text_secondary(),
            f32::INFINITY,
        );
        for (_, state) in states {
            let (rect, _) = ui.allocate_exact_size(vec2(160.0, 32.0), Sense::hover());
            let p = ui.painter();
            let fg = widgets::paint_field_frame(p, rect, state);
            widgets::text_ink_left_ellipsis(
                p,
                Rect::from_min_max(pos2(rect.min.x + 10.0, rect.min.y), rect.max),
                "https://padada.app/x",
                theme::text_body(),
                fg,
                rect.width() - 20.0,
            );
        }
    });
    ui.horizontal(|ui| {
        let (lr, _) = ui.allocate_exact_size(vec2(96.0, 32.0), Sense::hover());
        widgets::text_ink_left(
            ui.painter(),
            lr,
            tr(lang, "密码", "Password"),
            theme::text_sub(),
            theme::text_secondary(),
            f32::INFINITY,
        );
        let (rect, _) = ui.allocate_exact_size(vec2(260.0, 32.0), Sense::hover());
        let p = ui.painter();
        let fg = widgets::paint_field_frame(p, rect, FieldState::Normal);
        widgets::text_ink_left(
            p,
            Rect::from_min_max(pos2(rect.min.x + 10.0, rect.min.y), rect.max),
            "••••••••••••",
            theme::text_body(),
            fg,
            f32::INFINITY,
        );
        // 眼睛图标沿用图床控件。
        widgets::paint_eye(p, pos2(rect.max.x - 16.0, rect.center().y), true);
    });
    ui.horizontal(|ui| {
        let (lr, _) = ui.allocate_exact_size(vec2(96.0, 32.0), Sense::hover());
        widgets::text_ink_left(
            ui.painter(),
            lr,
            tr(lang, "搜索", "Search"),
            theme::text_sub(),
            theme::text_secondary(),
            f32::INFINITY,
        );
        let (rect, _) = ui.allocate_exact_size(vec2(260.0, 32.0), Sense::hover());
        let id = egui::Id::unique("gallery-search-value");
        let mut q = ui
            .data(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| tr(lang, "截屏", "capture").to_owned());
        widgets::search_field_at(ui, "gallery-search", &mut q, rect, tr(lang, "搜索设置…", "Search settings…"), 0.0);
        ui.data_mut(|d| d.insert_temp(id, q));
    });
}

fn dropdowns(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "下拉菜单 Dropdown", "Dropdown"),
        tr(
            lang,
            "触发器默认 / 悬停 / 禁用；展开菜单选中行淡蓝底 + 蓝字 + 右侧 ✓",
            "Trigger states; expanded menu with selected row",
        ),
    );
    ui.horizontal(|ui| {
        let p = ui.painter().clone();
        for (text, bg, fg) in [
            (
                tr(lang, "简体中文", "English"),
                theme::bg_input(),
                theme::text_primary(),
            ),
            (
                tr(lang, "悬停", "Hover"),
                theme::control_hover(),
                theme::text_primary(),
            ),
            (
                tr(lang, "禁用", "Disabled"),
                theme::control_disabled(),
                theme::text_disabled(),
            ),
            (
                tr(lang, "Windows 本地 OCR（离线）", "Windows local OCR (offline)"),
                theme::bg_select(),
                theme::text_primary(),
            ),
        ] {
            let (rect, _) = ui.allocate_exact_size(vec2(160.0, 32.0), Sense::hover());
            widgets::paint_popup_face(
                &p,
                rect,
                text,
                bg,
                fg,
                fg,
                theme::border_input(),
                1.0,
            );
            ui.add_space(8.0);
        }
    });
    ui.add_space(6.0);
    let labels = vec![
        tr(lang, "紧凑", "Compact").to_owned(),
        tr(lang, "标准", "Standard").to_owned(),
        tr(lang, "宽松", "Comfortable").to_owned(),
    ];
    let h = labels.len() as f32 * widgets::MENU_ROW_H + 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(260.0, h), Sense::hover());
    widgets::paint_menu(ui.painter(), rect, &labels, Some(1), Some(2));
}

fn toggles(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "开关 Toggle", "Toggle"),
        tr(
            lang,
            "44×24 宽胶囊；关 / 开 / 悬停 / 聚焦 / 禁用（半像素对齐）",
            "44×26 wide capsule; off / on / hover / focus / disabled (pixel snapped)",
        ),
    );
    state_header(
        ui,
        &["Off", "On", "Hover", "Focus", "Disabled"],
        92.0,
    );
    ui.horizontal(|ui| {
        let (lr, _) = ui.allocate_exact_size(vec2(96.0, 26.0), Sense::hover());
        widgets::text_ink_left(
            ui.painter(),
            lr,
            tr(lang, "开关", "Switch"),
            theme::text_sub(),
            theme::text_secondary(),
            f32::INFINITY,
        );
        let cases = [
            (0.0, true, false, false),
            (1.0, true, false, false),
            (1.0, true, true, false),
            (0.0, true, false, true),
            (0.0, false, false, false),
        ];
        for (t, enabled, hovered, focused) in cases {
            let (slot, _) = ui.allocate_exact_size(vec2(92.0, 40.0), Sense::hover());
            let rect = Rect::from_center_size(slot.center(), vec2(44.0, 26.0));
            widgets::paint_toggle_ex(
                ui.painter(),
                rect,
                t,
                enabled,
                hovered,
                focused,
            );
        }
    });
}

fn selection(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "复选框 / 单选框", "Checkbox / Radio"),
        tr(
            lang,
            "未选 / 选中 / 悬停 / 聚焦 / 禁用",
            "Unchecked / checked / hover / focus / disabled",
        ),
    );
    ui.horizontal(|ui| {
        let (lr, _) = ui.allocate_exact_size(vec2(96.0, 24.0), Sense::hover());
        widgets::text_ink_left(
            ui.painter(),
            lr,
            tr(lang, "复选框", "Checkbox"),
            theme::text_sub(),
            theme::text_secondary(),
            f32::INFINITY,
        );
        for (checked, enabled, hovered, focused) in [
            (false, true, false, false),
            (true, true, false, false),
            (false, true, true, false),
            (false, true, false, true),
            (true, false, false, false),
        ] {
            let (slot, _) = ui.allocate_exact_size(vec2(48.0, 28.0), Sense::hover());
            let rect = Rect::from_center_size(slot.center(), vec2(18.0, 18.0));
            widgets::paint_checkbox(ui.painter(), rect, checked, enabled, hovered, focused);
        }
    });
    ui.horizontal(|ui| {
        let (lr, _) = ui.allocate_exact_size(vec2(96.0, 24.0), Sense::hover());
        widgets::text_ink_left(
            ui.painter(),
            lr,
            tr(lang, "单选框", "Radio"),
            theme::text_sub(),
            theme::text_secondary(),
            f32::INFINITY,
        );
        for (selected, enabled, hovered, focused) in [
            (false, true, false, false),
            (true, true, false, false),
            (false, true, true, false),
            (false, true, false, true),
            (true, false, false, false),
        ] {
            let (slot, _) = ui.allocate_exact_size(vec2(48.0, 28.0), Sense::hover());
            widgets::paint_radio(
                ui.painter(),
                slot.center(),
                9.0,
                selected,
                enabled,
                hovered,
                focused,
            );
        }
    });
    // 可交互版本（点击验收用）。
    let id = egui::Id::unique("gallery-check");
    let mut on = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
    let mut off = false;
    ui.horizontal(|ui| {
        widgets::checkbox_labeled(ui, tr(lang, "记住这个选项", "Remember this"), &mut on);
        ui.add_space(18.0);
        widgets::checkbox(ui, &mut off);
    });
    ui.data_mut(|d| d.insert_temp(id, on));
}

fn sliders(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "滑杆 Slider", "Slider"),
        tr(lang, "填充 / 刻度 / 数值", "Fill / ticks / value"),
    );
    let id = egui::Id::unique("gallery-slider");
    let mut v = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(42.0);
    let (rect, _) = ui.allocate_exact_size(vec2(420.0, 40.0), Sense::hover());
    let (_, changed) = crate::slider::show_in_opts(
        ui,
        "gallery-slider",
        rect.shrink2(vec2(0.0, 4.0)),
        &mut v,
        (0.0, 100.0),
        crate::slider::Options {
            filled: true,
            ticks: Some(crate::slider::Ticks::default_metrics()),
        },
    );
    if changed {
        ui.data_mut(|d| d.insert_temp(id, v));
    }
    widgets::text_ink_right(
        ui.painter(),
        Rect::from_min_size(pos2(rect.max.x - 80.0, rect.min.y - 20.0), vec2(80.0, 18.0)),
        &format!("{}", v as i64),
        theme::text_body(),
        theme::text_primary(),
        f32::INFINITY,
    );
}

fn segmented_section(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "标签页 / 分段控件", "Tabs / Segmented"),
        tr(lang, "槽底 + 内缩 2pt 蓝色滑块", "Slot + inset blue thumb"),
    );
    let labels = [
        tr(lang, "列表", "List"),
        tr(lang, "网格", "Grid"),
        tr(lang, "紧凑", "Compact"),
    ];
    let mut sel = ui
        .data(|d| d.get_temp::<usize>(egui::Id::unique("gallery-seg")))
        .unwrap_or(1);
    if let Some(next) = widgets::segmented(ui, "gallery-seg", &labels, sel) {
        sel = next;
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("gallery-seg"), sel));
    }
}

fn tabs_section(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "标签页 Tabs", "Tabs"),
        tr(
            lang,
            "36 行高、16 间距、底部 1px 通栏线 + 2px 蓝指示条",
            "36 row, 16 gap, 1px baseline + 2px blue indicator",
        ),
    );
    let labels = [
        tr(lang, "全部", "All"),
        tr(lang, "截图", "Images"),
        tr(lang, "云图床", "Cloud"),
        tr(lang, "文本", "Text"),
    ];
    let id = egui::Id::unique("gallery-tabs");
    let mut sel = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(1);
    if let Some(next) = widgets::tabs(ui, "gallery-tabs", &labels, sel) {
        sel = next;
        ui.data_mut(|d| d.insert_temp(id, sel));
    }
}

fn scrollbar(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "滚动条 Scrollbar", "Scrollbar"),
        tr(
            lang,
            "无灰轨道；滑块常显，悬停加粗 2pt",
            "No gray track; thumb always visible, +2pt on hover",
        ),
    );
    ui.horizontal(|ui| {
        for hot in [false, true] {
            let (slot, _) = ui.allocate_exact_size(vec2(40.0, 220.0), Sense::hover());
            let track = Rect::from_center_size(slot.center(), vec2(8.0, 200.0));
            widgets::paint_scrollbar_state(ui.painter(), track, 60.0, 620.0, 200.0, hot);
            ui.add_space(8.0);
        }
    });
}

fn tooltip_toast(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "提示 Tooltip / Toast", "Tooltip / Toast"),
        tr(
            lang,
            "单层轻白/轻石墨；语义图标与 12 圆角",
            "Single light surface; semantic icons, 12 radius",
        ),
    );
    let (rect, _) = ui.allocate_exact_size(vec2(240.0, 34.0), Sense::hover());
    let p = ui.painter();
    widgets::paint_elevation(p, rect, 8, widgets::Elevation::Low);
    p.rect_filled(rect, cr(8), theme::bg_popover());
    p.rect_stroke(
        rect,
        cr(8),
        Stroke::new(1.0, theme::border_popover()),
        StrokeKind::Inside,
    );
    widgets::text_ink_left(
        p,
        Rect::from_min_max(pos2(rect.min.x + 12.0, rect.min.y), rect.max),
        tr(lang, "双击 Ctrl 开始截图", "Double Ctrl to capture"),
        theme::text_sub(),
        theme::text_primary(),
        rect.width() - 16.0,
    );
    ui.add_space(8.0);
    for (level, text) in [
        (1, "已复制到剪贴板 / Copied"),
        (2, "请先框选区域 / Select an area"),
        (3, "保存失败 / Save failed"),
        (0, "拍嗒已在后台运行 / Running"),
    ] {
        let (rect, _) = ui.allocate_exact_size(vec2(420.0, 44.0), Sense::hover());
        toast_sample(ui.painter(), rect, level, text);
    }
    // 3 行长文本 Toast（84 高，超 3 行由运行时二分省略）。
    let (rect, _) = ui.allocate_exact_size(vec2(760.0, 84.0), Sense::hover());
    toast_sample(
        ui.painter(),
        rect,
        2,
        tr(
            lang,
            "请先框选录制区域，再开始录制；录制过程中按 Esc 可随时取消当前片段，已录制的部分仍会保留。",
            "Select a recording area before starting; press Esc to cancel the current clip, keeping what was recorded.",
        ),
    );
}

fn toast_sample(p: &egui::Painter, rect: Rect, level: u8, text: &str) {
    widgets::paint_elevation(p, rect, 12, widgets::Elevation::Low);
    p.rect_filled(rect, cr(12), theme::bg_popover());
    p.rect_stroke(
        rect,
        cr(12),
        Stroke::new(1.0, theme::border_popover()),
        StrokeKind::Inside,
    );
    let color = match level {
        1 => theme::success_fg(),
        2 => theme::warning_fg(),
        3 => theme::danger_fg(),
        _ => theme::accent(),
    };
    let c = pos2(rect.min.x + 24.0, rect.center().y);
    let st = Stroke::new(1.6, color);
    match level {
        1 => {
            p.line_segment([pos2(c.x - 6.0, c.y), pos2(c.x - 1.0, c.y + 5.0)], st);
            p.line_segment([pos2(c.x - 1.0, c.y + 5.0), pos2(c.x + 7.0, c.y - 5.0)], st);
        }
        3 => {
            p.line_segment([pos2(c.x - 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 5.0)], st);
            p.line_segment([pos2(c.x + 5.0, c.y - 5.0), pos2(c.x - 5.0, c.y + 5.0)], st);
        }
        2 => {
            p.add(egui::Shape::convex_polygon(
                vec![pos2(c.x, c.y - 7.0), pos2(c.x + 7.0, c.y + 6.0), pos2(c.x - 7.0, c.y + 6.0)],
                Color32::TRANSPARENT,
                st,
            ));
            p.line_segment([pos2(c.x, c.y - 1.0), pos2(c.x, c.y + 2.0)], st);
            p.circle_filled(pos2(c.x, c.y + 5.0), 1.0, color);
        }
        _ => {
            p.circle_stroke(c, 6.0, st);
            p.line_segment([pos2(c.x, c.y - 2.0), pos2(c.x, c.y + 2.0)], st);
            p.circle_filled(pos2(c.x, c.y + 5.0), 1.0, color);
        }
    }
    widgets::text_ink_left(
        p,
        Rect::from_min_max(pos2(rect.min.x + 44.0, rect.min.y), rect.max),
        text,
        theme::text_body(),
        theme::text_primary(),
        rect.width() - 60.0,
    );
}

fn badges_and_keys(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "徽章与键帽 Badges / Keycaps", "Badges / Keycaps"),
        tr(
            lang,
            "徽章 22px 五语义弱底；键帽 32px 细边等宽",
            "22px semantic badges; 32px keycaps",
        ),
    );
    ui.horizontal(|ui| {
        use widgets::BadgeTone;
        widgets::badge(ui, tr(lang, "默认中性", "Neutral"), BadgeTone::Neutral);
        ui.add_space(6.0);
        widgets::badge(ui, tr(lang, "当前默认", "Default"), BadgeTone::Success);
        ui.add_space(6.0);
        widgets::badge(ui, tr(lang, "待配置", "Pending"), BadgeTone::Warning);
        ui.add_space(6.0);
        widgets::badge(ui, tr(lang, "注册失败", "Failed"), BadgeTone::Danger);
        ui.add_space(6.0);
        widgets::badge(ui, tr(lang, "信息", "Info"), BadgeTone::Info);
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        widgets::key_capsule(ui, "Ctrl + Shift + 2", 150.0, false);
        ui.add_space(8.0);
        widgets::key_capsule(ui, tr(lang, "按下快捷键…", "Press keys…"), 130.0, true);
        ui.add_space(8.0);
        widgets::key_capsule(ui, "双击 Ctrl", 96.0, false);
    });
}

fn dialog(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "对话框 Dialog", "Dialog"),
        tr(
            lang,
            "单层白面 + 轻投影；右对齐 1 个次按钮 + 1 个蓝主按钮",
            "Single surface + soft shadow; secondary + primary CTA",
        ),
    );
    let (rect, _) = ui.allocate_exact_size(vec2(420.0, 210.0), Sense::hover());
    let p = ui.painter();
    widgets::paint_elevation(p, rect, 14, widgets::Elevation::Float);
    p.rect_filled(rect, cr(14), theme::bg_popover());
    p.rect_stroke(
        rect,
        cr(14),
        Stroke::new(1.0, theme::border_popover()),
        StrokeKind::Inside,
    );
    widgets::text_ink_left(
        p,
        Rect::from_min_max(pos2(rect.min.x + 22.0, rect.min.y + 18.0), pos2(rect.max.x - 22.0, rect.min.y + 46.0)),
        tr(lang, "发现新版本 v0.2.2", "Update v0.2.2 available"),
        theme::title_font(16.0),
        theme::text_primary(),
        f32::INFINITY,
    );
    for (i, line) in [
        tr(lang, "• 全面轻量化控件与深色统一界面", "• Lightweight controls, unified dark UI"),
        tr(lang, "• 组件总览与 100/150% DPI 校验", "• Component gallery, DPI checks"),
    ]
    .iter()
    .enumerate()
    {
        widgets::text_ink_left(
            p,
            Rect::from_min_max(
                pos2(rect.min.x + 22.0, rect.min.y + 64.0 + i as f32 * 22.0),
                pos2(rect.max.x - 22.0, rect.min.y + 84.0 + i as f32 * 22.0),
            ),
            line,
            theme::text_body(),
            theme::text_secondary(),
            f32::INFINITY,
        );
    }
    let bw = 92.0;
    let bh = 32.0;
    let primary = Rect::from_min_size(
        pos2(rect.max.x - 22.0 - bw, rect.max.y - 22.0 - bh),
        vec2(bw, bh),
    );
    let secondary = Rect::from_min_size(
        pos2(primary.min.x - 10.0 - bw, primary.min.y),
        vec2(bw, bh),
    );
    widgets::paint_button(
        p,
        secondary,
        tr(lang, "稍后", "Later"),
        widgets::ButtonVariant::Secondary,
        widgets::ButtonSize::Md,
        widgets::ButtonState::Normal,
        false,
    );
    widgets::paint_button(
        p,
        primary,
        tr(lang, "立即更新", "Update"),
        widgets::ButtonVariant::Primary,
        widgets::ButtonSize::Md,
        widgets::ButtonState::Normal,
        false,
    );
}

fn rows(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "卡片与列表行 Card / Rows", "Card / Rows"),
        tr(
            lang,
            "单层表面 + 1px 极淡分隔线；48 / 56 行高",
            "Single surface + 1px hairlines; 48 / 56 rows",
        ),
    );
    let mut on = ui
        .data(|d| d.get_temp::<bool>(egui::Id::unique("gallery-row-on")))
        .unwrap_or(true);
    let mut off = false;
    let mut choice = 0usize;
    let labels = [tr(lang, "自动", "Auto"), tr(lang, "Gitee", "Gitee")];
    ui.allocate_ui_with_layout(
        vec2(520.0, 160.0),
        Layout::top_down(Align::LEFT),
        |ui| {
            if widgets::row_toggle(
                ui,
                tr(lang, "复制成功后显示提示", "Show toast after copying"),
                Some(tr(lang, "关闭后不再弹出成功提示", "Hide success toasts")),
                &mut on,
            ) {}
            widgets::sep(ui);
            if widgets::row_toggle(
                ui,
                tr(lang, "开机自动启动", "Launch at login"),
                None,
                &mut off,
            ) {}
            widgets::sep(ui);
            widgets::row_widget(
                ui,
                tr(lang, "更新源", "Update source"),
                180.0,
                |ui| {
                    if let Some(widgets::Pick::Item(v)) = widgets::popup_choice(
                        ui,
                        "gallery-update",
                        180.0,
                        &choice,
                        &[0usize, 1],
                        |i| labels[*i].to_owned(),
                        None,
                    ) {
                        choice = v;
                    }
                },
            );
        },
    );
    ui.data_mut(|d| d.insert_temp(egui::Id::unique("gallery-row-on"), on));
    ui.add_space(6.0);
    // 语义徽章（与列表行同层）。
    ui.horizontal(|ui| {
        use widgets::BadgeTone;
        widgets::badge(ui, tr(lang, "有效的配置", "Valid"), BadgeTone::Success);
        ui.add_space(8.0);
        widgets::badge(ui, tr(lang, "无效的配置", "Invalid"), BadgeTone::Warning);
    });
}

fn menus(ui: &mut Ui, lang: Lang) {
    heading(
        ui,
        tr(lang, "右键菜单 Context menu", "Context menu"),
        tr(
            lang,
            "12 圆角、34 行高、悬停淡底；分组靠留白",
            "12 radius, 34 rows, subtle hover",
        ),
    );
    let labels = vec![
        tr(lang, "录制快捷键", "Record shortcut").to_owned(),
        tr(lang, "清除快捷键", "Clear shortcut").to_owned(),
        tr(lang, "恢复默认", "Reset to default").to_owned(),
    ];
    let h = labels.len() as f32 * widgets::MENU_ROW_H + 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(240.0, h), Sense::hover());
    widgets::paint_menu(ui.painter(), rect, &labels, None, Some(1));
}
