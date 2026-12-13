//! 自绘滚动条：绘制与命中共用同一份几何。

use egui::{pos2, vec2, Painter, Rect, Sense, Ui};

use crate::theme::{self, cr};

/// 滚动条抓取点的存储 id（同一时刻可能有多个滚动条）。
pub fn grab_id(track: Rect) -> egui::Id {
    egui::Id::unique((
        "padada-scrollbar-grab",
        track.min.x as i32,
        track.min.y as i32,
        track.width() as i32,
        track.height() as i32,
    ))
}

pub fn scrollbar_thumb(
    track: Rect,
    offset_y: f32,
    content_h: f32,
    view_h: f32,
) -> Option<Rect> {
    if content_h <= view_h + 0.5 {
        return None;
    }
    let ratio = (view_h / content_h).clamp(0.0, 1.0);
    let h = (track.height() * ratio).max(crate::layout::content::SCROLLBAR_MIN_H);
    let travel = (track.height() - h).max(0.0);
    let max_off = (content_h - view_h).max(1.0);
    let t = (offset_y / max_off).clamp(0.0, 1.0);
    let y = track.min.y + travel * t;
    Some(Rect::from_min_size(pos2(track.min.x, y), vec2(track.width(), h)))
}

/// 滚动条的鼠标交互：返回"这一帧应该滚到的偏移"。
///
/// 规则与 macOS 一致：
/// ① 按住滑块拖动 → 1:1 跟手（抓取点相对滑块的位置保持不变）
/// ② 点轨道空白 → 直接跳到点击处（不做翻页动画，省得再引入一条动画状态）
pub fn scrollbar_interact(
    ui: &mut Ui,
    track: Rect,
    offset_y: f32,
    content_h: f32,
    view_h: f32,
) -> Option<f32> {
    let thumb = scrollbar_thumb(track, offset_y, content_h, view_h)?;
    let resp = ui.interact(
        track,
        ui.scope_id().with("padada-scrollbar"),
        Sense::click_and_drag(),
    );
    // **点轨道要能跳**：单击是「按下 + 抬起」两个事件，抬起那一帧
    // `is_pointer_button_down_on()` 已经是 false、`dragged()` 也是 false，
    // 只有 `clicked()` 为真。旧写法在这里直接 return None，于是点滚动条
    // 完全没反应（只能拖、不能点）。
    let clicked = resp.clicked();
    let holding = resp.is_pointer_button_down_on() || resp.dragged();
    if !holding && !clicked {
        return None;
    }
    // **只吃左键**：`is_pointer_button_down_on` 不区分按键，右键按住轨道
    // 也会被当成拖动（右键本该什么都不做——原版 NSScroller 就是只认左键）。
    if holding && !ui.input(|i| i.pointer.primary_down()) && !clicked {
        return None;
    }
    let pos = ui.input(|i| i.pointer.interact_pos())?;
    let travel = (track.height() - thumb.height()).max(0.0);
    let max_off = (content_h - view_h).max(1.0);
    // 抓取点：按住时记一次，之后一直用，避免滑块"跳"到指针中心。
    // id 必须带 track 几何：全项目单例会在两个滚动条同时存在时串状态。
    let grab_key = grab_id(track);
    let grab: f32 = if resp.drag_started() || resp.clicked() {
        let g = if thumb.contains(pos) {
            (pos.y - thumb.min.y).clamp(0.0, thumb.height())
        } else {
            thumb.height() / 2.0
        };
        ui.ctx().data_mut(|d| d.insert_temp(grab_key, g));
        g
    } else {
        ui.ctx()
            .data(|d| d.get_temp::<f32>(grab_key))
            .unwrap_or(thumb.height() / 2.0)
    };
    let y = (pos.y - grab).clamp(track.min.y, track.min.y + travel);
    let t = if travel > 0.0 { (y - track.min.y) / travel } else { 0.0 };
    Some(t * max_off)
}

fn visual_thumb(track: Rect, thumb: Rect, hot: bool) -> Rect {
    if hot {
        let w = (track.width() + 2.0).min(12.0).max(thumb.width());
        Rect::from_min_max(
            egui::pos2(thumb.max.x - w, thumb.min.y),
            egui::pos2(thumb.max.x, thumb.max.y),
        )
    } else {
        thumb
    }
}

pub fn paint_scrollbar(
    painter: &Painter,
    track: Rect,
    offset_y: f32,
    content_h: f32,
    view_h: f32,
) {
    paint_scrollbar_state(painter, track, offset_y, content_h, view_h, false);
}

/// 带悬停/拖动反馈的滚动条绘制（规范 3.5：常态 4pt，悬停扩到 6pt）。
pub fn paint_scrollbar_state(
    painter: &Painter,
    track: Rect,
    offset_y: f32,
    content_h: f32,
    view_h: f32,
    hot: bool,
) {
    // 内容装得下就整条不画（真机通用页没有滚动条）。
    if content_h <= view_h + 0.5 {
        return;
    }
    // 真机实测（工具栏页，需滚动）：轨道 x 732..742、y 93..536，色 (46,48,55)；
    // 滑块同宽、色 (162,163,167)，高 = 视口 × 内容比。
    // 三点关键：① 有轨道（比面板底亮一档）② **常显**、不淡出
    // ③ **不占位** —— 卡右边界任何页面都是 723，滚动条浮在右侧留白里。
    painter.rect_filled(
        track,
        cr(crate::layout::content::SCROLLBAR_RADIUS),
        theme::scroll_track(),
    );
    let Some(r) = scrollbar_thumb(track, offset_y, content_h, view_h) else {
        return;
    };
    // 悬停/拖动时比轨道宽 2pt（以右沿为锚，向左扩），绝不能比常态细。
    let r = visual_thumb(track, r, hot);
    painter.rect_filled(
        r,
        cr(crate::layout::content::SCROLLBAR_RADIUS),
        if hot {
            theme::scroll_thumb_hover()
        } else {
            theme::scroll_thumb()
        },
    );
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumb_uses_real_viewport_not_track_height() {
        let track = Rect::from_min_size(pos2(0.0, 0.0), vec2(11.0, 434.0));
        // 视口比 track 高 10（底边留给滚动条），旧实现传 track.height 会让滑块偏长。
        let by_track = scrollbar_thumb(track, 0.0, 868.0, 434.0).unwrap();
        let by_view = scrollbar_thumb(track, 0.0, 868.0, 444.0).unwrap();
        assert!(by_view.height() > by_track.height());
        assert!((by_view.height() / track.height() - 444.0 / 868.0).abs() < 0.02);
    }

    #[test]
    fn hover_thumb_never_shrinks() {
        let track = Rect::from_min_size(pos2(0.0, 0.0), vec2(8.0, 400.0));
        let thumb = Rect::from_min_size(pos2(0.0, 10.0), vec2(8.0, 80.0));
        let hot = visual_thumb(track, thumb, true);
        assert_eq!(thumb.width(), 8.0);
        assert!(hot.width() > thumb.width(), "hover 应加粗，不能缩成 6pt");
        assert_eq!(hot.max.x, thumb.max.x, "以右沿为锚");
        assert_eq!(visual_thumb(track, thumb, false), thumb);
    }

    #[test]
    fn grab_ids_are_unique_per_track() {
        let a = Rect::from_min_size(pos2(700.0, 90.0), vec2(11.0, 440.0));
        let b = Rect::from_min_size(pos2(300.0, 90.0), vec2(11.0, 440.0));
        assert_ne!(grab_id(a), grab_id(b));
        assert_eq!(grab_id(a), grab_id(a));
    }

    #[test]
    fn thumb_hidden_when_content_fits() {
        let track = Rect::from_min_size(pos2(0.0, 0.0), vec2(11.0, 434.0));
        assert!(scrollbar_thumb(track, 0.0, 400.0, 434.0).is_none());
    }
}
