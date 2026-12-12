//! 组件库展示：Step 2 验收截图用。
//! 跑法：cargo run -p padada-shell --example components --release
//! 皮肤：PADADA_SKIN=light 或 dark（默认 dark）。

use std::sync::Arc;

use egui::{pos2, vec2, Context, FontData, FontDefinitions, FontFamily, Rect, Ui};
use padada_shell::{App, WindowOptions};
use padada_ui::widgets;

struct Gallery {
    on: bool,
    text: String,
    secret: String,
    slider: f32,
    ticks: f32,
    folds: bool,
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            on: false,
            text: String::new(),
            secret: "sk-demo-secret-1234567890".to_owned(),
            slider: 0.0,
            ticks: 0.0,
            folds: false,
        }
    }
}
impl App for Gallery {
    fn setup(&mut self, ctx: &Context) {
        let skin = std::env::var("PADADA_SKIN").unwrap_or_else(|_| "dark".to_owned());
        let _ = padada_ui::theme::apply_skin(&skin);
        let mut fonts = FontDefinitions::default();
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
            let mut data = FontData::from_owned(bytes);
            data.index = 0;
            data.tweak.y_offset_factor = padada_ui::theme::TEXT_INK_FACTOR;
            fonts.font_data.insert("cjk".into(), Arc::new(data));
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push("cjk".into());
            }
        }
        ctx.set_fonts(fonts);
        padada_ui::theme::apply_style(ctx);
    }

    fn ui(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(full, egui::CornerRadius::ZERO, padada_ui::theme::bg_window());
        let card = Rect::from_min_max(pos2(24.0, 24.0), pos2(full.max.x - 24.0, full.max.y - 24.0));
        widgets::paint_card(&p, card, padada_ui::layout::grid::RADIUS_LG);

        let x = card.min.x + 24.0;
        let mut y = card.min.y + 24.0;
        p.text(
            pos2(x, y),
            egui::Align2::LEFT_TOP,
            "按钮 / 开关 / 输入 / 滑杆 / 折叠卡 / 菜单",
            padada_ui::theme::text_page_title(),
            padada_ui::theme::text_primary(),
        );
        y += 44.0;

        // 按钮：4 变体 × 2 尺寸
        let variants = [
            (widgets::ButtonVariant::Primary, "主要 Primary"),
            (widgets::ButtonVariant::Secondary, "次要 Secondary"),
            (widgets::ButtonVariant::Ghost, "幽灵 Ghost"),
            (widgets::ButtonVariant::Danger, "危险 Danger"),
        ];
        for (row, (variant, label)) in variants.iter().enumerate() {
            let ry = y + row as f32 * 38.0;
            let mut md = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
                pos2(x, ry),
                vec2(220.0, 28.0),
            )));
            widgets::button(&mut md, label, *variant, widgets::ButtonSize::Md);
            let mut sm = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
                pos2(x + 240.0, ry + 2.0),
                vec2(160.0, 24.0),
            )));
            widgets::button(&mut sm, "SM", *variant, widgets::ButtonSize::Sm);
            let mut dis = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
                pos2(x + 420.0, ry),
                vec2(140.0, 28.0),
            )));
            widgets::button_enabled(&mut dis, "禁用", *variant, widgets::ButtonSize::Md, false);
        }
        y += 4.0 * 38.0 + 8.0;

        // 开关
        p.text(
            pos2(x, y),
            egui::Align2::LEFT_TOP,
            "开关",
            padada_ui::theme::text_sub(),
            padada_ui::theme::text_secondary(),
        );
        let mut tg = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(
            pos2(x + 80.0, y - 4.0),
            vec2(60.0, 24.0),
        )));
        widgets::toggle(&mut tg, &mut self.on);
        y += 36.0;

        // 输入框（聚焦描边）
        p.text(
            pos2(x, y + 4.0),
            egui::Align2::LEFT_TOP,
            "输入框",
            padada_ui::theme::text_sub(),
            padada_ui::theme::text_secondary(),
        );
        let field = Rect::from_min_size(pos2(x + 80.0, y), vec2(320.0, 28.0));
        widgets::text_field_at(ui, "gallery-input", &mut self.text, field);
        y += 40.0;

        // 密文框：眼睛可点击，明文/密文都保留 28pt 右内距
        p.text(
            pos2(x, y + 4.0),
            egui::Align2::LEFT_TOP,
            "密文（点眼睛）",
            padada_ui::theme::text_sub(),
            padada_ui::theme::text_secondary(),
        );
        let secret_rect = Rect::from_min_size(pos2(x + 80.0, y), vec2(320.0, 28.0));
        widgets::ih_secret_field(
            ui,
            secret_rect,
            egui::Id::unique("gallery-secret"),
            &mut self.secret,
            "Secret",
        );
        y += 44.0;

        // 滑杆 0% / 100%（把手完整）
        self.slider = 0.0;
        self.ticks = 100.0;
        p.text(
            pos2(x, y + 2.0),
            egui::Align2::LEFT_TOP,
            "滑杆 0%",
            padada_ui::theme::text_sub(),
            padada_ui::theme::text_secondary(),
        );
        let s1 = Rect::from_min_size(pos2(x + 80.0, y), vec2(300.0, 18.0));
        padada_ui::slider::show_in(ui, "gallery-s1", s1, &mut self.slider, (0.0, 100.0));
        y += 30.0;
        p.text(
            pos2(x, y + 2.0),
            egui::Align2::LEFT_TOP,
            "滑杆 100%",
            padada_ui::theme::text_sub(),
            padada_ui::theme::text_secondary(),
        );
        let s2 = Rect::from_min_size(pos2(x + 80.0, y), vec2(300.0, 18.0));
        padada_ui::slider::show_in_opts(ui, "gallery-s2", s2, &mut self.ticks, (0.0, 100.0), padada_ui::slider::Options { filled: false, ticks: Some(padada_ui::slider::Ticks::default_metrics()) });
        y += 40.0;

        // 折叠卡头
        let head_rect = Rect::from_min_size(pos2(x, y), vec2(520.0, 52.0));
        widgets::paint_card(&p, head_rect, padada_ui::layout::grid::RADIUS_LG);
        let toggle = widgets::toggle_rect(head_rect.max.x - 16.0, head_rect.center().y);
        let geom = widgets::FoldGeometry {
            header: head_rect,
            title: Rect::from_min_max(
                pos2(head_rect.min.x + 16.0, head_rect.center().y - 10.0),
                pos2(toggle.min.x - 24.0, head_rect.center().y + 10.0),
            ),
            desc: None,
            chevron: widgets::chevron_center(toggle),
            toggle,
            head: Rect::from_min_max(head_rect.min, pos2(toggle.min.x - 24.0, head_rect.max.y)),
        };
        let head = widgets::FoldHeader {
            title: "折叠卡（点击标题或箭头展开）",
            desc: None,
            hint: "展开 / 收起",
            expanded: self.folds,
            status: Some(("已连接", true)),
        };
        let mut folds = self.folds;
        if widgets::fold_header(ui, &geom, &head, "gallery-fold", &mut folds).toggled {
            self.folds = !self.folds;
        }

        // 右键菜单（固定展示）
        let _ = padada_ui::context_menu::show(
            ui.ctx(),
            egui::Id::unique("gallery-menu"),
            pos2(card.max.x - 260.0, card.max.y - 180.0),
            &["复制", "钉图", "另存为", "关闭"],
            full,
        );

        // 滚动条（右侧）
        let track = Rect::from_min_size(pos2(card.max.x - 16.0, card.min.y + 24.0), vec2(8.0, 300.0));
        widgets::paint_scrollbar_state(
            ui.painter(),
            track,
            0.0,
            800.0,
            300.0,
            true,
        );
    }
}

fn main() {
    let options = WindowOptions {
        title: "padada".to_owned(),
        inner_size: (760.0, 560.0),
        decorations: false,
        resizable: false,
        ..Default::default()
    };
    padada_shell::run_with(Context::default(), Gallery::default(), options).expect("event loop");
}
