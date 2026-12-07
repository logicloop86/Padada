//! 图床页专用控件：密钥输入框、按钮、状态胶囊、日志框、眼睛图标。

use egui::{
    pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Sense, Ui, Vec2,
};

use crate::theme::{self, cr};

use super::text_ink_centered;

/// 单行输入框：**全项目唯一实现**（图床页的密钥 / 桶名 / 地域等都用它）。
///
/// 真机的框是"深色半透明底 + 1px 亮描边 + 6 圆角，文字距左沿 7px"，
/// 而 egui 的 `TextEdit` 自带一整圈 padding 和选中底色。所以这里自己画底，
/// `TextEdit` 只负责文字与光标（`frame(false)`）。
pub fn ih_text_field(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    text: &mut String,
    placeholder: &str,
    secret: bool,
) -> egui::Response {
    let p = ui.painter();
    // 真机输入框**没有描边**，只有一块 23 高的圆角底（R0 实测：233..255 全是 (35,34,33)，
    // 上下都没有亮线）。我方以前多画了一圈 `input_stroke`，上下各吃掉 1px，
    // 于是框看起来矮 2px、还多出一道边。
    p.rect_filled(rect, cr(crate::layout::control::RADIUS), theme::input_bg());

    let inner = Rect::from_min_max(
        pos2(rect.min.x + 6.0, rect.min.y + 1.0),
        pos2(rect.max.x - 6.0, rect.max.y - 1.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        // 真机设置页所有输入框内文字都是 11pt（3x 放大实测 ink 高 11），
        // 14pt 会让长 URL 提前省略（翻译页 base_url 被截成 chat/complet…）。
        .font(theme::text_link_sub())
        .text_color(theme::text())
        .password(secret)
        .hint_text(
            egui::RichText::new(placeholder)
                .font(theme::text_link_sub())
                .color(theme::text_dim()),
        )
        .desired_width(inner.width());
    edit.show(&mut child).response.response
}

/// 小号按钮（高可指定）：图床展开卡里的「清空 / 保存 / 设为默认」。
///
/// 与 `chip_button` 的区别只有高度：那一个是 26，真机这三个是 20。
pub fn ih_button(ui: &mut Ui, rect: Rect, text: &str, enabled: bool) -> bool {
    // id 必须带位置：同一页现在有多张卡各有一组「清空 / 保存」，
    // 只按文字取 id 会撞车，egui 直接弹 "First use of widget ID" 红条。
    let id = ui
        .scope_id()
        .with((text, rect.min.x as i32, rect.min.y as i32));
    let resp = ui.interact(rect, id, Sense::click());
    let hovered = resp.hovered() && enabled;
    // 真机禁用态**没有底色**：底色采样 (48,52,57) 与卡底 (47,50,57) 相同，
    // 只有字变灰（峰值 78）。旧假设"禁用保留底色"是错的。
    let bg = if !enabled {
        None
    } else if hovered {
        Some(theme::control_disabled())
    } else {
        Some(theme::control_bg())
    };
    if let Some(bg) = bg {
        ui.painter().rect_filled(rect, cr(6), bg);
    }
    text_ink_centered(
        ui.painter(),
        rect,
        text,
        // 真机「清空」墨迹 21×10，13pt 会到 24×13，偏大一档 → NOTE 档（10.8）。
        theme::text_note(),
        // 真机禁用按钮字最亮 78（≈(75,77,82)），text_dim 172 明显过亮。
        if enabled { theme::text() } else { theme::text_btn_off() },
        // 按钮文字**永不换行**：真机「设为默认」字宽 43 > 框宽 41，允许左右各溢 1px，
        // 早期传 rect.width() 会让它折成两行。
        rect.width().max(240.0),
    );
    enabled && resp.clicked()
}

/// 状态胶囊：小圆点 + 文案（真机「无效的配置」是橙点 + 暗橙字）。
pub fn status_pill(p: &Painter, left: f32, center_y: f32, text: &str, ok: bool) {
    let color = if ok {
        theme::text_dim()
    } else {
        theme::status_warn()
    };
    // 真机状态行是**一颗胶囊**（R0 实测：底 (76,64,59)、左 287、y 432..449、圆角 9、
    // 圆点 ⌀6 起于 +7、文字起于 +20、右内边距 9），不是"圆点 + 裸文字"。
    // 底色 = 前景色 14% 叠在卡底上（(76,64,59) 正好是 (240,151,72) 的 14%）。
    let galley = p
        .ctx()
        .fonts_mut(|f| f.layout(text.to_owned(), theme::text_link_sub(), color, f32::INFINITY));
    let ink = galley.mesh_bounds;
    let (pad_l, dot, gap, pad_r, h) = (7.0, 6.0, 3.0, 7.0, 18.0);
    let w = pad_l + dot + gap + ink.width() + pad_r;
    let rect = Rect::from_min_size(pos2(left, center_y - h / 2.0), vec2(w, h));
    // 注意 egui 的 Color32 是**预乘**的：不能先造带 alpha 的颜色再混，
    // 那样 alpha 会被乘两次（实测底变成 47,48,54，比卡底还暗）。直接 lerp 分量。
    let bg = if ok {
        blend_over(color, theme::card_bg(), 0.13)
    } else {
        theme::status_warn_bg()
    };
    p.rect_filled(rect, cr(9), bg);
    let dot_rect = Rect::from_center_size(
        pos2(left + pad_l + dot / 2.0, center_y),
        Vec2::splat(dot),
    );
    p.rect_filled(dot_rect, CornerRadius::from(3), color);
    // 按**墨迹**居中（`galley.size()` 含行距，直接用会整体偏上 3px）
    let text_pos = pos2(left + pad_l + dot + gap - ink.min.x, center_y - ink.center().y);
    p.galley(text_pos, galley, color);
}

/// 把带 alpha 的颜色叠到不透明底色上，得到不透明结果。
fn blend_over(fg: Color32, bg: Color32, a: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 * a + y as f32 * (1.0 - a)).round() as u8;
    Color32::from_rgb(f(fg.r(), bg.r()), f(fg.g(), bg.g()), f(fg.b(), bg.b()))
}

/// 等宽日志框：深底 + 橙字 + 自动换行（真机展开卡最下面那一块）。
///
/// 换行用的是**悬挂缩进**：续行不顶格，而是对齐到时间戳之后那段文字的起点
/// （真机 `[11:55:59] 缺少必填字段: accessKeyId, secretAccessKey,`
/// 换行后 `accountId, bucket` 与 `缺少` 左对齐）。早先顶格回绕，续行会跑到
/// `[` 下面，和真机差一条时间戳的宽度。
pub fn log_box(p: &Painter, rect: Rect, lines: &[String]) {
    p.rect_filled(rect, cr(6), theme::log_bg());
    let inset = 7.0;
    let avail = rect.width() - 14.0;
    let mut y = rect.min.y + 7.0;
    for line in lines {
        // `[HH:MM:SS] ` 前缀：悬挂缩进的宽度就是它的墨迹宽度。
        let (prefix, rest) = match line.find("] ") {
            Some(i) => line.split_at(i + 2),
            None => ("", line.as_str()),
        };
        let mut x0 = rect.min.x + inset;
        let mut first_w = avail;
        if !prefix.is_empty() {
            let pg = p.ctx().fonts_mut(|f| {
                f.layout(
                    prefix.to_owned(),
                    theme::text_mono(11.0),
                    theme::status_warn(),
                    f32::INFINITY,
                )
            });
            let pw = pg.size().x;
            p.galley(pos2(x0, y), pg, theme::status_warn());
            x0 += pw;
            first_w -= pw;
        }
        // 整段按「去掉前缀后的可用宽」排版，然后整体画在 x0：
        // 首行紧跟时间戳，续行左沿也落在 x0 —— 这就是悬挂缩进。
        let g = p.ctx().fonts_mut(|f| {
            f.layout(
                rest.to_owned(),
                theme::text_mono(11.0),
                theme::status_warn(),
                first_w.max(40.0),
            )
        });
        p.galley(pos2(x0, y), g.clone(), theme::status_warn());
        y += g.size().y + 2.0;
    }
}

/// 眼睛图标（显示/隐藏密钥）：**全项目唯一实现**。
///
/// 真机是标准 eye 形：两段贝塞尔合成杏仁轮廓 + 中间实心瞳孔。
/// 早先用"圆环 + 圆点"占位，在 2x 对比里一眼就能看出不是眼睛。
pub fn paint_eye(p: &egui::Painter, center: Pos2, open: bool) {
    use egui::epaint::CubicBezierShape;
    let w = 5.0;
    let h = 3.4;
    let color = theme::text_dim();
    let mk = || egui::epaint::PathStroke::new(1.0, color);
    let (cx, cy) = (center.x, center.y);
    // 上弧：左眼尾 → 眼顶 → 右眼尾
    p.add(CubicBezierShape::from_points_stroke(
        [
            pos2(cx - w, cy),
            pos2(cx - w * 0.45, cy - h),
            pos2(cx + w * 0.45, cy - h),
            pos2(cx + w, cy),
        ],
        false,
        egui::Color32::TRANSPARENT,
        mk(),
    ));
    // 下弧：镜像
    p.add(CubicBezierShape::from_points_stroke(
        [
            pos2(cx + w, cy),
            pos2(cx + w * 0.45, cy + h),
            pos2(cx - w * 0.45, cy + h),
            pos2(cx - w, cy),
        ],
        false,
        egui::Color32::TRANSPARENT,
        mk(),
    ));
    if open {
        p.circle_filled(center, 1.9, color);
    } else {
        // 隐藏态：眼上一条斜杠（真机同款遮挡）
        p.line_segment(
            [pos2(cx - w, cy + h), pos2(cx + w, cy - h)],
            egui::Stroke::new(1.0, color),
        );
    }
}
