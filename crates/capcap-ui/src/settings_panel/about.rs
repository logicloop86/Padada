//! 关于页：应用卡 / 六行列表 / 错误日志卡。

use capcap_core::i18n::tr;
use egui::{pos2, vec2, Color32, Rect, Sense, Stroke, Ui};

use crate::theme::{self, cr};
use crate::widgets;

use super::SettingsView;

pub(super) fn about(ui: &mut Ui, view: &SettingsView) {
    let lang = view.settings.lang;
    ui.spacing_mut().item_spacing.y = 0.0;

    // 整页绝对定位：真机三张卡片 95..181 / 195..481 / 496..539，
    // 行高 47（分隔线 244/291/338/385/432），内容原点 (272,95) 与本页 min 重合。
    const ROW_H: f32 = 47.0;
    const APP_H: f32 = 88.0;
    const LIST_TOP: f32 = 100.0;
    // 关于页的卡片比别的页**窄**：真机右边沿 706（其余页 723），宽 434。
    let w = 434.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 444.0), Sense::hover());
    let p = ui.painter().clone();
    let (x0, y0) = (rect.min.x, rect.min.y);

    // ---- 应用卡
    let c1 = Rect::from_min_size(rect.min, vec2(w, APP_H));
    widgets::paint_card(&p, c1, 10);
    let icon = Rect::from_min_size(pos2(x0 + 21.0, y0 + 20.0), vec2(46.0, 46.0));
    widgets::paint_app_icon(&p, icon);

    let tx = x0 + 86.0;
    // 名称：ink 358..420 × 117..129（13 高 → 15pt 粗）
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(tx, y0 + 21.0), pos2(x0 + w, y0 + 35.0)),
        "capcap",
        theme::text_section(),
        theme::text(),
        f32::INFINITY,
    );
    // 版本 + RELEASE 徽标（同一基线，ink 137..145）
    let v_rect = Rect::from_min_max(pos2(tx, y0 + 39.0), pos2(tx + 80.0, y0 + 53.0));
    widgets::text_ink_left(
        &p,
        v_rect,
        &format!("v{}", view.version),
        theme::text_link_sub(),
        theme::text_dim(),
        f32::INFINITY,
    );
    // 真机 RELEASE 墨迹只有 28×8（7 个字宽），块 40×15：字号必须压到 9，
    // 用 text_note(10.8) 会撑到 46 宽把版本号顶开。
    let chip = Rect::from_min_size(pos2(tx + 62.0, y0 + 36.0), vec2(40.0, 15.0));
    p.rect_filled(chip, cr(4), Color32::from_rgb(60, 79, 68));
    widgets::text_ink_centered(
        &p,
        chip,
        "RELEASE",
        egui::FontId::proportional(9.0),
        Color32::from_rgb(104, 206, 103),
        chip.width(),
    );
    // 副标题 ink 153..163
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(tx, y0 + 56.0), pos2(x0 + w, y0 + 70.0)),
        tr(lang, "菜单栏截图工具", "Menu bar screenshot tool"),
        theme::text_link_sub(),
        theme::text_dim(),
        f32::INFINITY,
    );

    // ---- 六行列表卡
    let c2 = Rect::from_min_size(pos2(x0, y0 + LIST_TOP), vec2(w, ROW_H * 6.0 + 4.0));
    widgets::paint_card(&p, c2, 10);

    let mut row_action: Option<&'static str> = None;
    for (i, (label, value, link)) in [
        (tr(lang, "软件更新", "Software update"), Some(format!("v{}", view.version)), None::<&str>),
        (tr(lang, "开源协议", "License"), Some("MIT".to_owned()), None),
        (
            tr(lang, "源代码", "Source code"),
            Some("github.com/realskyrin/capcap".to_owned()),
            Some("https://github.com/realskyrin/capcap"),
        ),
        (
            tr(lang, "给 capcap 点个 Star ⭐", "Star capcap ⭐"),
            None,
            Some("https://github.com/realskyrin/capcap"),
        ),
        (
            tr(lang, "提需求", "Request a feature"),
            None,
            Some("https://github.com/realskyrin/capcap/issues"),
        ),
        (
            tr(lang, "提 Bug", "Report a bug"),
            None,
            Some("https://github.com/realskyrin/capcap/issues"),
        ),
    ]
    .iter()
    .enumerate()
    {
        // 真机首行比其余行高 2px：卡顶 195、首线 244（49），之后每行 47。
        let top = y0 + LIST_TOP + if i == 0 { 0.0 } else { 49.0 + ROW_H * (i as f32 - 1.0) };
        let h = if i == 0 { 49.0 } else { ROW_H };
        let cy = top + h / 2.0;
        // 行底分隔线（最后一行不画）
        if i < 5 {
            // 真机行分隔线是**比卡底亮**的通栏细线（实测 (62,64,72) vs 卡底 (50,53,60)），
            // 用 row_sep(#252830) 会暗到看不见；颜色与其它页 `widgets::sep_at` 同源。
            p.line_segment(
                [pos2(x0, top + h + 1.5), pos2(x0 + w, top + h + 1.5)],
                Stroke::new(1.0, theme::card_stroke()),
            );
        }
        // 真机「给 capcap 点个 Star ⭐」的星是 emoji；内置字体没有 emoji 字形，
        // 直接把 ⭐ 传进去会渲染成空框，所以拆出来用矢量五角星补。
        let (text, star) = match label.strip_suffix('⭐') {
            Some(t) => (t.trim_end(), true),
            None => (*label, false),
        };
        widgets::text_ink_left(
            &p,
            // 粗体（苹方 Medium→egui 粗体字面）ink 比 rect 中心高 3px，实测补回。
            Rect::from_min_max(pos2(x0 + 14.0, cy - 6.0), pos2(x0 + w - 180.0, cy + 12.0)),
            text,
            theme::text_label_medium(),
            theme::text(),
            f32::INFINITY,
        );
        if star {
            let tw = p
                .ctx()
                .fonts_mut(|f| f.layout(text.to_owned(), theme::text_label_medium(), theme::text(), f32::INFINITY))
                .size()
                .x;
            widgets::paint_star(&p, pos2(x0 + 14.0 + tw + 9.0, cy), 6.0);
        }

        // 首行右侧是「检查更新」小按钮，其余是右对齐文字
        // 有箭头时右对齐到箭头左侧 8px（真机 URL 墨迹止于 682、箭头 687..690）
        let mut right = x0 + w - if link.is_some() { 24.0 } else { 15.0 };
        if i == 0 {
            let btn = Rect::from_min_size(pos2(x0 + w - 82.0, cy - 10.0), vec2(68.0, 20.0));
            let resp = ui.interact(
                btn,
                ui.scope_id().with(("about-update",)),
                Sense::click(),
            );
            // 真机这枚按钮的文字墨迹只有 47 宽（11pt），用 `paint_chip`(13pt) 会顶满 68px 的块。
            p.rect_filled(btn, cr(5), theme::control_bg());
            widgets::text_ink_centered(
                &p,
                btn,
                tr(lang, "检查更新", "Check"),
                theme::text_label(),
                theme::text(),
                btn.width(),
            );
            if resp.clicked() {
                row_action = Some("update");
            }
            right = btn.min.x - 6.0;
        }
        if let Some(v) = value {
            widgets::text_ink_right(
                &p,
                Rect::from_min_max(pos2(x0 + 14.0, cy - 6.0), pos2(right, cy + 10.0)),
                v,
                theme::text_label(),
                theme::text_dim(),
                f32::INFINITY,
            );
        }
        if link.is_some() {
            widgets::paint_link_chevron(&p, x0 + w - 16.0, cy, theme::text_dim());
        }
        if let Some(url) = link {
            let row = Rect::from_min_size(pos2(x0, top), vec2(w, ROW_H));
            let resp = ui.interact(
                row,
                ui.scope_id().with(("about-row", i)),
                Sense::click(),
            );
            if resp.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
            }
        }
    }

    // ---- 错误日志卡
    let c3 = Rect::from_min_size(pos2(x0, y0 + 401.0), vec2(w, 47.0));
    widgets::paint_card(&p, c3, 10);
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(x0 + 14.0, c3.center().y - 6.0), pos2(x0 + w - 180.0, c3.center().y + 12.0)),
        tr(lang, "错误日志", "Error log"),
        theme::text_label_medium(),
        theme::text(),
        f32::INFINITY,
    );
    widgets::text_ink_right(
        &p,
        Rect::from_min_max(pos2(x0 + 14.0, c3.center().y - 6.0), pos2(x0 + w - 24.0, c3.center().y + 10.0)),
        tr(lang, "暂无错误日志", "No errors yet"),
        theme::text_label(),
        theme::text_dim(),
        f32::INFINITY,
    );
    widgets::paint_link_chevron(&p, x0 + w - 16.0, c3.center().y, theme::text_dim());

    if row_action == Some("update") {
        ui.ctx().open_url(egui::OpenUrl::new_tab(
            "https://github.com/realskyrin/capcap/releases",
        ));
    }
}
