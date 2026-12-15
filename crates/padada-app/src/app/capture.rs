//! 框选用例：冻结帧、窗口吸附、选区拖拽与手柄调整。绘制交给 `padada_ui::overlay`。

use padada_core::{aspect, crop_to_doc, geometry, Doc, Pt, Rect, Tool};
use padada_platform::windows as platform_windows;
use padada_ui::map::ImageMap;
use padada_ui::overlay::{self, OverlayView};
use padada_ui::tex;
use padada_ui::theme;
use egui::{Context, Key, Ui};

use super::{App, Drag, Mode};

/// 拖到屏幕边缘时吸附到整屏边：从一角拖到对角就能得到整屏选区。
fn snap_to_screen_edge(p: Pt, bounds: Rect, tol: f32) -> Pt {
    let mut q = p;
    if (q.x - bounds.x).abs() <= tol {
        q.x = bounds.x;
    }
    if (q.x - bounds.right()).abs() <= tol {
        q.x = bounds.right();
    }
    if (q.y - bounds.y).abs() <= tol {
        q.y = bounds.y;
    }
    if (q.y - bounds.bottom()).abs() <= tol {
        q.y = bounds.bottom();
    }
    q
}

impl App {
    /// 抓一张冻结帧，进入框选态。
    ///
    /// # 为什么不是"铺满整个虚拟桌面"
    ///
    /// 抓的是整个虚拟桌面（数据完整），但**框选窗口只铺满指针所在的那块屏**：
    /// macOS 的 AppKit 会拒绝把大于单屏的窗口摆到负坐标上（实测 3360×1080
    /// 请求 `(-1440,0)` 落地成 `(0,180)`），跨屏大窗在 macOS 上根本摆不出来。
    /// 所以统一口径为「一次框一块屏」，冻结帧按该屏裁剪后再显示/框选。
    ///
    /// # 三个坐标空间
    ///
    /// | 空间 | 载体 | 单位 |
    /// |---|---|---|
    /// | 桌面 | `screen_bounds`、窗口枚举 | 逻辑点 |
    /// | 冻结帧 | `frozen`、`selection` | 像素 |
    /// | 屏幕 | egui 的 `Rect` / `Pos2` | 逻辑点 |
    ///
    /// `screen_scale` = 冻结帧像素 / 逻辑点，是前两者之间**唯一**的桥。
    pub(crate) fn begin_capture(&mut self, ctx: &Context) {
        self.request_capture(ctx, false);
    }

    /// 抓指定的一块屏并进入框选态（倒计时结束后走这条，避免指针移动换了屏）。
    pub(crate) fn begin_capture_on(&mut self, ctx: &Context, bounds: Rect) {
        if self.history_popup {
            self.close_history_popup(ctx);
        }
        // 新的截图会话不复用上一张图的 OCR 结果面板。
        self.translate_panel = None;
        self.translate_panel_rect = None;
        self.translate_panel_pos = None;
        self.ocr_panel = None;
        self.ocr_panel_rect = None;
        self.ocr_panel_pos = None;
        self.beautify_panel = false;
        self.beautify_panel_rect = None;
        // 凭证模式是一次性的：普通截图进入时全部复位，等预设重新打开。
        self.credential_mode = false;
        self.credential_watermark = false;
        self.translate_panel_anchor_right = false;
        self.workflow_hint = None;
        // 窗口枚举和抓屏互不依赖。枚举放后台，抓屏在主线程，两边重叠。
        // 抓屏通常更慢，等它返回时窗口列表多半已经在通道里。
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        #[cfg(windows)]
        let (screen_tx, screen_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // Publish ordinary windows first, even if Explorer is slow.
            if tx.send(platform_windows::list_top_windows()).is_err() {
                return;
            }
            wake.request_repaint();
            #[cfg(windows)]
            if let Ok((screen, scale)) = screen_rx.recv() {
                let icons = platform_windows::desktop_icons(screen, scale);
                if tx.send(icons).is_ok() {
                    wake.request_repaint();
                }
            }
        });
        self.window_list.clear();
        self.window_list_rx = Some(rx);
        // 只抓这一块屏，拿它的**原分辨率**图像。
        // 不走"拼整张虚拟桌面"：那样多屏异倍率时会被统一采样，
        // 副屏（2x）的图会被压成 1x，截出来是模糊的。
        // 抓屏是唤起路径上最大的一段：开始与返回各打一笔，慢的时候才分得清是
        // 抓屏本身慢、还是回退到了另一条后端。
        crate::app::timing::on_capture_start();
        let Ok(snapshot) = padada_platform::capture_desktop_frame(bounds) else {
            self.window_list_rx = None;
            crate::app::timing::on_capture_failed("capture");
            self.toast("抓屏失败");
            return;
        };
        crate::app::timing::on_capture_end(
            Some(snapshot.path.as_str()),
            snapshot.fallback.map(|f| f.as_str()),
        );
        #[cfg(windows)]
        let _ = screen_tx.send((snapshot.bounds, snapshot.image_scale));
        let view_img = snapshot.image;
        self.capture_pixels = Some((view_img.width(), view_img.height()));

        self.frozen_tex = Some(tex::upload(ctx, "frozen", &view_img));
        crate::app::timing::on_texture_ready();
        self.screen_bounds = snapshot.bounds;
        // 冻结帧像素 / 桌面逻辑点。Retina 上是 2.0，普通屏是 1.0。
        self.screen_scale = if snapshot.bounds.w > 0.0 {
            view_img.width() as f32 / snapshot.bounds.w
        } else {
            1.0
        };
        self.frozen = Some(std::sync::Arc::new(view_img));
        self.poll_window_list();
        self.selection = None;
        self.selection_is_window = false;
        self.hover_window = None;
        self.drag = Drag::None;
        self.mode = Mode::Capture;
        // 单屏尺寸，AppKit 不会再把它拽走。
        self.fill_screen(ctx, bounds);
        crate::app::timing::on_window_fill();
        // 开发期：跳过框选，直接按给定矩形进编辑器（验收用）。
        if let Some(rect) = self.dev_capture_rect.take() {
            self.selection = Some(rect);
            self.selection_is_window = false;
            self.confirm_selection(ctx);
            // 开发期截图钩子：`--capture-rect` 直接进编辑器后再进入滚动截图，
            // 用于拍摄三步提示窗。正常启动不带环境变量，不进入该分支。
            if std::env::var_os("PADADA_DEBUG_SCROLL").is_some() {
                self.begin_scroll_capture(ctx);
            }
        }
    }

    /// 确认选区 → 裁剪成文档 → 进入编辑态。
    pub(crate) fn confirm_selection(&mut self, ctx: &Context) {
        let (Some(frozen), Some(sel)) = (self.frozen.as_ref(), self.selection) else {
            return;
        };
        // `selection` 已经是冻结帧自己的像素坐标（`ImageMap::to_image` 的产物），
        // 原点就是图像左上角，所以 origin 必须传零。
        // 曾经传 `screen_bounds`（桌面逻辑点，可能还是负的副屏坐标），
        // 在 image_scale≠1 时会把裁剪框整体偏掉。
        // 整帧选区直接共享冻结帧（Arc），不再复制一份 24MB 底图。
        let full_frame = sel.x <= 0.5
            && sel.y <= 0.5
            && sel.w >= frozen.width() as f32 - 1.0
            && sel.h >= frozen.height() as f32 - 1.0;
        let mut doc = if full_frame {
            Doc::from_arc(frozen.clone())
        } else {
            let Some(d) = crop_to_doc(frozen.as_ref(), Pt::new(0.0, 0.0), sel) else {
                return;
            };
            d
        };
        // 点选窗口：圆角 + 投影是保存结果的一部分（不是编辑器里的装饰），
        // 所以必须在进入编辑态之前烘焙进底图，复制/保存/钉图才会一致。
        let framed_window = self.selection_is_window && self.settings.window_shadow;
        if framed_window {
            let pad = self.settings.shadow_size.clamp(1, 70) as f32;
            let framed = padada_core::window_effect::window_with_shadow(
                &doc.image,
                self.settings.shadow_size,
            );
            doc = Doc::new(framed);
            // 底图四周多了投影留白：选区同步外扩，画布才保持 1:1，
            // 否则窗口内容会被投影留白挤小一圈。
            let bounds = Rect::new(0.0, 0.0, frozen.width() as f32, frozen.height() as f32);
            self.selection = Some(
                Rect::new(sel.x - pad, sel.y - pad, sel.w + pad * 2.0, sel.h + pad * 2.0)
                    .clamp_to(bounds),
            );
        }
        self.enter_editor_canvas();
        self.doc = Some(doc);
        self.preview_dirty = true;
        self.active_id = None;
        self.selected = None;
        // 底下仍记着矩形，关掉手形后可以画框；打开时的当前工具是手形。
        self.tool = Tool::Rect;
        // 进编辑器默认是矩形工具，样式取矩形自己记住的那份（不是上一次别的工具的）。
        let style = self.tool_style(Tool::Rect);
        self.color = theme::to_color(style.color);
        self.width = style.width;
        self.font_size = style.font_size;
        self.filled = style.filled;
        self.dash = style.dash;
        self.bold = style.bold;
        self.rounded = style.rounded;
        self.outline = style.outline;
        self.sketch = style.sketch;
        self.mode = Mode::Edit;
        if framed_window {
            self.rebuild_preview(ctx);
        } else {
            self.preview_from_capture(ctx);
        }
        // 这次截图的像素已经在 doc 里了：抓屏会话（复制表面 + 缓存帧 + D3D 设备）
        // 在编辑态用不到，立刻放掉——4K 下这一笔就是 ~47MB，正是编辑态最挤的时候。
        // 下一次唤起会重建会话（~10ms），比一直背着它划算。
        padada_platform::drop_capture_session();
        // 整屏选区时底图完全覆盖屏幕，冻结帧纹理不再需要（编辑器会跳过背景），
        // 立刻释放这 ~24MB；之后若缩小选区，背景走纯黑兜底。
        if let (Some(sel), Some((pw, ph))) = (self.selection, self.capture_pixels) {
            let full = sel.x <= 0.5
                && sel.y <= 0.5
                && sel.w >= pw as f32 - 1.0
                && sel.h >= ph as f32 - 1.0;
            if full {
                self.frozen_tex = None;
            }
        }
        // 编辑态选区手柄仍可能向外扩大截取范围，需要整屏原像素重裁；
        // 保留这份 Arc（整屏时 doc 与之共享，不额外复制），go_hidden 统一释放。
        // 托盘/热键带入的工作流预设在这时一次性消费（松手即翻译 / 凭证模式 / 直传…）。
        self.apply_workflow_preset(ctx);
    }

    /// 把当前编辑完整暂存（Doc 自带撤销栈）；只在有 doc 时做。
    pub(crate) fn stash_editor_draft(&mut self) {
        let Some(doc) = self.doc.take() else {
            return;
        };
        let key = self
            .current_history
            .clone()
            .unwrap_or_else(|| "__draft__".to_owned());
        self.editor_draft_clock += 1;
        self.editor_drafts.insert(
            key.clone(),
            crate::app::EditorDraft {
                doc,
                active_id: self.active_id,
                selected: self.selected,
                multi: self.multi.clone(),
                canvas_offset: self.canvas_offset,
                canvas_zoom: self.canvas_zoom,
                touched: self.editor_draft_clock,
            },
        );
        // 最近最少用淘汰；最多 6 份草稿。
        while self.editor_drafts.len() > 6 {
            let oldest = self
                .editor_drafts
                .iter()
                .min_by_key(|(_, d)| d.touched)
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) if k != key => {
                    self.editor_drafts.remove(&k);
                }
                _ => break,
            }
        }
    }

    /// 清掉某条历史对应的草稿（删除/清空历史时用）。
    pub(crate) fn forget_editor_draft(&mut self, id: &str) {
        self.editor_drafts.remove(id);
    }

    /// 历史上限淘汰/删除后，只保留仍在历史里的草稿和当前新图槽位。
    pub(crate) fn prune_editor_drafts(&mut self) {
        let ids: std::collections::BTreeSet<String> =
            self.history.iter().map(|e| e.id.clone()).collect();
        self.editor_drafts
            .retain(|k, _| k == "__draft__" || ids.contains(k));
    }

    /// 恢复一张按 id 暂存的草稿；返回是否命中。
    pub(crate) fn restore_editor_draft(
        &mut self,
        ctx: &Context,
        key: &str,
        draft: crate::app::EditorDraft,
    ) -> bool {
        let bounds = padada_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(Rect::new(0.0, 0.0, 1920.0, 1080.0));
        self.screen_bounds = bounds;
        self.screen_scale = padada_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.scale)
            .unwrap_or(1.0)
            .max(1.0);
        self.frozen = None;
        self.frozen_tex = None;
        self.capture_pixels = Some((draft.doc.image.width(), draft.doc.image.height()));
        self.doc = Some(draft.doc);
        self.mode = Mode::Edit;
        self.selection = None;
        self.selection_is_window = false;
        self.active_id = draft.active_id;
        self.selected = draft.selected;
        self.multi = draft.multi;
        self.enter_editor_canvas();
        self.canvas_offset = draft.canvas_offset;
        self.canvas_zoom = draft.canvas_zoom;
        self.current_history = if key == "__draft__" {
            None
        } else {
            Some(key.to_owned())
        };
        self.resume_edit_after_settings = false;
        self.fill_screen(ctx, bounds);
        self.preview_dirty = true;
        self.rebuild_preview(ctx);
        true
    }

    /// 从历史记录再进编辑器（复用原图，不重新抓屏）。
    pub(crate) fn open_history_doc(&mut self, ctx: &Context, id: &str) {
        if self.mode == Mode::Edit && self.current_history.as_deref() == Some(id) {
            return;
        }
        if let Some(draft) = self.editor_drafts.remove(id) {
            self.stash_editor_draft();
            self.restore_editor_draft(ctx, id, draft);
            return;
        }
        let Some(entry) = self.history.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        let Some(img) = padada_platform::storage::load_history_image(&entry) else {
            return;
        };
        self.editor_drafts.remove("__draft__");
        self.stash_editor_draft();
        let bounds = padada_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(Rect::new(0.0, 0.0, 1920.0, 1080.0));
        self.screen_bounds = bounds;
        // 历史图来自磁盘、不经过抓屏，其像素与逻辑点的倍率只能取主屏 scale。
        self.screen_scale = padada_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.scale)
            .unwrap_or(1.0)
            .max(1.0);
        self.frozen = None;
        self.frozen_tex = None;
        // 历史图没有"整屏冻结帧"，画布就是这张图本身：尺寸留一份给旋转夹取用。
        self.capture_pixels = Some((img.width(), img.height()));
        self.enter_editor_canvas();
        self.doc = Some(Doc::new(img));
        self.preview_dirty = true;
        self.mode = Mode::Edit;
        self.selection = None;
        self.selection_is_window = false;
        self.current_history = Some(id.to_string());
        self.resume_edit_after_settings = false;
        self.fill_screen(ctx, bounds);
        self.rebuild_preview(ctx);
    }

    // ------------------------------------------------------------------
    // 框选输入
    // ------------------------------------------------------------------

    pub(crate) fn capture_input(&mut self, ctx: &Context, surface: egui::Rect, scale: f32) {
        let map = ImageMap::new(surface.min, scale);
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let (pressed, down, released, double) = ctx.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.button_double_clicked(egui::PointerButton::Primary),
            )
        });
        // Shift 临时等比（正方形），优先于设置里的持久锁定
        let shift = ctx.input(|i| i.modifiers.shift);
        let ratio = if shift { Some(1.0) } else { self.settings.aspect_lock };

        // 悬停窗口识别（已有选区时不抢）
        if let Some(p) = pointer {
            let ip = map.to_image(p);
            // `ip` 是冻结帧像素，窗口枚举给的是桌面逻辑点，先统一到逻辑点再比。
            let s = self.screen_scale.max(0.0001);
            let abs = Pt::new(
                self.screen_bounds.x + ip.x / s,
                self.screen_bounds.y + ip.y / s,
            );
            self.hover_window = if self.selection.is_some() {
                None
            } else {
                platform_windows::window_at(&self.window_list, abs)
                    .map(|w| {
                        // 反过来：逻辑点 → 冻结帧像素，才能当选区用。
                        (
                            Rect::new(
                                (w.rect.x - self.screen_bounds.x) * s,
                                (w.rect.y - self.screen_bounds.y) * s,
                                w.rect.w * s,
                                w.rect.h * s,
                            ),
                            w.title.clone(),
                        )
                    })
                    // 指针下没有应用窗口（桌面/壁纸）：高亮整屏，提示“单击就是全屏”。
                    .or_else(|| {
                        Some((
                            Rect::new(0.0, 0.0, self.frozen_w(), self.frozen_h()),
                            "全屏".to_string(),
                        ))
                    })
            };
        }

        if double {
            if self.selection.is_some() {
                self.confirm_selection(ctx);
            }
            return;
        }

        if pressed {
            if let Some(p) = pointer {
                let ip = map.to_image(p);
                if let Some(sel) = self.selection {
                    let tol = 7.0 / scale;
                    let mut hit_handle = None;
                    for (i, h) in sel.handles().iter().enumerate() {
                        if h.distance(ip) <= tol {
                            hit_handle = Some(i);
                            break;
                        }
                    }
                    if let Some(handle) = hit_handle {
                        self.drag = Drag::ResizingSelection {
                            handle,
                            original: sel,
                        };
                    } else if sel.contains(ip) {
                        self.drag = Drag::MovingSelection { grab: ip, original: sel };
                    } else {
                        self.selection = None;
                        self.selection_is_window = false;
                        self.drag = Drag::Creating { anchor: ip };
                    }
                } else {
                    // 没有已有选区时**一律**进入拖拽，不能因为指针下有窗口就直接
                    // 选中它：那样"从窗口上按下再拖出一个区域"永远做不到。
                    // 真正的"单击选中窗口"交给 released —— 拖拽距离不足 4px 时
                    // 用 `hover_window` 兜底（见下方 released 分支），两条路互不抢占。
                    self.selection_is_window = false;
                    self.drag = Drag::Creating { anchor: ip };
                }
            }
        }

        if down || released {
            if let Some(p) = pointer {
                let ip = map.to_image(p);
                let bounds = Rect::new(0.0, 0.0, self.frozen_w(), self.frozen_h());
                match &self.drag {
                    Drag::Creating { anchor } => {
                        let tol = 24.0 / self.screen_scale.max(0.0001);
                        let a = snap_to_screen_edge(*anchor, bounds, tol);
                        let b = snap_to_screen_edge(ip, bounds, tol);
                        let r = aspect::constrain(a, b, ratio);
                        if !r.is_empty() {
                            self.selection = Some(r);
                        }
                    }
                    Drag::MovingSelection { grab, original } => {
                        self.selection = Some(original.translate_within(
                            Pt::new(ip.x - grab.x, ip.y - grab.y),
                            bounds,
                        ));
                    }
                    Drag::ResizingSelection { handle, original } => {
                        // 角手柄在锁定比例时按「对角不动的比例约束」处理；
                        // 边手柄保持自由拉伸（与 padada 一致：锁比例只锁对角）。
                        if let Some(r) =
                            geometry::resize_by_handle(*original, *handle, ip, bounds, ratio)
                        {
                            self.selection = Some(r);
                        }
                    }
                    _ => {}
                }
            }
        }

        if released {
            if matches!(self.drag, Drag::Creating { .. })
                && self.selection.map(|s| s.w < 4.0 || s.h < 4.0).unwrap_or(true)
            {
                // 指针下没有应用窗口（点在桌面/壁纸）时，单击就是“整屏截图”。
                self.selection = self
                    .hover_window
                    .clone()
                    .map(|(r, _)| r)
                    .or_else(|| {
                        Some(Rect::new(0.0, 0.0, self.frozen_w(), self.frozen_h()))
                    });
                // 选区已经覆盖整屏时不再当“窗口”加投影：否则文档比屏幕还大，
                // 编辑器又要缩放，坐标会再次对不上。
                let full_screen = self
                    .selection
                    .map(|s| {
                        s.x <= 0.5
                            && s.y <= 0.5
                            && s.w >= self.frozen_w() - 1.0
                            && s.h >= self.frozen_h() - 1.0
                    })
                    .unwrap_or(false);
                self.selection_is_window = self.hover_window.is_some() && !full_screen;
            }
            self.drag = Drag::None;
            // padada 流程：选区一旦成形就进入浮动编辑（工具/颜色/保存立刻可用），
            // 不需要再按一次确认键。窗口点选也一样，松手即出工具栏。
            if self.selection.is_some() {
                self.confirm_selection(ctx);
            }
        }
    }


    /// 拖动中只更新屏幕选区，原文档和预览纹理保留到鼠标释放。
    /// 返回拖拽开始时的选区，供这一帧用冻结帧 UV 预览，避免底图跟着框滑。
    pub(crate) fn update_capture_drag(&mut self, ctx: &Context, map: ImageMap) -> Option<Rect> {
        let original = match self.drag {
            Drag::ResizingSelection { original, .. } | Drag::MovingSelection { original, .. } => {
                original
            }
            _ => return None,
        };
        let (down, released, pointer, shift) = ctx.input(|i| {
            (i.pointer.primary_down(), i.pointer.primary_released(), i.pointer.interact_pos(), i.modifiers.shift)
        });
        if !down && !released {
            self.selection = Some(original);
            self.drag = Drag::None;
            return None;
        }

        if let Some(p) = pointer {
            let point = map.to_image(p);
            let bounds = Rect::new(0.0, 0.0, self.frozen_w(), self.frozen_h());
            let ratio = if shift { Some(1.0) } else { self.settings.aspect_lock };
            let next = match self.drag {
                Drag::ResizingSelection { handle, original } => {
                    geometry::resize_by_handle(original, handle, point, bounds, ratio)
                }
                Drag::MovingSelection { grab, original } => Some(original.translate_within(
                    Pt::new(point.x - grab.x, point.y - grab.y),
                    bounds,
                )),
                _ => None,
            };
            if let Some(next) = next {
                self.selection = Some(next);
            }
        }

        if !released {
            return Some(original);
        }
        self.drag = Drag::None;
        if self.selection != Some(original) {
            if self.recrop_doc(Pt::new(original.x, original.y)) {
                self.preview_from_capture(ctx);
            }
        }
        None
    }

    /// 选区变化后重新裁底图，并把已有标注平移到新坐标原点。
    fn recrop_doc(&mut self, old_min: Pt) -> bool {
        let (Some(frozen), Some(sel), Some(doc)) =
            (self.frozen.as_ref(), self.selection, self.doc.as_mut())
        else {
            return false;
        };
        let Some(new_doc) = crop_to_doc(frozen.as_ref(), Pt::new(0.0, 0.0), sel) else {
            return false;
        };
        let dx = old_min.x - sel.x;
        let dy = old_min.y - sel.y;
        doc.replace_image(std::sync::Arc::unwrap_or_clone(new_doc.image));
        for a in &mut doc.annotations {
            a.translate(dx, dy);
        }
        self.selected = None;
        self.active_id = None;
        self.preview_dirty = true;
        true
    }

    /// 冻结帧的像素宽高：优先用留存的尺寸，CPU 像素放掉之后仍要能算。
    pub(crate) fn frozen_w(&self) -> f32 {
        self.capture_pixels
            .map(|p| p.0 as f32)
            .or_else(|| self.frozen.as_ref().map(|i| i.width() as f32))
            .unwrap_or(0.0)
    }

    pub(crate) fn frozen_h(&self) -> f32 {
        self.capture_pixels
            .map(|p| p.1 as f32)
            .or_else(|| self.frozen.as_ref().map(|i| i.height() as f32))
            .unwrap_or(0.0)
    }

    // ------------------------------------------------------------------
    // 视图
    // ------------------------------------------------------------------

    pub(crate) fn poll_window_list(&mut self) {
        let Some(rx) = self.window_list_rx.as_ref() else {
            return;
        };
        loop {
            match rx.try_recv() {
                Ok(list) => self.window_list.extend(list),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.window_list_rx = None;
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }
    }

    pub(crate) fn view_capture(&mut self, ui: &mut Ui) {
        self.poll_window_list();
        let ctx = ui.ctx().clone();
        let (Some(tex_handle), Some(_)) = (self.frozen_tex.clone(), self.frozen.as_ref())
        else {
            self.go_hidden(&ctx);
            return;
        };
        let full = ui.max_rect();
        // A pending native resize may leave the first viewport at its old size.
        // Clip the frozen desktop to that viewport while preserving its pixel grid.
        let map = ImageMap::new(full.min, ctx.pixels_per_point().recip());
        self.capture_input(&ctx, full, map.scale);
        // 松手这帧仍画冻结帧，下一帧用已经完成的选区显示编辑工具栏。
        if self.mode == Mode::Edit {
            ctx.request_repaint();
        }
        let Some(frozen) = self.frozen.as_ref() else { return };

        let cursor = ctx
            .input(|i| i.pointer.hover_pos())
            .map(|p| map.to_image(p));
        let pixel = cursor.and_then(|c| {
            frozen
                .get_pixel_checked(c.x.max(0.0) as u32, c.y.max(0.0) as u32)
                .map(|p| theme::to_color([p[0], p[1], p[2], 255]))
        });

        let view = OverlayView {
            texture: &tex_handle,
            image_size: (frozen.width(), frozen.height()),
            scale: map.scale,
            selection: self.selection,
            hover: self.hover_window.clone(),
            cursor,
            magnifier: self.settings.magnifier,
            zoom: self.settings.magnifier_zoom,
            pixel,
            image: frozen,
            shift: ctx.input(|i| i.modifiers.shift),
            show_size_label: self.settings.show_size_label,
            aspect: self.settings.aspect_lock,
            lang: self.settings.lang,
            confirmed: false,
        };
        let _ = overlay::draw(ui, &view);
        // 冻结画面这一帧的内容已经构建完，交给 shell 合成；唤醒延迟分段到此为止。
        crate::app::timing::on_first_frame();

        // 放大镜激活时按 C 复制当前像素色值（HEX）。
        // 放大镜可见时按 C 就复制中心色，有选区也一致（与提示文案一致）。
        if self.settings.magnifier && ctx.input(|i| i.key_pressed(Key::C)) {
            if let Some(px) = pixel {
                let hex = format!("#{:02X}{:02X}{:02X}", px.r(), px.g(), px.b());
                match padada_platform::clipboard::copy_text(&hex) {
                    Ok(()) => self.toast(format!("已复制 {hex}")),
                    Err(e) => self.toast(format!("复制失败：{e}")),
                }
            }
        }

        // R 键循环切换锁定比例（自由 → 1:1 → 4:3 → 16:9），并记住到设置
        if ctx.input(|i| i.key_pressed(Key::R)) {
            self.settings.aspect_lock = aspect::next(self.settings.aspect_lock);
            let msg = match self.settings.aspect_lock {
                Some(r) => format!("已锁定 {} 比例", aspect::label(r)),
                None => "已切换为自由框选".to_string(),
            };
            self.toast(msg);
            self.persist_settings();
        }

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.go_hidden(&ctx);
        } else if ctx.input(|i| i.key_pressed(Key::Enter)) && self.selection.is_some() {
            self.confirm_selection(&ctx);
        }
        // 鼠标移动、按下、松开都会让 egui 自己再画一帧。
        // 以前这里无条件 16ms 重绘，全屏冻结帧在鼠标不动时也按 60fps 刷，
        // 窗口会一直占着合成器。放大镜跟着指针走，不需要空转。
    }
}
#[cfg(test)]
mod draft_tests {
    use super::*;
    use padada_core::document::Doc;

    #[test]
    fn editor_draft_roundtrip_keeps_doc_and_canvas() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, None, None, None);
        app.settings.ocr_cloud = padada_core::ocr::OcrCloudSettings::default();
        app.doc = Some(Doc::new(image::RgbaImage::new(32, 24)));
        app.current_history = Some("h1".to_owned());
        app.canvas_zoom = 2.0;
        app.canvas_offset = egui::vec2(12.0, 7.0);
        app.mode = Mode::Edit;
        app.stash_editor_draft();
        assert!(app.doc.is_none());
        let draft = app.editor_drafts.remove("h1").unwrap();
        assert!(app.restore_editor_draft(&ctx, "h1", draft));
        assert_eq!(app.doc.as_ref().unwrap().image.dimensions(), (32, 24));
        assert_eq!(app.canvas_zoom, 2.0);
        assert_eq!(app.canvas_offset, egui::vec2(12.0, 7.0));
        assert_eq!(app.current_history.as_deref(), Some("h1"));
    }

    #[test]
    fn editor_drafts_are_lru_limited_and_can_be_forgotten() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, None, None, None);
        app.settings.ocr_cloud = padada_core::ocr::OcrCloudSettings::default();
        app.mode = Mode::Edit;
        for i in 0..10 {
            app.current_history = Some(format!("h{i}"));
            app.doc = Some(Doc::new(image::RgbaImage::new(8, 8)));
            app.stash_editor_draft();
        }
        assert!(app.editor_drafts.len() <= 6);
        assert!(!app.editor_drafts.contains_key("h0"));
        let key = app.editor_drafts.keys().next().unwrap().clone();
        app.forget_editor_draft(&key);
        assert!(!app.editor_drafts.contains_key(&key));
    }
}
