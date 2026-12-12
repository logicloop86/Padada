//! 倒计时视图：冻结帧 + 压暗 + 剩余秒数。
//!
//! 只画不判断：剩余秒数、目标屏、何时结束都由 app 层决定。
//! 这样倒计时的业务规则（时长、Esc 取消、结束后进框选）与绘制互不耦合。

use padada_core::i18n::tr;
use padada_core::Lang;
use egui::{pos2, vec2, Color32, Rect, TextureHandle, Ui};

use crate::theme;
use crate::widgets;

pub struct CountdownView<'a> {
    pub texture: &'a TextureHandle,
    pub remaining: u32,
    pub total: u32,
    pub lang: Lang,
}

pub fn show(ui: &mut Ui, view: &CountdownView<'_>) {
    let full = ui.max_rect();
    // 窗口从隐藏态(2×2)切过来时根 Ui 的 clip_rect 还是旧的，
    // 必须用 painter_at(full)，否则文字会被裁到右下角一小条。
    let painter = ui.painter_at(full);
    painter.image(
        view.texture.id(),
        full,
        egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    painter.rect_filled(full, egui::CornerRadius::ZERO, Color32::from_black_alpha(150));

    widgets::text_ink_centered(
        &painter,
        Rect::from_center_size(
            pos2(full.center().x, full.center().y - 10.0),
            vec2(full.width(), 90.0),
        ),
        &view.remaining.to_string(),
        theme::text_countdown(),
        theme::text_on_accent(),
        f32::INFINITY,
    );
    widgets::text_ink_centered(
        &painter,
        Rect::from_center_size(
            pos2(full.center().x, full.center().y + 62.0),
            vec2(full.width(), 24.0),
        ),
        &format!(
            "{} · {}",
            tr(view.lang, "准备截图", "Get ready"),
            tr(view.lang, "按 Esc 取消", "Press Esc to cancel")
        ),
        theme::text_sub(),
        Color32::from_white_alpha(210),
        f32::INFINITY,
    );
}
