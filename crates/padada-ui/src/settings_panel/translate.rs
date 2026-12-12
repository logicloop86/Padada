//! 翻译页：词典模式 + 七家提供商（字段 / 展开收起 / 保存）。

use padada_core::i18n::tr;
use egui::{pos2, vec2, Rect, Sense, Ui};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

/// 翻译页（真机 760×560 实测）：一张「词典模式」说明卡 + 七家提供商卡。
///
/// | 卡 | 范围（真机） | 结构 |
/// |---|---|---|
/// | 词典模式 | 94..177（84 高） | 标题 + 两行说明 + 开关（整卡居中） |
/// | Apple Translation | 189..252（64） | 标题 + 一行说明 + ∧∨ + 开关 |
/// | OpenAI / DeepL / DeepLX / 自定义 / Claude | 60 高 | 标题 + ∧∨ + 开关，标题竖直居中 |
/// | DeepSeek | 339..521（181） | 标题 + ∧∨ + 开关 + 3 字段 + 清空/保存 |
///
/// 旧卡右边界 706；Step 1 后外沿统一 724，页内字段几何待 Step 4 重算。字段框高 23、间距 5，
/// 标签右端止于框左 −10，眼睛中心 x≈682。
pub(super) fn translate_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use crate::widgets::{TOGGLE_H, TOGGLE_W};
    use padada_core::translate as T;

    let lang = view.settings.lang;
    // 卡间距一律由本页自己给（12），必须清掉 ScrollArea 默认的 item_spacing.y，
    // 否则实际间距会变成 12+8=20，整页越往下越比真机低。
    ui.spacing_mut().item_spacing.y = 0.0;
    let full_w = ui.available_width();
    let card_w = crate::layout::grid::card_width(full_w);
    const GAP: f32 = 12.0;
    const PAD_X: f32 = 13.0;

    // 一张卡的骨架：分配高度 + 画面，返回卡矩形与 painter。
    let card = |ui: &mut Ui, h: f32| -> (Rect, egui::Painter) {
        let (slot, _) = ui.allocate_exact_size(vec2(full_w, h), Sense::hover());
        let rect = Rect::from_min_size(slot.min, vec2(card_w, h));
        let p = ui.painter().clone();
        widgets::paint_card(&p, rect, crate::layout::grid::RADIUS_LG);
        (rect, p)
    };

    // ---------------- 卡 1：词典模式 ----------------
    {
        let (rect, p) = card(ui, 84.0);
        let on = view.settings.translate.dictionary_mode;
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                pos2(rect.min.x + PAD_X, rect.min.y + 9.5),
                pos2(rect.max.x - 70.0, rect.min.y + 29.5),
            ),
            tr(lang, "词典模式", "Dictionary mode"),
            theme::text_body_medium(),
            theme::text(),
            f32::INFINITY,
        );
        let subs: [&str; 2] = match lang {
            padada_core::i18n::Lang::Zh => [
                "开启后，截图翻译识别出单个英文单词时，显示词条、音标、释义、例句",
                "和难度",
            ],
            padada_core::i18n::Lang::En => [
                "When on, translating a single English word shows the entry, phonetics,",
                "meanings, examples and level",
            ],
        };
        for (i, line) in subs.iter().enumerate() {
            widgets::text_ink_left(
                &p,
                Rect::from_min_max(
                    pos2(rect.min.x + PAD_X, rect.min.y + 33.0 + i as f32 * 14.0),
                    pos2(rect.max.x - 70.0, rect.min.y + 49.0 + i as f32 * 14.0),
                ),
                line,
                theme::text_caption(),
                theme::text_desc(),
                f32::INFINITY,
            );
        }
        let trect = Rect::from_center_size(
            pos2(rect.max.x - 14.0 - 22.0, rect.center().y),
            vec2(TOGGLE_W, TOGGLE_H),
        );
        let mut dict_on = on;
        if widgets::toggle_at(ui, trect, "tr-dict", &mut dict_on) {
            view.settings.translate.dictionary_mode = dict_on;
            actions.push(SettingsAction::TranslateChanged);
        }
    }

    ui.add_space(GAP);

    // ---------------- 卡 2..8：提供商 ----------------
    for (idx, prov) in T::providers().iter().enumerate() {
        let mut form = view.settings.translate.form(prov.id);
        let has_fields = !prov.fields.is_empty();
        // 展开高度只由字段数决定：48（标题区）+ 28n（框 23 + 间距 5）+ 21 + 20（按钮）+ 12
        // = 28n + 96。n=3 → 180，与真机 DeepSeek 卡 339..519 一致；n=2 → 152。
        let h = if has_fields && form.expanded {
            28.0 * prov.fields.len() as f32 + 96.0
        } else if idx == 0 {
            64.0 // Apple Translation（折叠态带一行说明）
        } else {
            60.0
        };
        let (rect, p) = card(ui, h);
        // 标题：带说明的卡靠上（+14.5），纯单行卡竖直居中（+28.5）。
        let title_cy = if has_fields && form.expanded {
            // 展开卡：标题贴卡顶（真机 DeepSeek 卡顶 339、标题墨迹 360..372）
            rect.min.y + 27.0
        } else if prov.desc(lang).is_some() {
            rect.min.y + 14.5
        } else {
            rect.center().y - 4.5
        };
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                pos2(rect.min.x + PAD_X, title_cy - 10.0),
                pos2(rect.max.x - 130.0, title_cy + 10.0),
            ),
            prov.title(lang),
            theme::text_body_medium(),
            theme::text(),
            f32::INFINITY,
        );
        if let Some(desc) = prov.desc(lang) {
            widgets::text_ink_left(
                &p,
                Rect::from_min_max(
                    pos2(rect.min.x + PAD_X, rect.min.y + 38.0),
                    pos2(rect.max.x - 130.0, rect.min.y + 54.0),
                ),
                desc,
                theme::text_caption(),
                theme::text_desc(),
                f32::INFINITY,
            );
        }

        // ∧ 收起 / ∨ 展开（只对有字段表的卡生效：没有字段表的卡收起态就是全部内容）
        // ∧∨ 与开关一律与标题同高（展开卡的标题在卡顶，不能再用整卡中心，
        // 否则开关会落到字段框里，只在框底露出一条蓝边）。
        let ch_y = title_cy;
        if has_fields {
            let cx = rect.max.x - 106.5;
            if widgets::chevron_hit(ui, pos2(cx, ch_y), true, prov.id, tr(lang, "收起", "Collapse")) {
                form.expanded = false;
                view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
                actions.push(SettingsAction::TranslateChanged);
            }
            if widgets::chevron_hit(ui, pos2(cx + 30.0, ch_y), false, prov.id, tr(lang, "展开", "Expand")) {
                form.expanded = true;
                view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
                actions.push(SettingsAction::TranslateChanged);
            }
        } else {
            // 无字段表时仍画出两枚箭头（真机有），只是不响应，避免视觉缺件。
            widgets::chevron_hit(ui, pos2(rect.max.x - 106.5, ch_y), true, prov.id, tr(lang, "收起", "Collapse"));
            widgets::chevron_hit(ui, pos2(rect.max.x - 76.5, ch_y), false, prov.id, tr(lang, "展开", "Expand"));
        }

        let trect = Rect::from_center_size(
            pos2(rect.max.x - 14.0 - 22.0, ch_y),
            vec2(TOGGLE_W, TOGGLE_H),
        );
        let mut en = form.enabled;
        if widgets::toggle_at(ui, trect, prov.id, &mut en) {
            form.enabled = en;
            view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
            actions.push(SettingsAction::TranslateChanged);
        }

        // 展开：字段 + 「清空 / 保存」
        if has_fields && form.expanded {
            let mut cursor_y = rect.min.y + 48.0;
            for f in prov.fields.iter() {
                let mut val = form.value(f.key).to_owned();
                let box_rect = Rect::from_min_max(
                    pos2(rect.min.x + 134.0, cursor_y),
                    pos2(rect.max.x - 14.0, cursor_y + 23.0),
                );
                // 标签右对齐止于框左 −10
                widgets::text_ink_right(
                    &p,
                    Rect::from_min_max(
                        pos2(rect.min.x + PAD_X, box_rect.min.y),
                        pos2(box_rect.min.x - 10.0, box_rect.max.y),
                    ),
                    f.label(lang),
                    theme::text_caption(),
                    if f.required { theme::text() } else { theme::text_desc() },
                    f32::INFINITY,
                );
                // 眼睛**叠在框内右端**（真机眼睛中心 x≈682、框右仍到 692），不缩框
                let field_rect = box_rect;
                let resp = widgets::ih_text_field(
                    ui,
                    field_rect,
                    egui::Id::unique(("tr-field", prov.id, f.key)),
                    &mut val,
                    f.hint(),
                    f.secret,
                );
                if resp.changed() || val != form.value(f.key) {
                    form.values.insert(f.key.to_owned(), val);
                    view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
                    actions.push(SettingsAction::TranslateChanged);
                }
                if f.eye {
                    widgets::paint_eye(&p, pos2(box_rect.max.x - 10.0, box_rect.center().y), true);
                }
                cursor_y += 23.0 + 5.0;
            }
            // 按钮行：末框底 + 20
            let by = cursor_y - 5.0 + 20.0;
            let bh = 20.0;
            let save_w = 40.0;
            let save_rect = Rect::from_min_size(
                pos2(rect.max.x - 14.0 - save_w, by - bh / 2.0),
                vec2(save_w, bh),
            );
            let clear_rect = Rect::from_min_size(
                pos2(save_rect.min.x - 10.0 - 41.0, by - bh / 2.0),
                vec2(41.0, bh),
            );
            if widgets::ih_button(ui, clear_rect, tr(lang, "清空", "Clear"), true) {
                form.clear();
                view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
                actions.push(SettingsAction::TranslateChanged);
            }
            // 真机「保存」在这里**恒为启用态**（有底、亮字）：缺 api_key 也不置灰，
            // 与图床页「缺必填就置灰」不同，这一点已用 4x 放大图确认，不要"统一"成禁用。
            if widgets::ih_button(ui, save_rect, tr(lang, "保存", "Save"), true) {
                actions.push(SettingsAction::TranslateChanged);
            }
        }

        if idx + 1 < T::providers().len() {
            ui.add_space(GAP);
        }
    }
}
