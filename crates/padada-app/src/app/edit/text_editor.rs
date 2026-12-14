//! 就地文字编辑：输入层与文字本体同字号、同颜色、无外框。
//!
//! 这里**不是**一个"输入框"：Area 透明、无描边、无内边距，TextEdit 的字体与
//! 基准位置和画布上的文字一致，所以双击/新建时看起来就是"光标直接落在那行字里"，
//! 不会再冒出第二个框。编辑期间先把标注自身文字清空（预览不再重复绘制），
//! 提交时再把缓冲区写回。

use padada_core::{AnnotationKind, Rect};
use padada_ui::editor::{self, EditorFrame};
use padada_ui::map::ImageMap;
use padada_ui::theme;
use egui::{Context, Id, Key, Order};

use crate::app::App;

impl App {
    pub(crate) fn text_editor_ui(&mut self, ctx: &Context, frame: &EditorFrame) {
        let Some(editor) = &mut self.text_editor else { return };
        let Some(doc) = &mut self.doc else { return };
        let Some(ann) = doc.get(editor.id) else {
            self.text_editor = None;
            return;
        };
        let Some(anchor) = ann.points.first().copied() else { return };

        let map = ImageMap::new(frame.image_rect.min, frame.spx);
        let pos = map.to_screen(anchor);
        let id = editor.id;
        let field_id = Id::unique(("text-editor-field", id));
        let font_px = ann.font_size;
        let color = ann.color;

        // 屏幕字号 = 标注字号（图片像素）× 显示倍率；颜色同标注。
        let font = (font_px * frame.spx).max(6.0);
        let text_color = theme::to_color(color);

        // 宽度贴着文字长（多留一个光标位），换行的横向滚动交给 TextEdit。
        let text_w = ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                editor.buffer.clone(),
                egui::FontId::proportional(font),
                text_color,
            )
            .size()
            .x
        });
        // 光标另算一格宽度；再多留半格，否则末尾字形会被 TextEdit 的裁剪
        // 矩形切掉半边（实测苹方 "o" 的右半被切）。
        let caret_w = (font * 0.7).max(6.0);
        // 换行只由屏幕右边界决定；可见字框仍按文本实际宽度绘制（box_rect）。
        let max_w = (ctx.content_rect().max.x - pos.x - 8.0).max(caret_w * 2.0);
        let field_w = (text_w + caret_w * 2.0).clamp(caret_w * 2.0, max_w);

        let mut commit = false;
        let mut cancel = false;
        let mut field_rect = None;

        let area = egui::Area::new(Id::unique(("text-editor", id)))
            .order(Order::Foreground)
            .fixed_pos(pos)
            // 输入层不许被拖动：拖动是选字/挪光标，不该把整块浮层搬走。
            .movable(false)
            .show(ctx, |ui| {
                // Area 内的子 Ui 的 max_rect 来自上一帧 Area 的尺寸；如果不先
                // 显式设置宽度，TextEdit 的可用宽度会被压在上一帧的窄宽度里，
                // 组词/中文提交时逐字换行、候选窗跟着逐键下跳（表现为闪烁）。
                // 换行宽度只由 max_w（屏幕边界）决定，视觉上的字框另按文本宽度画。
                ui.set_width(max_w);
                let pointer_down = ui.input(|i| i.pointer.any_down());
                // 输入法组词期间的上屏/取消键会与 IME 事件同帧到达，先保护/吃掉。
                let ime = protect_composition(ui.ctx(), &mut editor.composing);
                // 组词中也要持续持有焦点，否则 IME 候选窗会跟着丢焦点而关闭。
                //
                // 注意：只有在**确实没有焦点**时才能调用 request_focus。
                // egui 0.37 的 request_focus 会置位 interrupt_ime，egui-winit 随即
                // 把 IME 关开一次；组词期间每帧都调会不断打断组词，中文永远上不了屏，
                // 只剩英文/数字能进来。
                let has_focus = ui.memory(|m| m.has_focus(field_id));
                if should_request_focus(pointer_down, has_focus, editor.got_focus, ime) {
                    ui.memory_mut(|m| m.request_focus(field_id));
                }
                let esc = !ime && ui.input(|i| i.key_pressed(Key::Escape));
                // 纯 Enter 留给多行换行 / 输入法选词；Ctrl/Cmd+Enter 才提交。
                let enter =
                    !ime && ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.command);
                let resp = padada_ui::editor::annotation_input(
                    ui,
                    &mut editor.buffer,
                    field_id,
                    font,
                    text_color,
                    field_w,
                )
                .response;
                let field_h = resp.rect.height();

                // 本帧按键是在上面这个 TextEdit 里才写进 buffer 的，所以绿框必须
                // 在**输入处理之后**按新文本重算：否则框永远慢一个字，光标露在框外
                // （用户实测）。框画在更低的 Middle 层，文字（Foreground）压在上面。
                let text_w_now = ui.ctx().fonts_mut(|f| {
                    f.layout_no_wrap(
                        editor.buffer.clone(),
                        egui::FontId::proportional(font),
                        text_color,
                    )
                    .size()
                    .x
                });
                let box_rect = egui::Rect::from_min_size(
                    pos,
                    egui::vec2((text_w_now + caret_w * 2.0).min(max_w), field_h),
                )
                // egui 画光标时会把矩形向四边各扩 1.5px（cursor_rect 里的 expand(1.5)），
                // 框再让 2px 才能把光标整个罩住。
                .expand(2.0);
                field_rect = Some(box_rect);
                let painter = ui.ctx().layer_painter(egui::LayerId::new(
                    Order::Middle,
                    Id::unique(("text-editor-box", id)),
                ));
                painter.rect_filled(box_rect.expand(3.0), 4.0, theme::tile_hover());
                let min = map.to_image(box_rect.min);
                editor::paint_selection_box(
                    &painter,
                    Rect::new(
                        min.x,
                        min.y,
                        box_rect.width() / map.scale,
                        box_rect.height() / map.scale,
                    ),
                    &|p| map.to_screen(p),
                );
                if resp.changed() {
                    // 本帧 TextEdit 的外壳还是旧宽度，补一帧让它按新文本重新布局，
                    // 免得最后一个字被自己的裁剪矩形切掉。
                    ui.ctx().request_repaint();
                }

                if esc {
                    cancel = true;
                } else if enter {
                    commit = true;
                } else if resp.has_focus() {
                    editor.got_focus = true;
                } else if editor.got_focus && !ime {
                    // 拿到过焦点后又丢失（点画布别处 / 窗口失焦）→ 提交。
                    // 组词中焦点抖动不算提交，否则输入法上屏会被打断。
                    commit = true;
                } else if !pointer_down {
                    // 放置文字的那次点击在按下帧创建浮层；同帧请求焦点会被
                    // 这次点击的释放帧清掉（实测输入层永远收不到按键），
                    // 所以等指针抬起后再请求焦点。
                    resp.request_focus();
                }
            });
        // 输入层的可见字框才是“框内/框外”的判定依据；Area 本身为了给 TextEdit
        // 足够的换行宽度而铺到 max_w，不能拿 Area rect 当成点击区。
        editor.rect = field_rect.or(Some(area.response.rect));

        if commit {
            // 统一走 commit_text_buffer：提交/空串清理/撤销快照只有一份实现。
            self.commit_text_buffer();
        } else if cancel {
            // Esc 取消：新建的文字标注直接丢弃；重编辑恢复原文（编辑期间画布上
            // 已临时清空，不能只"放弃修改"）。
            if editor.is_new {
                doc.remove(id);
            } else if let Some(a) = doc.get_mut(id) {
                if let AnnotationKind::Text(t) = &mut a.kind {
                    *t = editor.original.clone();
                }
            }
            self.preview_dirty = true;
            self.text_editor = None;
        }
    }
}

/// 本帧是否需要主动把焦点交给文字输入层。
///
/// 已持有焦点时严禁重新请求：`Memory::request_focus` 会立刻中断 IME 组词。
/// 未拿到过焦点（首次出现）或组词中意外丢焦点时才补一次。
fn should_request_focus(pointer_down: bool, has_focus: bool, got_focus: bool, ime: bool) -> bool {
    !pointer_down && !has_focus && (!got_focus || ime)
}

/// 输入法组词期的保护：组词/上屏那一帧里的 Enter、Esc 不能触发标注的提交或取消。
///
/// 返回 true 表示本帧处于「输入法正在处理」的状态。组词中用 `composing` 跨帧记住，
/// 上屏 `Commit` 只在本帧受保护（同一帧里的回车仍属于输入法）。
fn protect_composition(ctx: &Context, composing: &mut bool) -> bool {
    ctx.input_mut(|input| {
        let mut protected = *composing;
        for event in &input.events {
            match event {
                egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => {
                    protected = true;
                    *composing = !text.is_empty();
                }
                egui::Event::Ime(egui::ImeEvent::Commit(_)) => {
                    protected = true;
                    *composing = false;
                }
                _ => {}
            }
        }
        if protected {
            input.events.retain(|ev| {
                !matches!(
                    ev,
                    egui::Event::Key {
                        key: Key::Enter | Key::Escape,
                        ..
                    }
                )
            });
        }
        protected
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, ImeEvent, Modifiers, RawInput};

    fn key_event(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// 中文上屏：组词帧吃掉回车、上屏帧保留文字、焦点不丢、仍是单行。
    /// 一条覆盖「组合 / 提交 / 光标」三件事，防止候选窗上屏时误提交或丢焦点。
    #[test]
    fn chinese_commit_keeps_focus_and_one_row() {
        let ctx = Context::default();
        let mut buffer = String::new();
        let mut composing = false;
        let field = Id::unique("test-ime");
        let enter = key_event(Key::Enter, Modifiers::NONE);
        let preedit = Event::Ime(ImeEvent::Preedit {
            text: "zhongwen".into(),
            active_range_chars: None,
        });
        let commit = Event::Ime(ImeEvent::Commit("中文".into()));
        let mut got_focus = false;
        for (n, events) in [
            vec![],
            vec![preedit],
            vec![enter, commit],
            vec![Event::Text("ABC".into())],
        ]
        .into_iter()
        .enumerate()
        {
            let mut out = ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let protected = protect_composition(ui.ctx(), &mut composing);
                    assert_eq!(protected, n == 1 || n == 2);
                    let has_focus = ui.memory(|m| m.has_focus(field));
                    if should_request_focus(false, has_focus, got_focus, protected) {
                        ui.memory_mut(|m| m.request_focus(field));
                    }
                    let result = editor::annotation_input(
                        ui,
                        &mut buffer,
                        field,
                        20.0,
                        egui::Color32::WHITE,
                        32.0,
                    );
                    assert!(result.response.has_focus(), "frame {n}: 焦点丢失");
                    got_focus = true;
                    assert_eq!(result.galley.rows.len(), 1, "frame {n}: 不该换行");
                    // 光标停在末尾，没有丢字。
                    assert_eq!(
                        result.cursor_range.map(|r| r.primary.index.0),
                        Some(buffer.chars().count()),
                        "frame {n}: 光标应在末尾"
                    );
                },
            );
            out.textures_delta.clear();
            let ime = out.platform_output.ime.expect("应请求 IME");
            // 组词/上屏期间绝不能要求后端中断 IME，否则每帧关开一次组词永远结束不了。
            if n > 0 {
                assert!(
                    !ime.should_interrupt_composition,
                    "frame {n}: 已持有焦点时不应打断 IME 组词"
                );
            }
        }
        assert_eq!(buffer, "中文ABC");
        assert!(!composing);
    }

    /// 组词期间的提交键（Ctrl/Cmd+Enter）与取消键（Esc）必须被吃掉；
    /// 上屏后的下一帧恢复可见，提交/取消照常。
    #[test]
    fn ime_composition_swallows_commit_and_cancel_keys() {
        let ctx = Context::default();
        let mut composing = false;

        // 组词中：Ctrl+Enter 与 Esc 都应被 protect_composition 移除。
        let mut out = ctx.run_ui(
            RawInput {
                events: vec![
                    Event::Ime(ImeEvent::Preedit {
                        text: "ni".into(),
                        active_range_chars: None,
                    }),
                    key_event(Key::Enter, Modifiers::COMMAND),
                    key_event(Key::Escape, Modifiers::NONE),
                ],
                ..Default::default()
            },
            |ui| {
                assert!(protect_composition(ui.ctx(), &mut composing));
                assert!(composing);
                assert!(!ui.input(|i| i.key_pressed(Key::Enter)), "组词中不应提交");
                assert!(!ui.input(|i| i.key_pressed(Key::Escape)), "组词中不应取消");
            },
        );
        out.textures_delta.clear();

        // 上屏帧：本帧仍受保护（同帧回车属于输入法），组词状态结束。
        let mut out = ctx.run_ui(
            RawInput {
                events: vec![
                    Event::Ime(ImeEvent::Commit("你".into())),
                    key_event(Key::Enter, Modifiers::COMMAND),
                ],
                ..Default::default()
            },
            |ui| {
                assert!(protect_composition(ui.ctx(), &mut composing));
                assert!(!composing);
                assert!(!ui.input(|i| i.key_pressed(Key::Enter)));
            },
        );
        out.textures_delta.clear();

        // 组词结束后：Ctrl+Enter 恢复可见，可以正常提交。
        let mut out = ctx.run_ui(
            RawInput {
                events: vec![key_event(Key::Enter, Modifiers::COMMAND)],
                ..Default::default()
            },
            |ui| {
                assert!(!protect_composition(ui.ctx(), &mut composing));
                assert!(ui.input(|i| i.key_pressed(Key::Enter)));
            },
        );
        out.textures_delta.clear();
    }

    #[test]
    fn focus_only_requested_when_missing() {
        assert!(should_request_focus(false, false, false, false));
        assert!(should_request_focus(false, false, true, true));
        assert!(!should_request_focus(false, true, true, true), "组词中已持焦点不应重请求");
        assert!(!should_request_focus(false, true, false, false));
        assert!(!should_request_focus(true, false, false, false), "指针按下时交给点击/释放帧");
        assert!(!should_request_focus(false, false, true, false), "丢焦点是提交信号");
    }

    /// 取消：Esc 在非组词状态下不被过滤，由上层取消编辑并恢复原文。
    #[test]
    fn escape_cancels_when_not_composing() {
        let ctx = Context::default();
        let mut composing = false;
        let mut out = ctx.run_ui(
            RawInput {
                events: vec![key_event(Key::Escape, Modifiers::NONE)],
                ..Default::default()
            },
            |ui| {
                assert!(!protect_composition(ui.ctx(), &mut composing));
                assert!(ui.input(|i| i.key_pressed(Key::Escape)));
            },
        );
        out.textures_delta.clear();
        assert!(!composing);
    }

    /// 标注输入层放在 `Area` 里时，Area 的上一帧尺寸不能把 TextEdit 的换行宽度压窄：
    /// 组词/中文提交必须保持在单行，候选窗才不会逐键换行下跳。
    #[test]
    fn area_keeps_ime_composition_on_one_line() {
        let ctx = Context::default();
        let field = Id::unique("test-ime-area-field");
        let mut buffer = String::new();
        let mut rows = 0;
        let mut frame = |events: Vec<Event>| {
            let mut out = ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::Area::new(Id::unique("test-ime-area"))
                        .order(Order::Foreground)
                        .fixed_pos(egui::pos2(40.0, 40.0))
                        .movable(false)
                        .show(ui.ctx(), |ui| {
                            ui.set_width(600.0);
                            let result = editor::annotation_input(
                                ui,
                                &mut buffer,
                                field,
                                20.0,
                                egui::Color32::WHITE,
                                600.0,
                            );
                            result.response.request_focus();
                            rows = result.galley.rows.len();
                        });
                },
            );
            out.textures_delta.clear();
        };
        frame(vec![]);
        frame(vec![
            Event::Ime(ImeEvent::Preedit {
                text: "zhongwen".into(),
                active_range_chars: None,
            }),
            Event::Ime(ImeEvent::Commit("中文".into())),
        ]);
        assert_eq!(buffer, "中文");
        assert_eq!(rows, 1, "组词/提交不应被上一帧 Area 宽度压成竖排");
    }
}
