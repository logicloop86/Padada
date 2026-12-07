//! 图床页：Markdown 链接开关 + 六家图床（折叠行 / 展开配置卡 / 日志）。

use capcap_core::i18n::tr;
use egui::{pos2, vec2, Rect, Sense, Ui};

use crate::theme;
use crate::widgets;

use super::{SettingsAction, SettingsView};

// ---------------------------------------------------------------------------
// 图床页
// ---------------------------------------------------------------------------

/// 展开卡里一行的标签列宽上限（标签右对齐到输入框左沿前 4px）。
fn ih_label_rect(card: Rect, box_rect: Rect) -> Rect {
    use crate::layout::imagehost as L;
    Rect::from_min_max(
        pos2(card.min.x + L::PAD_X, box_rect.min.y),
        pos2(box_rect.min.x - L::LABEL_GAP, box_rect.max.y),
    )
}

/// 图床日志的一行：`[HH:MM:SS] 文案`。全项目唯一拼法。
fn ih_stamp(clock: &str, text: impl AsRef<str>) -> String {
    format!("{} {}", capcap_core::imagehost::log_stamp_of(clock), text.as_ref())
}

/// 图床页：七行「一行一个开关」的卡，打开的那一行原地展开成配置卡。
///
/// 七行 = 复制为 Markdown 链接 + 六个图床（真机顺序，实测滚到底确认过）。
pub(super) fn imagehost_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use crate::layout::imagehost as L;
    use crate::widgets::{SUB_TOGGLE_H, SUB_TOGGLE_W};
    use capcap_core::imagehost::Provider;

    let lang = view.settings.lang;
    let clock = view.clock.to_owned();
    let full_w = ui.available_width();
    let card_w = full_w - L::CARD_TRIM;

    // ---- 行 1：复制为 Markdown 链接（标题 + 三行说明 + 开关） ----
    let md_on = view.settings.imagehost.markdown_link;
    let (slot, resp) = ui.allocate_exact_size(
        vec2(full_w, L::MARKDOWN_H),
        Sense::click(),
    );
    let rect = Rect::from_min_size(slot.min, vec2(card_w, L::MARKDOWN_H));
    let p = ui.painter().clone();
    widgets::paint_card(&p, rect, 10);
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(
            pos2(rect.min.x + L::PAD_X, rect.min.y + L::MD_TITLE_DY - 10.0),
            pos2(rect.max.x - 64.0, rect.min.y + L::MD_TITLE_DY + 10.0),
        ),
        tr(lang, "复制为 Markdown 链接", "Copy as Markdown link"),
        theme::text_link_medium(),
        theme::text(),
        f32::INFINITY,
    );
    // 三行说明：真机在 760 宽窗口下正好断成这三行，写死保证换行点与字距一致
    // （真机是 SwiftUI 自动换行，宽度一变换行点就变；这里窗口宽度固定 760）。
    let subs = match lang {
        capcap_core::i18n::Lang::Zh => [
            "开启后上传完成自动复制 Markdown 图片格式 ([![链接])，关闭则复制",
            "普通 URL。历史面板中，点击云图片按此设置复制，也可用悬浮按钮选",
            "择 MD 或普通链接",
        ],
        capcap_core::i18n::Lang::En => [
            "When on, an upload copies a Markdown image ([![link]); when off it",
            "copies the plain URL. In the history panel, clicking a cloud image",
            "uses this setting; the floating button also lets you pick MD or URL.",
        ],
    };
    for (i, line) in subs.iter().enumerate() {
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                pos2(rect.min.x + L::PAD_X, rect.min.y + L::MD_SUB_DY[i] - 8.0),
                pos2(rect.max.x - L::PAD_X, rect.min.y + L::MD_SUB_DY[i] + 8.0),
            ),
            line,
            theme::text_note(),
            theme::text_desc(),
            f32::INFINITY,
        );
    }
    let trect = Rect::from_center_size(
        pos2(
            rect.max.x - L::PAD_X - SUB_TOGGLE_W / 2.0,
            // 多行卡里的开关是**整卡竖直居中**（真机滑块 128..143、卡 94..178），
            // 不是跟标题对齐 —— 这里跟单行卡不是同一套规则。
            rect.center().y,
        ),
        vec2(SUB_TOGGLE_W, SUB_TOGGLE_H),
    );
    let t = ui.ctx().animate_bool(resp.id, md_on);
    widgets::paint_toggle_shaped(&p, trect, md_on, t, widgets::ToggleShape::Pill);
    if resp.clicked() {
        view.settings.imagehost.markdown_link = !md_on;
        actions.push(SettingsAction::ImageHostSaved);
    }

    // ---- 行 2..7：六个图床 ----
    for prov in Provider::ALL {
        let form = view.settings.imagehost.form_or_default(prov);
        if !form.expanded {
            let (slot, resp) = ui.allocate_exact_size(
                vec2(full_w, L::ROW_H),
                Sense::click(),
            );
            let r = Rect::from_min_size(slot.min, vec2(card_w, L::ROW_H));
            let p = ui.painter().clone();
            widgets::paint_card(&p, r, 10);
            widgets::text_ink_left(
                &p,
                Rect::from_min_max(
                    pos2(r.min.x + L::PAD_X, r.min.y + L::ROW_TITLE_DY - 10.0),
                    pos2(r.max.x - 64.0, r.min.y + L::ROW_TITLE_DY + 10.0),
                ),
                prov.title(lang),
                theme::text_link_medium(),
                theme::text(),
                f32::INFINITY,
            );
            let tog = Rect::from_center_size(
                pos2(r.max.x - L::PAD_X - SUB_TOGGLE_W / 2.0, r.min.y + L::ROW_TOGGLE_DY),
                vec2(SUB_TOGGLE_W, SUB_TOGGLE_H),
            );
            widgets::paint_toggle_shaped(&p, tog, false, 0.0, widgets::ToggleShape::Pill);
            if resp.clicked() {
                let f = view.settings.imagehost.form_mut(prov);
                f.expanded = true;
                f.enabled = true;
                // 真机一打开就校验一次：必填没填满，日志里立刻出现一行缺字段。
                if !form.is_valid(prov) {
                    let missing = form.missing(prov);
                    let line = ih_stamp(&clock, capcap_core::imagehost::missing_line(lang, &missing));
                    view.settings.imagehost.push_log(prov.id(), line);
                }
                actions.push(SettingsAction::ImageHostSaved);
            }
            continue;
        }

        // ---- 展开卡 ----
        let n = prov.fields().len();
        let fields_end =
            L::FIELDS_TOP + n as f32 * L::FIELD_H + n.saturating_sub(1) as f32 * L::FIELD_GAP;
        let panel_h = fields_end + 37.0 + L::LOG_H + L::PANEL_PAD_BOTTOM;
        let (slot, _) = ui.allocate_exact_size(
            vec2(full_w, panel_h),
            Sense::hover(),
        );
        let r = Rect::from_min_size(slot.min, vec2(card_w, panel_h));
        let p = ui.painter().clone();
        widgets::paint_card(&p, r, 10);

        // 标题 + 开关（真机标题墨迹中心 = 卡顶 + 18，开关中心同高）
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                // 标题墨迹中心 = 卡顶 + 21.5（真机 ink 207..218、卡顶 191）
                pos2(r.min.x + L::PAD_X, r.min.y + 11.5),
                pos2(r.max.x - 64.0, r.min.y + 31.5),
            ),
            prov.title(lang),
            theme::text_link_medium(),
            theme::text(),
            f32::INFINITY,
        );
        let tog = Rect::from_center_size(
            pos2(r.max.x - L::PAD_X - SUB_TOGGLE_W / 2.0, r.min.y + 21.5),
            vec2(SUB_TOGGLE_W, SUB_TOGGLE_H),
        );
        let toggle_resp = ui.interact(
            tog,
            ui.scope_id().with(("ih-toggle", prov.id())),
            Sense::click(),
        );
        // 开关画的是**当前 enabled**，不是恒为 true：关掉后要显示成灰轨道（真机「未测试」态）。
        let enabled_now = view.settings.imagehost.form_or_default(prov).enabled;
        let t = ui.ctx().animate_bool(toggle_resp.id, enabled_now);
        widgets::paint_toggle_shaped(&p, tog, true, t, widgets::ToggleShape::Pill);
        if toggle_resp.clicked() {
            // 真机：关掉开关**不收起卡**，状态变「未测试」，日志补一行「已停用该图床」。
            {
                let f = view.settings.imagehost.form_mut(prov);
                f.enabled = false;
            }
            let line = ih_stamp(&clock, tr(lang, "已停用该图床", "Image host disabled"));
            view.settings.imagehost.push_log(prov.id(), line);
            actions.push(SettingsAction::ImageHostSaved);
        }

        // 字段：标签右对齐 + 自己画底的输入框
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(r)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        for (i, f) in prov.fields().iter().enumerate() {
            let y = r.min.y + L::FIELDS_TOP + i as f32 * (L::FIELD_H + L::FIELD_GAP);
            let box_rect = Rect::from_min_size(
                pos2(r.max.x - L::FIELD_RIGHT - L::FIELD_W, y),
                vec2(L::FIELD_W, L::FIELD_H),
            );
            widgets::text_ink_right(
                &p,
                ih_label_rect(r, box_rect),
                f.label(lang),
                // 真机字段标签是 11pt（SecretId 墨迹 42×8），13pt 会宽到 49 且整体偏上 6px
                theme::text_link_sub(),
                theme::text_desc(),
                f32::INFINITY,
            );
            let mut val = view.settings.imagehost.form_or_default(prov).value(f.key).to_owned();
            let resp = widgets::ih_text_field(
                &mut child,
                box_rect,
                egui::Id::unique(("ih-field", prov.id(), f.key)),
                &mut val,
                f.hint(),
                f.secret,
            );
            if resp.changed() {
                view.settings.imagehost.form_mut(prov).set(f.key, val);
            }
            // 密文字段右侧的眼睛（显示/隐藏）：真机在框内右端 x≈686。
            if f.eye {
                widgets::paint_eye(&p, pos2(box_rect.max.x - 10.0, box_rect.center().y), true);
            }
        }

        // 状态行：胶囊 + 清空 / 保存 / 设为默认
        let form_now = view.settings.imagehost.form_or_default(prov);
        let valid = form_now.is_valid(prov);
        // 状态行不能写死：S3 是 7 个框、COS 是 6 个，写死 242 会压到最后一个框上。
        // 真机关系是「最后一个框底 + 17」= fields_end + 17（COS 实测 225+17=242）。
        // 真机按钮行底色 465..484（中心 474.5）= 最后一个框底 + 20；
        // 原先 +17 会让整行比真机高 3px。
        let sy = r.min.y + fields_end + 20.0;
        // 三态（真机实测）：开关关着 = 灰点「未测试」；开着但必填没满 = 橙点「无效的配置」；
        // 开着且填满 = 正常态。
        // 真机 R0 反证：COS 的开关是**关**的，状态行照样是「无效的配置」，
        // 所以状态只看必填是否填满，与开关无关（原先按 enabled 分三态是错的）。
        let _ = enabled_now;
        let (status_text, status_ok) = if valid {
            (tr(lang, "有效的配置", "Valid configuration"), true)
        } else {
            (tr(lang, "无效的配置", "Invalid configuration"), false)
        };
        widgets::status_pill(&p, r.min.x + L::PAD_X, sy, status_text, status_ok);
        // 三按钮几何（真机实测，均相对卡右 706 量）：清空底色 529..570、保存 579..620、
        // 「设为默认」无底色仅灰字 640..681；间隙 9 / 20，右缩 25。
        let bh = 20.0;
        let mut bx = r.max.x - 25.0;
        let def_w = 41.0;
        let def_rect = Rect::from_min_size(pos2(bx - def_w, sy - bh / 2.0), vec2(def_w, bh));
        bx -= def_w + 20.0;
        let save_w = 42.0;
        let save_rect = Rect::from_min_size(pos2(bx - save_w, sy - bh / 2.0), vec2(save_w, bh));
        bx -= save_w + 9.0;
        let clear_w = 42.0;
        let clear_rect = Rect::from_min_size(pos2(bx - clear_w, sy - bh / 2.0), vec2(clear_w, bh));

        if widgets::ih_button(ui, clear_rect, tr(lang, "清空", "Clear"), true) {
            view.settings.imagehost.form_mut(prov).clear();
            view.settings.imagehost.clear_log(prov.id());
            let line = ih_stamp(&clock, tr(lang, "已清空配置", "Configuration cleared"));
            view.settings.imagehost.push_log(prov.id(), line);
        }
        if widgets::ih_button(ui, save_rect, tr(lang, "保存", "Save"), true) {
            let missing = view.settings.imagehost.form_mut(prov).missing(prov);
            if missing.is_empty() {
                view.settings.imagehost.form_mut(prov).is_default = true;
                view.settings.imagehost.default_provider = Some(prov.id().to_owned());
                let line = ih_stamp(&clock, tr(lang, "配置已保存", "Configuration saved"));
                view.settings.imagehost.push_log(prov.id(), line);
                actions.push(SettingsAction::ImageHostSaved);
            } else {
                let line = ih_stamp(&clock, capcap_core::imagehost::missing_line(lang, &missing));
                view.settings.imagehost.push_log(prov.id(), line);
            }
        }
        let is_default = view.settings.imagehost.default_provider.as_deref() == Some(prov.id());
        if widgets::ih_button(
            ui,
            def_rect,
            tr(lang, "设为默认", "Set default"),
            valid && !is_default,
        ) {
            view.settings.imagehost.default_provider = Some(prov.id().to_owned());
            view.settings.imagehost.form_mut(prov).is_default = true;
            actions.push(SettingsAction::ImageHostSaved);
        }

        // 日志框
        let log_rect = Rect::from_min_max(
            pos2(r.min.x + L::LOG_INSET_L, r.min.y + fields_end + 37.0),
            pos2(
                r.max.x - L::LOG_INSET_R,
                r.min.y + fields_end + 37.0 + L::LOG_H,
            ),
        );
        let log = view.settings.imagehost.log_of(prov.id()).to_vec();
        widgets::log_box(&p, log_rect, &log);
    }
}
