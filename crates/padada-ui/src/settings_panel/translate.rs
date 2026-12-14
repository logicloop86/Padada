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
/// | DeepSeek（展开） | 216 高 | 标题 + ∧∨ + 开关 + 3 字段 + 清空/保存 |
///
/// 字段几何统一走 `layout::control`：标题区 48、输入框 32、字段间距 12、
/// 按钮行 32；标签右端止于框左 −10。
pub(super) fn translate_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use crate::layout::control as C;
    use crate::widgets::{TOGGLE_H, TOGGLE_W};
    use padada_core::translate as T;

    let lang = view.settings.lang;
    // 卡间距一律由本页自己给（12），必须清掉 ScrollArea 默认的 item_spacing.y，
    // 否则实际间距会变成 12+8=20，整页越往下越比真机低。
    ui.spacing_mut().item_spacing.y = 0.0;
    let full_w = ui.available_width();
    let card_w = crate::layout::grid::card_width(full_w);
    const GAP: f32 = 16.0;
    const PAD_X: f32 = 16.0;

    // 一张卡的骨架：分配高度 + 画面，返回卡矩形与 painter。
    let card = |ui: &mut Ui, h: f32| -> (Rect, egui::Painter) {
        let (slot, _) = ui.allocate_exact_size(vec2(full_w, h), Sense::hover());
        let rect = Rect::from_min_size(slot.min, vec2(card_w, h));
        let p = ui.painter().clone();
        widgets::paint_card(&p, rect, crate::layout::grid::RADIUS_LG);
        (rect, p)
    };

    // ---------------- 目标语言卡（9 项下拉） ----------------
    {
        let (rect, p) = card(ui, 56.0);
        // 9 项里 Español/Русский 较长：菜单宽度按最长选项算，不能只用触发框宽。
        let mut field_w: f32 = 140.0;
        for t in padada_core::translate::TargetLang::ALL {
            let w = ui.fonts_mut(|f| {
                f.layout_no_wrap(
                    t.label(lang).to_owned(),
                    theme::text_body(),
                    theme::text(),
                )
                .size()
                .x
            });
            field_w = field_w.max(w + 28.0);
        }
        let field_w = field_w.min(240.0);
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                pos2(rect.min.x + PAD_X, rect.center().y - 10.0),
                pos2(rect.max.x - field_w - 30.0, rect.center().y + 10.0),
            ),
            tr(lang, "目标语言", "Target language"),
            theme::text_body_medium(),
            theme::text(),
            f32::INFINITY,
        );
        let field = Rect::from_min_max(
            pos2(rect.max.x - 16.0 - field_w, rect.min.y + 12.0),
            pos2(rect.max.x - 16.0, rect.min.y + 44.0),
        );
        let picked = view.settings.translate.target_lang;
        let next = ui
            .scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                widgets::popup_choice(
                    ui,
                    "tr-target-lang",
                    field.width(),
                    &picked,
                    &padada_core::translate::TargetLang::ALL,
                    |t| t.label(lang).to_owned(),
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            })
            .inner;
        if let Some(next) = next {
            view.settings.translate.target_lang = next;
            actions.push(SettingsAction::TranslateChanged);
        }
        // `scope_builder` 里的 `popup_choice` 会 allocate（父光标被拽到下拉框底边），
        // 不推回卡片底边的话，「目标语言」与「词典模式」两卡之间只剩 4px、再被
        // 描边吃掉就看起来只有 1–2px。用卡片矩形把光标推回下沿。
        ui.advance_cursor_after_rect(rect);
        ui.add_space(GAP);
    }

    // ---------------- 词典模式卡 ----------------
    {
        let (rect, p) = card(ui, 84.0);
        let title = tr(lang, "词典模式", "Dictionary mode");
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                pos2(rect.min.x + PAD_X, rect.min.y + 12.0),
                pos2(rect.max.x - 14.0, rect.min.y + 32.0),
            ),
            title,
            theme::text_body_medium(),
            theme::text(),
            f32::INFINITY,
        );
        let desc = T::TranslateSettings::dictionary_desc(lang);
        p.text(
            pos2(rect.min.x + PAD_X, rect.min.y + 46.0),
            egui::Align2::LEFT_TOP,
            desc,
            theme::text_caption(),
            theme::text_desc(),
        );
        let trect = Rect::from_center_size(
            pos2(rect.max.x - 14.0 - TOGGLE_W / 2.0, rect.center().y),
            vec2(TOGGLE_W, TOGGLE_H),
        );
        let mut on = view.settings.translate.dictionary_mode;
        if widgets::toggle_at(ui, trect, "tr-dictionary-mode", &mut on) {
            view.settings.translate.dictionary_mode = on;
            actions.push(SettingsAction::TranslateChanged);
        }
        ui.add_space(GAP);
    }

    // ---------------- 提供商 ----------------
    // Apple Translation 的后端尚未接通，先不展示，避免「能填能开却永远不被选中」。
    let providers: Vec<&T::Provider> = T::providers()
        .iter()
        .filter(|p| p.id != "apple")
        .collect();
    for (idx, prov) in providers.iter().enumerate() {
        let prov = *prov;
        // 草稿跨帧保存在 egui 临时数据里：页面每帧重建，不能只改局部变量。
        let draft_key = egui::Id::unique(("tr-draft", prov.id));
        let saved = view.settings.translate.form(prov.id);
        let mut form: padada_core::translate::ProviderForm = ui
            .ctx()
            .data(|d| d.get_temp(draft_key))
            .unwrap_or_else(|| saved.clone());
        let mut dirty = form != saved;
        let has_fields = !prov.fields.is_empty();
        // 展开高度只由字段数决定（layout::control 唯一公式）：
        // 标题区 48 + n×32 + (n-1)×12 间距 + 按钮行 + 12 底部留白。
        let h = if has_fields && form.expanded {
            C::form_card_height(prov.fields.len())
        } else if prov.desc(lang).is_some() && !has_fields {
            64.0 // 带一行说明的折叠卡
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
        let ch_y = title_cy;
        let cx = rect.max.x - 106.5;
        let trect = Rect::from_center_size(
            pos2(rect.max.x - 14.0 - 22.0, ch_y),
            vec2(TOGGLE_W, TOGGLE_H),
        );
        // 展开卡的分隔线画在标题区底边：必须与第一行字段**齐平**，不能停在 56
        // ——那会横穿 API Key 标签的上半部（审计 P0-3）。
        let header_h = if has_fields && form.expanded {
            C::FORM_HEADER_H
        } else {
            56.0
        };
        let geom = widgets::FoldGeometry {
            header: Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + header_h)),
            title: Rect::from_min_max(
                pos2(rect.min.x + PAD_X, title_cy - 10.0),
                pos2(cx - 12.0, title_cy + 10.0),
            ),
            desc: prov.desc(lang).map(|_| {
                Rect::from_min_max(
                    pos2(rect.min.x + PAD_X, rect.min.y + 38.0),
                    pos2(cx - 12.0, rect.min.y + 54.0),
                )
            }),
            chevron: pos2(cx, ch_y),
            toggle: trect,
            head: Rect::from_min_max(rect.min, pos2(cx - 12.0, rect.min.y + header_h)),
        };
        let head = widgets::FoldHeader {
            title: prov.title(lang),
            desc: prov.desc(lang),
            hint: if form.expanded {
                tr(lang, "收起", "Collapse")
            } else {
                tr(lang, "展开", "Expand")
            },
            expanded: form.expanded,
            status: Some((
                if form.enabled {
                    tr(lang, "已启用", "Enabled")
                } else {
                    tr(lang, "已停用", "Disabled")
                },
                form.enabled,
            )),
        };
        let mut en = form.enabled;
        let fold = widgets::fold_header(ui, &geom, &head, prov.id, &mut en);
        if fold.toggled && has_fields {
            form.expanded = !form.expanded;
            // 展开/收起是纯 UI 状态，立即落盘；只写 expanded，不能把草稿字段一起保存。
            view.settings
                .translate
                .forms
                .entry(prov.id.to_owned())
                .or_default()
                .expanded = form.expanded;
            actions.push(SettingsAction::TranslateChanged);
        }
        if fold.toggle_changed {
            form.enabled = en;
            if has_fields {
                dirty = true;
            } else {
                // 无字段的卡没有「保存」按钮，开关只能立即落盘。
                view.settings
                    .translate
                    .forms
                    .entry(prov.id.to_owned())
                    .or_default()
                    .enabled = en;
                actions.push(SettingsAction::TranslateChanged);
            }
        }

        // 展开：字段 + 「清空 / 保存」
        if has_fields && form.expanded {
            // 无边框柔和底色带：字段与按钮都落在同一层浅底上。
            let band = Rect::from_min_max(
                pos2(rect.min.x, rect.min.y + C::FORM_HEADER_H - 10.0),
                pos2(rect.max.x, rect.max.y - 4.0),
            );
            p.rect_filled(band, crate::theme::cr(12), theme::bg_subtle());
            // 第一行字段从标题区底边（48）开始；32pt 框 + 12 间距，与图床页同源。
            let mut cursor_y = rect.min.y + C::FORM_HEADER_H;
            for f in prov.fields.iter() {
                let mut val = form.value(f.key).to_owned();
                let box_rect = Rect::from_min_max(
                    pos2(rect.min.x + 134.0, cursor_y),
                    pos2(rect.max.x - 14.0, cursor_y + C::FIELD_H),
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
                let field_id = egui::Id::unique(("tr-field", prov.id, f.key));
                let resp = if f.eye {
                    widgets::ih_secret_field(ui, field_rect, field_id, &mut val, f.hint())
                } else {
                    widgets::ih_text_field(
                        ui,
                        field_rect,
                        field_id,
                        &mut val,
                        f.hint(),
                        f.secret,
                    )
                };
                if resp.changed() || val != form.value(f.key) {
                    form.values.insert(f.key.to_owned(), val);
                    dirty = true;
                }
                cursor_y += C::FIELD_H + C::FIELD_GAP;
            }
            // 按钮行：末框底 + 20（`cursor_y` 已越过最后一行的间距）
            let fields_end = cursor_y - C::FIELD_GAP;
            let by = fields_end + C::FORM_ACTION_GAP;
            let bh = C::FORM_BUTTON_H;
            let save_w = 40.0;
            let save_rect = Rect::from_center_size(
                pos2(rect.max.x - 14.0 - save_w / 2.0, by),
                vec2(save_w, bh),
            );
            let clear_rect = Rect::from_center_size(
                pos2(save_rect.min.x - 10.0 - 41.0 / 2.0, by),
                vec2(41.0, bh),
            );
            if widgets::ih_button(ui, clear_rect, tr(lang, "清空", "Clear"), true) {
                form.clear();
                dirty = true;
            }
            // 草稿有改动时「保存」才进入激活态；点击后写回并落盘。
            let saved = if dirty {
                widgets::ih_button_primary(ui, save_rect, tr(lang, "保存", "Save"), true)
            } else {
                widgets::ih_button(ui, save_rect, tr(lang, "保存", "Save"), false)
            };
            if saved {
                view.settings
                    .translate
                    .forms
                    .insert(prov.id.to_owned(), form.clone());
                actions.push(SettingsAction::TranslateChanged);
                dirty = false;
            }
        }

        ui.ctx().data_mut(|d| d.insert_temp(draft_key, form.clone()));
        let _ = dirty;
        if idx + 1 < providers.len() {
            ui.add_space(GAP);
        }
    }
}
