//! 关于页：应用卡 / 信息列表 / 错误日志卡。

use capcap_core::brand;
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
    // 图标字标取产品名首字符（中文「拍」/ 英文「P」），不用原版的 ⌘。
    let mark = brand::display(lang)
        .chars()
        .next()
        .unwrap_or('p')
        .to_uppercase()
        .to_string();
    widgets::paint_app_icon(&p, icon, &mark);

    let tx = x0 + 86.0;
    // 名称：ink 358..420 × 117..129（13 高 → 15pt 粗）
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(tx, y0 + 21.0), pos2(x0 + w, y0 + 35.0)),
        brand::display(lang),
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
        tr(lang, "截图与标注工具", "Screenshot & annotation tool"),
        theme::text_link_sub(),
        theme::text_dim(),
        f32::INFINITY,
    );

    // ---- 信息列表卡：只列本项目自己的信息，不指向外部仓库
    let rows: [(&str, String); 2] = [
        (tr(lang, "版本", "Version"), format!("v{}", view.version)),
        (tr(lang, "数据目录", "Data folder"), view.data_dir.to_owned()),
    ];
    let rows_h = 49.0 + ROW_H * (rows.len() as f32 - 1.0);
    let c2 = Rect::from_min_size(pos2(x0, y0 + LIST_TOP), vec2(w, rows_h + 2.0));
    widgets::paint_card(&p, c2, 10);

    for (i, (label, value)) in rows.iter().enumerate() {
        // 首行比其余行高 2px：卡顶 195、首线 244（49），之后每行 47。
        let top = y0 + LIST_TOP + if i == 0 { 0.0 } else { 49.0 + ROW_H * (i as f32 - 1.0) };
        let h = if i == 0 { 49.0 } else { ROW_H };
        let cy = top + h / 2.0;
        // 行底分隔线（最后一行不画）
        if i + 1 < rows.len() {
            // 行分隔线是**比卡底亮**的通栏细线（实测 (62,64,72) vs 卡底 (50,53,60)），
            // 用 row_sep(#252830) 会暗到看不见；颜色与其它页 `widgets::sep_at` 同源。
            p.line_segment(
                [pos2(x0, top + h + 1.5), pos2(x0 + w, top + h + 1.5)],
                Stroke::new(1.0, theme::card_stroke()),
            );
        }
        widgets::text_ink_left(
            &p,
            // 粗体（苹方 Medium→egui 粗体字面）ink 比 rect 中心高 3px，实测补回。
            Rect::from_min_max(pos2(x0 + 14.0, cy - 6.0), pos2(x0 + 120.0, cy + 12.0)),
            label,
            theme::text_label_medium(),
            theme::text(),
            f32::INFINITY,
        );
        widgets::text_ink_right(
            &p,
            Rect::from_min_max(pos2(x0 + 130.0, cy - 6.0), pos2(x0 + w - 15.0, cy + 10.0)),
            value,
            theme::text_label(),
            theme::text_dim(),
            w - 130.0 - 15.0,
        );
    }

    // ---- 错误日志卡
    let c3 = Rect::from_min_size(pos2(x0, y0 + LIST_TOP + rows_h + 2.0 + 15.0), vec2(w, 47.0));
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
}
