//! 一帧的准备：预览烘焙、画布/选区映射、构建并绘制 EditorView。

use std::time::Duration;

use padada_core::{Annotation, AnnotationKind, Rect, Tool};
use padada_ui::editor::{self, EditorView};
use padada_ui::map::ImageMap;
use egui::{pos2, Color32, Key, Ui};

use super::super::preview::{overlay_annotations, plan_preview_bake, PreviewBake};
use super::super::selection::selection_bounds;
use super::ShownEdit;
use crate::app::{App, Drag};

impl App {
    pub(super) fn view_edit_frame(&mut self, ui: &mut Ui) -> Option<ShownEdit> {
        let ctx = ui.ctx().clone();
        // 水印预览纹理：启用且已有图片时按需上传一次（路径变化会清空重传）。
        if self.settings.watermark.enabled && self.watermark_tex.is_none() {
            if let Some(img) = self.watermark_image.as_ref() {
                self.watermark_tex = Some(padada_ui::tex::upload(&ctx, "watermark", img));
            }
        }
        // 拖动结束（松手 / Esc / 切窗口）后，下一帧第一件事就是把标注烘回纹理。
        self.sync_live_annotations();
        // 撤销/重做改了标注数量时，叠加层记录的那组 id 已不可信：先收尾重烘。
        if !self.live_annotations.is_empty() {
            let n_now = self.doc.as_ref().map(|d| d.annotations.len()).unwrap_or(0);
            if n_now != self.baked {
                self.live_annotations.clear();
                self.live_bake_pending = true;
                self.preview_dirty = true;
            }
        }
        // 必须先重建预览纹理再绘制：放在帧尾会让本帧画到已释放的旧纹理，
        // CPU 光栅找不到纹理会把整块选区画成白色（用户看到的“全屏一闪”）。
        // 兜底：指针已经抬起但 active_id 还挂着，说明松开帧的收尾被跳过
        // （快速连画时偶发），下一笔会被当成"还在拖拽"吞掉。这里强制清掉。
        if self.active_id.is_some()
            && !ctx.input(|i| i.pointer.primary_down() || i.pointer.primary_released())
        {
            self.active_id = None;
            self.preview_dirty = true;
        }
        // 本帧要不要重烘预览。判定集中在 plan_preview_bake，便于回归测试。
        //
        // 拖动中的标注由矢量叠加实时绘制，这时**绝不按 preview_dirty 逐帧重烘**：
        // 一次烘焙 = 整图光栅（3072×1920 实测 6.4ms）+ 整图 Triangle 重采样
        // （1201×801→1208×808 实测 130ms+）+ 24MB 纹理上传，鼠标一动就是
        // 每帧上百毫秒，手感就是"拖不动"。只在进入/退出拖动时各烘一次：
        // 进入时把它们从纹理里拿掉（否则旧位置留残影），退出时烘回去。
        let n = self.doc.as_ref().map(|d| d.annotations.len()).unwrap_or(0);
        let has_pending = n > self.baked;
        let pending_effect = has_pending
            && self.doc.as_ref().is_some_and(|d| {
                d.annotations[self.baked.min(n)..].iter().any(|a| {
                    matches!(
                        a.kind,
                        AnnotationKind::Mosaic
                            | AnnotationKind::Blur
                            | AnnotationKind::Spotlight
                            | AnnotationKind::Image
                            | AnnotationKind::Magnifier
                    )
                })
            });
        let live = !self.live_annotations.is_empty();
        let plan = plan_preview_bake(
            self.preview_dirty,
            live,
            self.live_bake_pending,
            has_pending,
            pending_effect,
            self.active_id.is_some(),
            self.preview_last.elapsed() < Duration::from_millis(150),
        );
        // A clean screenshot texture can stay on the GPU throughout a shape-only edit.
        // Image identity matters: crop and undo may replace the base without changing the count.
        let vector_only = !self.beautify_main_dirty
            && (self.preview_dirty || self.live_bake_pending)
            && self.preview_base.upgrade().is_some_and(|base| {
                self.doc.as_ref().is_some_and(|doc| {
                    std::sync::Arc::ptr_eq(&base, &doc.image)
                        && crate::app::output::vector_shape_preview(doc)
                })
            });
        let plan = if self.beautify_main_dirty {
            PreviewBake::Now
        } else if vector_only {
            if self.beautify_panel && self.preview_dirty && !live {
                self.invalidate_beautify_preview_base();
            }
            self.preview_dirty = false;
            self.live_bake_pending = false;
            PreviewBake::Skip
        } else {
            plan
        };
        match plan {
            PreviewBake::Skip => {}
            PreviewBake::Defer => ctx.request_repaint_after(Duration::from_millis(16)),
            PreviewBake::Now => {
                self.rebuild_preview(&ctx);
                self.preview_last = std::time::Instant::now();
            }
        }
        if live {
            // 拖动中的像素变化由叠加层负责；纹理保持拖动开始时的内容。
            self.preview_dirty = false;
        }
        // 预览图缩放：Ctrl+滚轮、Ctrl+= / Ctrl+-、Ctrl+0 复位。
        let (zoom_in, zoom_out, zoom_reset, wheel) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (
                cmd && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)),
                cmd && i.key_pressed(Key::Minus),
                cmd && i.key_pressed(Key::Num0),
                // 只有 Ctrl+滚轮才缩放：裸滚轮留给「滚动画布」，
                // 两件事抢同一个手势就会互相打架（对齐 CapCap 的滚动视图语义）。
                if cmd { i.smooth_scroll_delta.y } else { 0.0 },
            )
        });
        if zoom_reset {
            self.canvas_zoom = 1.0;
        }
        if zoom_in {
            self.canvas_zoom =
                (self.canvas_zoom * 1.2).min(padada_ui::editor::ZOOM_MAX);
        }
        if zoom_out {
            self.canvas_zoom =
                (self.canvas_zoom / 1.2).max(padada_ui::editor::ZOOM_MIN);
        }
        if wheel != 0.0 {
            self.canvas_zoom = (self.canvas_zoom * (1.0 + wheel * 0.0015))
                .clamp(padada_ui::editor::ZOOM_MIN, padada_ui::editor::ZOOM_MAX);
        }
        let handling_capture_drag = self.drag.is_capture_adjustment();
        if matches!(self.drag, Drag::ResizingSelection { .. } | Drag::MovingSelection { .. })
            && self.text_editor.is_none()
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.go_hidden(&ctx);
            return None;
        }
        let full = ui.max_rect();
        self.update_canvas_pan(&ctx, full);
        // 注意：窗口点选（带投影）时 self.frozen 可能是裁剪后的文档图，
        // 用它当“冻结帧尺寸”会把窗口画布映射到整屏，比例尺错掉。
        // 冻结帧纹理始终是整屏，尺寸只认它。
        // 冻结帧像素尺寸以 app 记下来的为准：进编辑器后 CPU 像素与纹理都会释放，
        // 从这里读纹理尺寸会在"整屏直进编辑器"那条路上拿到 None，整张画布的
        // 坐标映射随之退化（表现为画面按 2x 铺出来、位置也偏）。
        let capture_pixels = self.capture_pixels.or_else(|| {
            self.frozen_tex
                .as_ref()
                .map(|t| (t.size()[0] as u32, t.size()[1] as u32))
        });
        let capture_map = capture_pixels.map(|pixels| ImageMap::from_rect(full, pixels));
        // 画布实际画在哪：与 UI 用同一个 canvas_layout 算式（缩放、平移都在里面）。
        // 指针 → 冻结帧像素必须走这张图，否则缩放之后画面缩了、虚线框的命中区
        // 还停在原处，表现就是「缩小后鼠标定位不到边框、也拖不大」。
        // 拖动/缩放选区时，画面必须钉在**按下那一刻**的选区上：
        // 否则选区每帧变大→画布按 canvas_layout 重新居中/缩放→边框被画面越推越远，
        // 手感就是「缩小之后拖不动」。
        let drag_anchor = match self.drag {
            Drag::ResizingSelection { original, .. } | Drag::MovingSelection { original, .. } => {
                Some(original)
            }
            _ => None,
        };
        let canvas_sel = drag_anchor.or(self.selection);
        let canvas_map = match (capture_pixels, canvas_sel, self.doc.as_ref()) {
            (Some(pixels), Some(sel), Some(doc)) => {
                let (dw, dh) = doc.size();
                let preferred = ImageMap::from_rect(full, pixels).rect_to_screen(sel);
                let (frozen_rect, _, _) = padada_ui::editor::frozen_rect_on_screen(
                    Some(preferred),
                    (dw, dh),
                    pixels,
                    sel,
                    self.canvas_zoom,
                    full,
                    self.canvas_offset,
                );
                Some(ImageMap::from_rect(frozen_rect, pixels))
            }
            _ => None,
        };
        let shifted_capture_map = canvas_map.or_else(|| {
            capture_pixels.map(|pixels| ImageMap::from_rect(full.translate(self.canvas_offset), pixels))
        });
        let drag_original = shifted_capture_map.and_then(|map| self.update_capture_drag(&ctx, map));
        // 调整截图绿框期间实时预览需要整屏冻结帧；整屏选区进编辑器时会释放它，
        // 这里在第一次拖框时补传一次，避免扩大选区时新增区域只能画黑底。
        let frame_adjust = matches!(
            self.drag,
            Drag::ResizingFrame { .. }
                | Drag::MovingSelection { .. }
                | Drag::ResizingSelection { .. }
        );
        if frame_adjust && self.frozen_tex.is_none() {
            if let Some(frozen) = self.frozen.as_ref() {
                self.frozen_tex = Some(padada_ui::tex::upload(&ctx, "frozen", frozen.as_ref()));
            }
        }
        let doc_size = self.doc.as_ref().map(|d| d.size());
        let frame_preview_parts = if frame_adjust {
            let frozen_size = self
                .frozen
                .as_ref()
                .map(|f| f.dimensions())
                .or(self.capture_pixels)
                .or(doc_size);
            frozen_size.and_then(|frozen_size| {
                let (old_selection, new_selection) = match self.drag {
                    Drag::ResizingFrame { .. } => {
                        let old = self.selection.unwrap_or_else(|| match doc_size {
                            Some((dw, dh)) => Rect::new(0.0, 0.0, dw as f32, dh as f32),
                            None => Rect::new(0.0, 0.0, frozen_size.0 as f32, frozen_size.1 as f32),
                        });
                        let new = self
                            .frame_crop
                            .map(|crop| {
                                super::super::input::frame_crop_abs(old, crop, frozen_size)
                            })
                            .unwrap_or(old);
                        (old, new)
                    }
                    Drag::MovingSelection { original, .. }
                    | Drag::ResizingSelection { original, .. } => {
                        (original, self.selection.unwrap_or(original))
                    }
                    _ => return None,
                };
                Some((old_selection, new_selection, frozen_size))
            })
        } else {
            None
        };
        let frame_adjust_preview_active = frame_preview_parts.is_some();
        let (Some((tex_handle, uv)), Some((w, h))) = (
            self.preview_tex.clone(),
            self.doc.as_ref().map(|d| d.size()),
        ) else {
            self.go_hidden(&ctx);
            return None;
        };

        let drafting = self
            .active_id
            .and_then(|id| self.doc.as_ref().and_then(|d| d.get(id)));
        // 文字就地编辑时框不画在标注上：编辑期间标注文字被临时清空，
        // `bounds()` 会塌成 0。改由输入层的屏幕矩形反算图像坐标（见下），
        // 绿框因此会跟着输入内容变宽，而不是消失。
        let selected_frames: Vec<(u64, Rect)> = if self.text_editor.is_some() {
            Vec::new()
        } else {
            let ids: Vec<u64> = if self.multi.is_empty() {
                self.selected.into_iter().collect()
            } else {
                self.multi.iter().copied().collect()
            };
            ids.iter()
                .filter_map(|id| {
                    self.doc
                        .as_ref()
                        .and_then(|d| d.get(*id))
                        .map(|a| (*id, a.bounds()))
                })
                .collect()
        };
        let hover_bounds = if self.hover != self.selected {
            self.hover
                .and_then(|id| self.doc.as_ref().and_then(|d| d.get(id)))
                .map(|a| a.bounds())
        } else {
            None
        };
        
        let can_undo = self.doc.as_ref().map(|d| d.can_undo()).unwrap_or(false);
        let can_redo = self.doc.as_ref().map(|d| d.can_redo()).unwrap_or(false);

        let painter = ui.painter_at(full);

        // 浮动编辑（padada 流程）：画布就地贴在选区上；历史图再编辑没有冻结帧，
        // 走原来的居中自适应布局。
        // 拖动虚线框时，截图停在按下时的位置；只有绿框跟指针走。
        let dragging_frame = matches!(
            self.drag,
            Drag::MovingSelection { .. } | Drag::ResizingSelection { .. }
        );
        let content_sel = if dragging_frame {
            drag_original.or(self.selection)
        } else {
            self.selection
        };
        let capture_rect = capture_map
            .zip(content_sel)
            .map(|(map, sel)| map.rect_to_screen(sel));
        // 虚线框必须和画布同一坐标空间（含缩放/平移），否则缩小后一拖，
        // 框会跳到未缩放时的位置上，看起来就是「边框飞走、拖不动」。
        // `canvas_map` 已经把 `canvas_offset` 算进 `frozen_rect`，而 UI 侧
        // `selection_frame` 会再 `.translate(canvas_offset)` 一次——这里先减掉，
        // 否则平移画布后拖绿框，边框会按两倍偏移飞走。
        let frame_rect = if dragging_frame {
            canvas_map.zip(self.selection).map(|(map, sel)| {
                map.rect_to_screen(sel).translate(-self.canvas_offset)
            })
        } else {
            None
        };
        let drag_preview = if dragging_frame {
            None
        } else {
            (|| {
            let (pixel_w, pixel_h) = capture_pixels?;
            let selection = self.selection?;
            let original = drag_original?;
            let frozen = self.frozen_tex.as_ref()?;
            let uv = padada_ui::map::selection_uv(selection, (pixel_w, pixel_h));
            let original_preview_rect = self.doc.as_ref()
                .filter(|doc| !doc.annotations.is_empty())
                .and(shifted_capture_map)
                .map(|map| map.rect_to_screen(original));
            Some(editor::CaptureDragPreview { frozen, uv, original_preview_rect })
        })()
        };
        let image_size = if dragging_frame {
            (w, h)
        } else if let (Some(_), Some(sel)) = (&drag_preview, self.selection) {
            (sel.w.round() as u32, sel.h.round() as u32)
        } else {
            (w, h)
        };

        // 背景：冻结帧压暗（无冻结帧时纯黑）。
        // 注意：**不能**给纹理 tint 传黑色——egui 的纹理会乘以 tint 的 rgb，
        // 黑色 tint 会把整张冻结帧乘成纯黑（旧实现就是黑屏）。
        // 正确做法：原色画图，再叠一层半透明黑。
        // 选区贴满整屏时，底图会完全盖住冻结帧和压暗层：这两层每帧要各画
        // 一次 5.9M 像素（4K 下 10–20ms），纯属白费。整屏时直接跳过。
        let covers_full = !self.settings.beautify.enabled
            && capture_rect
                .map(|r| {
                    r.min.x <= full.min.x + 1.0
                        && r.min.y <= full.min.y + 1.0
                        && r.max.x >= full.max.x - 1.0
                        && r.max.y >= full.max.y - 1.0
                })
                .unwrap_or(false);
        if covers_full && !frame_adjust_preview_active {
            // 底图完全盖住整屏，什么背景都不用画；
            // 但拖框预览时新框可能缩小，仍需先铺整屏冻结帧作底，避免露出残影。
        } else if let Some(bg) = &self.frozen_tex {
            painter.image(
                bg.id(),
                full,
                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painter.rect_filled(full, egui::CornerRadius::ZERO, Color32::from_black_alpha(140));
        } else {
            painter.rect_filled(full, egui::CornerRadius::ZERO, padada_ui::theme::bg_window());
        }

        // 非 100% 时底部提示换成倍率，并说明怎么复位（Ctrl+0）。
        // i18n::tr 只接受 'static 文案，倍率是动态数字，所以这里按语言分支。
        let zoom_hint: Option<String> = if (self.canvas_zoom - 1.0).abs() > 0.001 {
            let pct = self.canvas_zoom * 100.0;
            Some(match self.settings.lang {
                padada_core::i18n::Lang::Zh => {
                    format!("缩放 {pct:.0}% · Ctrl+0 复位 · Esc 取消")
                }
                padada_core::i18n::Lang::En => {
                    format!("Zoom {pct:.0}% · Ctrl+0 to reset · Esc to cancel")
                }
            })
        } else {
            self.workflow_hint.clone()
        };
        // 叠加层 = 尚未烘进纹理的后缀标注 + 正在拖动、被烘焙排除的标注。
        let pending: Vec<&Annotation> = self
            .doc
            .as_ref()
            .map(|d| overlay_annotations(d, self.baked, &self.preview_excluded))
            .unwrap_or_default();
        let wm_effective = self.effective_watermark();
        let watermark = if wm_effective.enabled {
            let wm = &wm_effective;
            let image = self.watermark_tex.as_ref().map(|tex| {
                (
                    tex.id(),
                    self.watermark_image
                        .as_ref()
                        .map(|img| img.dimensions())
                        .unwrap_or((1, 1)),
                )
            });
            let text_size =
                padada_core::export::overlay_text_extent(&wm.text, wm.font_size, true);
            (!wm.text.trim().is_empty() || image.is_some()).then(|| editor::WatermarkPreview {
                text: &wm.text,
                image,
                position: wm.position,
                opacity: wm.opacity,
                margin: wm.margin,
                font_size: wm.font_size,
                text_size,
            })
        } else {
            None
        };
        // 拖动标注时算对齐参考线：只比较「正在拖的这组」与「其它标注 + 画布」。
        // 条件里的 `primary_down` 让松手帧立刻消失，避免参考线残留一帧。
        let guides = match (&self.drag, self.doc.as_ref()) {
            (Drag::MovingAnnotations { ids, .. }, Some(doc))
                if self.tool == Tool::Select && ctx.input(|i| i.pointer.primary_down()) =>
            {
                selection_bounds(doc, ids).map(|moving| {
                    let others = doc
                        .annotations
                        .iter()
                        .filter(|a| !ids.contains(&a.id))
                        .map(Annotation::bounds);
                    padada_core::alignment::nearest(moving, doc.bounds(), others)
                })
            }
            _ => None,
        };
        let beautify_preview = if self.settings.beautify.enabled
            && frame_preview_parts.is_none()
            && !dragging_frame
        {
            self.beautify_canvas_tex
                .as_ref()
                .zip(self.beautify_canvas_layout)
                .map(|(tex, (output_size, content_offset))| editor::BeautifyPreview {
                    texture: editor::CanvasTexture {
                        id: tex.id(),
                        uv: egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    },
                    output_size,
                    content_offset,
                })
        } else {
            None
        };
        let view = EditorView {
            guides,
            texture: editor::CanvasTexture { id: tex_handle.id(), uv },
            beautify: beautify_preview,
            // 未选中标注时保留 8 手柄微调选区；拖动草稿或已松开时显示手柄。
            // 与边沿光标共用 `frame_adjustable`，避免两处条件不一致。
            frame_editable: self.frame_adjustable(),
            image_size,
            capture_drag: drag_preview,
            canvas_offset: self.canvas_offset,
            zoom: self.canvas_zoom,
            hand_tool: self.hand_tool,
            preferred_rect: capture_rect,
            frame_rect,
            frame_crop: self.frame_crop,
            frame_preview: frame_preview_parts.map(
                |(old_selection, new_selection, frozen_size)| editor::FrameAdjustPreview {
                    frozen: self.frozen_tex.as_ref(),
                    frozen_size,
                    old_selection,
                    new_selection,
                },
            ),
            toolbar: &self.settings.toolbar,
            shortcuts: &self.settings.tool_shortcuts,
            mac: cfg!(target_os = "macos"),
            tool: self.tool,
            color: self.color,
            width: self.width,
            font_size: self.font_size,
            text_editing: self.text_editor.as_ref().map(|e| e.id),
            block: self.block,
            magnifier_zoom: self.magnifier_zoom,
            filled: self.filled,
            dash: self.dash,
            bold: self.bold,
            rounded: self.rounded,
            outline: self.outline,
            sketch: self.sketch,
            can_undo,
            can_redo,
            drafting,
            pending: &pending,
            selected: self.selected,
            selected_tool: self
                .doc
                .as_ref()
                .and_then(|d| self.selected.and_then(|id| d.get(id)))
                .and_then(|a| a.kind.tool()),
            hover_bounds,
            crop_draft: self.crop_draft,
            emoji: &self.emoji,
            recording: self.recorder.is_some(),
            lang: self.settings.lang,
            eyedropper: self.eyedropper,
            color_panel: self.color_panel,
            // 全局 Toast 视口负责所有模式，画布内不再重复绘制。
            toast: None,
            scale_hint: zoom_hint,
            watermark,
            credential_mode: self.credential_mode,
            credential_watermark: self.credential_watermark,
        };
        let frame = editor::show(ui, &view);
        self.last_image_rect = Some(frame.image_rect);

        Some(ShownEdit {
            frame,
            selected_frames,
            hover_bounds,
            handling_capture_drag,
            shifted_capture_map,
        })
    }
}
