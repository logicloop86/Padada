//! 框选用例：冻结帧、窗口吸附、选区拖拽与手柄调整。绘制交给 `padada_ui::overlay`。

use padada_core::{aspect, crop_to_doc, geometry, Doc, Pt, Rect, Tool};
use padada_platform::windows as platform_windows;
use padada_ui::editor::EditorFrame;
use padada_ui::map::ImageMap;
use padada_ui::overlay::{self, OverlayView};
use padada_ui::{tex, widgets};
use egui::{Color32, Context, Key, Ui};

use super::{App, Drag, Mode};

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
        // 这一次要铺在哪块屏。读不到指针就回退主屏（平台层已兜底）。
        let Some(target) = padada_platform::monitor_under_pointer() else {
            self.toast("抓屏失败");
            return;
        };
        self.begin_capture_on(ctx, target.bounds);
    }

    /// 抓指定的一块屏并进入框选态（倒计时结束后走这条，避免指针移动换了屏）。
    pub(crate) fn begin_capture_on(&mut self, ctx: &Context, bounds: Rect) {
        // 只抓这一块屏，拿它的**原分辨率**图像。
        // 不走"拼整张虚拟桌面"：那样多屏异倍率时会被统一采样，
        // 副屏（2x）的图会被压成 1x，截出来是模糊的。
        let Ok(snapshot) = padada_platform::capture_screen(bounds) else {
            self.toast("抓屏失败");
            return;
        };
        let view_img = snapshot.image;

        self.frozen_tex = Some(tex::upload(ctx, "frozen", &view_img));
        self.screen_bounds = snapshot.bounds;
        // 冻结帧像素 / 桌面逻辑点。Retina 上是 2.0，普通屏是 1.0。
        self.screen_scale = if snapshot.bounds.w > 0.0 {
            view_img.width() as f32 / snapshot.bounds.w
        } else {
            1.0
        };
        self.frozen = Some(view_img);
        self.window_list = platform_windows::list_top_windows();
        self.selection = None;
        self.selection_is_window = false;
        self.hover_window = None;
        self.drag = Drag::None;
        self.mode = Mode::Capture;
        // 单屏尺寸，AppKit 不会再把它拽走。
        self.fill_screen(ctx, bounds);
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
        let Some(mut doc) = crop_to_doc(frozen, Pt::new(0.0, 0.0), sel) else {
            return;
        };
        // 点选窗口：圆角 + 投影是保存结果的一部分（不是编辑器里的装饰），
        // 所以必须在进入编辑态之前烘焙进底图，复制/保存/钉图才会一致。
        if self.selection_is_window && self.settings.window_shadow {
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
        self.doc = Some(doc);
        self.preview_dirty = true;
        self.active_id = None;
        self.selected = None;
        self.tool = Tool::Rect;
        self.mode = Mode::Edit;
        self.rebuild_preview(ctx);
    }

    /// 从历史记录再进编辑器（复用原图，不重新抓屏）。
    pub(crate) fn open_history_doc(&mut self, ctx: &Context, id: &str) {
        let Some(entry) = self.history.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        let Some(img) = padada_platform::storage::load_history_image(&entry) else {
            return;
        };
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
        self.doc = Some(Doc::new(img));
        self.preview_dirty = true;
        self.mode = Mode::Edit;
        self.selection = None;
        self.selection_is_window = false;
        self.current_history = Some(id.to_string());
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
                platform_windows::window_at(&self.window_list, abs).map(|w| {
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

        if down {
            if let Some(p) = pointer {
                let ip = map.to_image(p);
                let bounds = Rect::new(0.0, 0.0, self.frozen_w(), self.frozen_h());
                match &self.drag {
                    Drag::Creating { anchor } => {
                        let r = aspect::constrain(*anchor, ip, ratio);
                        if !r.is_empty() {
                            self.selection = Some(r);
                        }
                    }
                    Drag::MovingSelection { grab, original } => {
                        let r = Rect::new(
                            original.x + (ip.x - grab.x),
                            original.y + (ip.y - grab.y),
                            original.w,
                            original.h,
                        );
                        self.selection = Some(r.clamp_to(bounds));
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
                self.selection = self.hover_window.clone().map(|(r, _)| r);
                self.selection_is_window = self.selection.is_some();
            }
            self.drag = Drag::None;
            // padada 流程：选区一旦成形就进入浮动编辑（工具/颜色/保存立刻可用），
            // 不需要再按一次确认键。窗口点选也一样，松手即出工具栏。
            if self.selection.is_some() {
                self.confirm_selection(ctx);
            }
        }
    }

    /// 浮动编辑态里拖动 8 个手柄重新框选。
    ///
    /// 选区一变，文档坐标原点跟着移动；已有标注按差值平移，
    /// 视觉效果是标注钉在屏幕原处不动。手柄命中与框选态共用
    /// `padada_ui::widgets::selection_handle_points`，算式共用
    /// `padada_core::geometry::resize_by_handle`（全项目唯一）。
    pub(crate) fn capture_resize_input(&mut self, ctx: &Context, frame: &EditorFrame) {
        let (Some(frozen), Some(sel)) = (self.frozen.as_ref(), self.selection) else {
            return;
        };
        let (pressed, down, released) = ctx.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
            )
        });
        let shift = ctx.input(|i| i.modifiers.shift);
        let ratio = if shift { Some(1.0) } else { self.settings.aspect_lock };

        if pressed {
            if let Some(p) = ctx.input(|i| i.pointer.hover_pos()) {
                // 「移动选区」是 DragHandle：按住手柄拖动整个选区（不是点击态）。
                if frame.move_grab.is_some_and(|r| r.contains(p)) {
                    let map = ImageMap::new(frame.image_rect.min, frame.spx);
                    let ip = map.to_image(p);
                    self.drag = Drag::MovingCapture {
                        grab: Pt::new(ip.x + sel.x, ip.y + sel.y),
                        original: sel,
                    };
                } else {
                    let mut hit = None;
                    for (i, h) in widgets::selection_handle_points(frame.image_rect)
                        .iter()
                        .enumerate()
                    {
                        if h.distance(p) <= 7.0 {
                            hit = Some(i);
                            break;
                        }
                    }
                    if let Some(handle) = hit {
                        self.drag = Drag::ResizingSelection {
                            handle,
                            original: sel,
                        };
                    }
                }
            }
        }

        if down {
            match self.drag {
                Drag::ResizingSelection { handle, original } => {
                    if let Some(p) = ctx.input(|i| i.pointer.hover_pos()) {
                        // 指针是文档坐标 → 冻结帧坐标（选区原点加回来）。
                        let map = ImageMap::new(frame.image_rect.min, frame.spx);
                        let ip = map.to_image(p);
                        let fp = Pt::new(ip.x + original.x, ip.y + original.y);
                        let bounds =
                            Rect::new(0.0, 0.0, frozen.width() as f32, frozen.height() as f32);
                        if let Some(new_sel) =
                            geometry::resize_by_handle(original, handle, fp, bounds, ratio)
                        {
                            if Some(new_sel) != self.selection {
                                let old_min = self
                                    .selection
                                    .map(|s| Pt::new(s.x, s.y))
                                    .unwrap_or(Pt::ZERO);
                                self.selection = Some(new_sel);
                                self.recrop_doc(old_min);
                            }
                        }
                    }
                }
                Drag::MovingCapture { grab, original } => {
                    if let Some(p) = ctx.input(|i| i.pointer.hover_pos()) {
                        let map = ImageMap::new(frame.image_rect.min, frame.spx);
                        let ip = map.to_image(p);
                        let fp = Pt::new(ip.x + sel.x, ip.y + sel.y);
                        let bounds =
                            Rect::new(0.0, 0.0, frozen.width() as f32, frozen.height() as f32);
                        let new_sel = Rect::new(
                            original.x + (fp.x - grab.x),
                            original.y + (fp.y - grab.y),
                            original.w,
                            original.h,
                        )
                        .clamp_to(bounds);
                        if Some(new_sel) != self.selection {
                            let old_min = self
                                .selection
                                .map(|s| Pt::new(s.x, s.y))
                                .unwrap_or(Pt::ZERO);
                            self.selection = Some(new_sel);
                            self.recrop_doc(old_min);
                        }
                    }
                }
                _ => {}
            }
        }

        if released
            && matches!(
                self.drag,
                Drag::ResizingSelection { .. } | Drag::MovingCapture { .. }
            )
        {
            self.drag = Drag::None;
        }
    }

    /// 选区变化后重新裁底图，并把已有标注平移到新坐标原点。
    fn recrop_doc(&mut self, old_min: Pt) {
        let (Some(frozen), Some(sel), Some(doc)) =
            (self.frozen.as_ref(), self.selection, self.doc.as_mut())
        else {
            return;
        };
        let Some(new_doc) = crop_to_doc(frozen, Pt::new(0.0, 0.0), sel) else {
            return;
        };
        let dx = old_min.x - sel.x;
        let dy = old_min.y - sel.y;
        doc.replace_image(new_doc.image);
        for a in &mut doc.annotations {
            a.translate(dx, dy);
        }
        self.selected = None;
        self.active_id = None;
        self.preview_dirty = true;
    }

    pub(crate) fn frozen_w(&self) -> f32 {
        self.frozen.as_ref().map(|i| i.width() as f32).unwrap_or(0.0)
    }

    pub(crate) fn frozen_h(&self) -> f32 {
        self.frozen.as_ref().map(|i| i.height() as f32).unwrap_or(0.0)
    }

    // ------------------------------------------------------------------
    // 视图
    // ------------------------------------------------------------------

    pub(crate) fn view_capture(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let (Some(tex_handle), Some(frozen)) = (self.frozen_tex.clone(), self.frozen.as_ref())
        else {
            self.go_hidden(&ctx);
            return;
        };
        let full = ui.max_rect();
        let map = ImageMap::from_rect(full, (frozen.width(), frozen.height()));

        let cursor = ctx
            .input(|i| i.pointer.hover_pos())
            .map(|p| map.to_image(p));
        let pixel = cursor.and_then(|c| {
            frozen
                .get_pixel_checked(c.x.max(0.0) as u32, c.y.max(0.0) as u32)
                .map(|p| Color32::from_rgb(p[0], p[1], p[2]))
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
            show_size_label: self.settings.show_size_label,
            aspect: self.settings.aspect_lock,
            lang: self.settings.lang,
            confirmed: false,
        };
        let _ = overlay::draw(ui, &view);

        let scale = map.scale;
        self.capture_input(&ctx, full, scale);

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
