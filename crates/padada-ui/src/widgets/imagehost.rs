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
    ih_text_field_reserved(
        ui,
        rect,
        id,
        text,
        placeholder,
        secret,
        if secret { 28.0 } else { 6.0 },
    )
}

/// 输入框文字区：右侧预留 `reserve_right`（与是否掩码解耦）。
///
/// 纵向补偿：字体层用 `FontTweak::y_offset_factor` 把 CJK 字形整体上移了
/// `-TEXT_INK_FACTOR × 字号`（12pt 约 2.6px）。若文字区仍以框心居中，ink 就会
/// 偏上、贴着输入框上边线。把文字区整体下移同样的量，让**墨迹**在框内上下对称。
pub fn field_inner(rect: Rect, reserve_right: f32) -> Rect {
    let dy = -crate::theme::TEXT_INK_FACTOR * crate::theme::size::SUB;
    Rect::from_min_max(
        pos2(rect.min.x + 10.0, rect.min.y + 1.0 + dy),
        pos2(rect.max.x - reserve_right, rect.max.y - 1.0 + dy),
    )
}

fn ih_text_field_reserved(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    text: &mut String,
    placeholder: &str,
    secret: bool,
    reserve_right: f32,
) -> egui::Response {
    let p = ui.painter();
    p.rect_filled(rect, cr(crate::layout::control::RADIUS), theme::bg_input());
    let inner = field_inner(rect, reserve_right);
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
        .font(theme::text_sub())
        .text_color(theme::text())
        .password(secret)
        .hint_text(
            egui::RichText::new(placeholder)
                .font(theme::text_sub())
                .color(theme::text_dim()),
        )
        .desired_width(inner.width());
    let resp = edit.show(&mut child).response.response;
    let focused = resp.has_focus();
    ui.painter().rect_stroke(
        rect,
        cr(crate::layout::control::RADIUS),
        egui::Stroke::new(
            if focused { 1.5 } else { 1.0 },
            if focused {
                theme::border_focus()
            } else {
                theme::border_input()
            },
        ),
        egui::StrokeKind::Inside,
    );
    resp
}

/// 眼睛按钮占用的矩形（唯一几何，测试与命中共用）。
pub fn eye_rect(field: Rect) -> Rect {
    Rect::from_center_size(
        pos2(field.max.x - 16.0, field.center().y),
        Vec2::splat(32.0),
    )
}

/// 带可点击眼睛的密文输入框：显示/隐藏状态仅存于本帧上下文，不落盘。
pub fn ih_secret_field(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    text: &mut String,
    placeholder: &str,
) -> egui::Response {
    let key = id.with("revealed");
    let revealed = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(key))
        .unwrap_or(false);
    let resp = ih_text_field_reserved(ui, rect, id, text, placeholder, !revealed, 32.0);
    let er = ui
        .interact(eye_rect(rect), id.with("eye"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if er.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(key, !revealed));
    }
    paint_eye(
        ui.painter(),
        eye_rect(rect).center(),
        !revealed,
    );
    resp
}

/// 小号按钮（高可指定）：图床展开卡里的「清空 / 保存 / 设为默认」。
///
/// 与 `chip_button` 的区别只有高度：那一个是 26，真机这三个是 20。
pub fn ih_button(ui: &mut Ui, rect: Rect, text: &str, enabled: bool) -> bool {
    ih_button_variant(ui, rect, text, enabled, false)
}

/// `ih_button` 的主按钮变体（蓝底白字；一屏唯一主操作）。
pub fn ih_button_primary(ui: &mut Ui, rect: Rect, text: &str, enabled: bool) -> bool {
    ih_button_variant(ui, rect, text, enabled, true)
}

fn ih_button_variant(ui: &mut Ui, rect: Rect, text: &str, enabled: bool, primary: bool) -> bool {
    // id 必须带位置：同一页现在有多张卡各有一组「清空 / 保存」，
    // 只按文字取 id 会撞车，egui 直接弹 "First use of widget ID" 红条。
    let id = ui
        .scope_id()
        .with((text, rect.min.x as i32, rect.min.y as i32, primary));
    let rect = egui::Rect::from_center_size(rect.center(), vec2(rect.width(), 32.0));
    let resp = ui.interact(rect, id, Sense::click());
    let hovered = resp.hovered() && enabled;
    // CapCap：次按钮 = 白面细描边；主按钮 = 蓝底白字；禁用 = 无底灰字。
    if enabled {
        let radius = cr(crate::layout::control::RADIUS);
        if primary {
            let bg = if hovered { theme::accent_hover() } else { theme::accent() };
            ui.painter().rect_filled(rect, radius, bg);
        } else {
            let bg = if hovered { theme::control_hover() } else { theme::bg_input() };
            ui.painter().rect_filled(rect, radius, bg);
            ui.painter().rect_stroke(
                rect,
                radius,
                egui::Stroke::new(1.0, theme::border_input()),
                egui::StrokeKind::Inside,
            );
        }
    }
    text_ink_centered(
        ui.painter(),
        rect,
        text,
        theme::text_sub(),
        if !enabled {
            theme::text_btn_off()
        } else if primary {
            theme::text_on_accent()
        } else {
            theme::text()
        },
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
        .fonts_mut(|f| f.layout(text.to_owned(), theme::text_caption(), color, f32::INFINITY));
    let ink = galley.mesh_bounds;
    let (pad_l, dot, gap, pad_r, h) = (8.0, 6.0, 4.0, 8.0, 22.0);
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
    theme::mix(bg, fg, a)
}

/// 等宽日志框：深底 + 橙字 + 自动换行（真机展开卡最下面那一块）。
///
/// 换行用的是**悬挂缩进**：续行不顶格，而是对齐到时间戳之后那段文字的起点
/// （真机 `[11:55:59] 缺少必填字段: accessKeyId, secretAccessKey,`
/// 换行后 `accountId, bucket` 与 `缺少` 左对齐）。早先顶格回绕，续行会跑到
/// `[` 下面，和真机差一条时间戳的宽度。
/// 日志内容哈希（长度 + 各字节），用于判断是否需要重新贴底。
fn lines_hash(lines: &[String]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for line in lines {
        for b in line.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h ^= 0xff;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^ lines.len() as u64
}

pub fn log_box(ui: &mut egui::Ui, id: &str, rect: Rect, lines: &[String]) {
    let p = ui.painter();
    p.rect_filled(rect, cr(crate::layout::grid::RADIUS_MD), theme::bg_subtle());
    let inset = 7.0;
    let avail = rect.width() - 14.0;
    // 先排版：悬挂缩进（续行对齐到时间戳之后）。
    let mut rows = Vec::new();
    let mut total = 0.0f32;
    for line in lines {
        let (prefix, rest) = match line.find("] ") {
            Some(i) => line.split_at(i + 2),
            None => ("", line.as_str()),
        };
        let mut pw = 0.0;
        let mut pg = None;
        if !prefix.is_empty() {
            let g = p.ctx().fonts_mut(|f| {
                f.layout(
                    prefix.to_owned(),
                    theme::text_caption_mono(),
                    theme::text_muted(),
                    f32::INFINITY,
                )
            });
            pw = g.size().x;
            pg = Some(g);
        }
        let g = p.ctx().fonts_mut(|f| {
            f.layout(
                rest.to_owned(),
                theme::text_caption_mono(),
                theme::text_secondary(),
                (avail - pw).max(40.0),
            )
        });
        let h = g.size().y + 2.0;
        total += h;
        rows.push((pg, g, pw, h));
    }
    let view_h = (rect.height() - 14.0).max(1.0);
    let max_off = (total - view_h).max(0.0);
    let key = egui::Id::unique(("ih-log-scroll", id));
    let (mut offset, stored_hash): (f32, u64) = ui
        .ctx()
        .data(|d| d.get_temp(key))
        .unwrap_or((max_off, 0));
    // 新日志到达时自动贴底：用整段内容的哈希（行数封顶 64 后仍能识别变化）。
    let hash = lines_hash(lines);
    if hash != stored_hash {
        offset = max_off;
    }
    if max_off > 0.0 && ui.rect_contains_pointer(rect) {
        let delta = ui.input(|i| i.smooth_scroll_delta.y);
        if delta.abs() > 0.0 {
            let next = (offset - delta).clamp(0.0, max_off);
            // 只有 offset 真的变化才消费；到顶/到底继续滚时留给外层页面。
            if (next - offset).abs() > f32::EPSILON {
                offset = next;
                ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
            }
        }
    }
    let clip = ui.painter().with_clip_rect(rect.shrink(1.0));
    let mut y = rect.min.y + 7.0 - offset;
    for (pg, g, pw, h) in rows {
        if y + h >= rect.min.y && y <= rect.max.y {
            if let Some(pg) = pg {
                clip.galley(pos2(rect.min.x + inset, y), pg, theme::text_muted());
            }
            clip.galley(
                pos2(rect.min.x + inset + pw, y),
                g,
                theme::text_secondary(),
            );
        }
        y += h;
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, (offset, hash)));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_reserve_survives_reveal() {
        let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(252.0, 32.0));
        // 明文/密文都必须给眼睛留 28pt，否则长密钥会压住图标。
        let inner = field_inner(rect, 32.0);
        assert_eq!(inner.max.x, rect.max.x - 32.0);
        assert!(inner.max.x < eye_rect(rect).left() + 2.0);
    }

    #[test]
    fn field_inner_biases_down_by_font_tweak() {
        let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(252.0, 32.0));
        let inner = field_inner(rect, 6.0);
        let dy = -crate::theme::TEXT_INK_FACTOR * crate::theme::size::SUB;
        assert!(dy > 0.0);
        assert!((inner.center().y - rect.center().y - dy).abs() < 0.001);
    }

    #[test]
    fn eye_hit_stays_inside_field() {
        let field = Rect::from_min_size(pos2(100.0, 50.0), vec2(252.0, 32.0));
        let eye = eye_rect(field);
        assert!(field.contains(eye.center()), "眼睛中心必须在框内");
        assert!(eye.left() > field.left() + 200.0, "眼睛应贴右端");
        assert!(field.contains_rect(eye), "命中框不能超出输入框");
    }
}
