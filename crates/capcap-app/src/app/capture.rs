//! 框选用例：冻结帧、窗口吸附、选区拖拽与手柄调整。绘制交给 `capcap_ui::overlay`。

use std::time::Duration;

use capcap_core::{aspect, crop_to_doc, Doc, Pt, Rect, Tool};
use capcap_platform::windows as platform_windows;
use capcap_ui::map::ImageMap;
use capcap_ui::overlay::{self, OverlayView};
use capcap_ui::tex;
use egui::{Color32, Context, Key, Ui};

use super::{App, Drag, Mode};

impl App {
    /// 抓一张整个虚拟桌面的冻结帧，进入框选态。
    pub(crate) fn begin_capture(&mut self, ctx: &Context) {
        let Ok(snapshot) = capcap_platform::capture_virtual_screen() else {
            self.toast("抓屏失败");
            return;
        };
        self.frozen_tex = Some(tex::upload(ctx, "frozen", &snapshot.image));
        self.screen_bounds = snapshot.bounds;
        self.frozen = Some(snapshot.image);
        self.window_list = platform_windows::list_top_windows();
        self.selection = None;
        self.hover_window = None;
        self.drag = Drag::None;
        self.mode = Mode::Capture;
        self.fill_screen(ctx, snapshot.bounds);
    }

    /// 确认选区 → 裁剪成文档 → 进入编辑态。
    pub(crate) fn confirm_selection(&mut self, ctx: &Context) {
        let (Some(frozen), Some(sel)) = (self.frozen.as_ref(), self.selection) else {
            return;
        };
        let origin = Pt::new(self.screen_bounds.x, self.screen_bounds.y);
        let Some(doc) = crop_to_doc(frozen, origin, sel) else {
            return;
        };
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
        let Some(img) = capcap_platform::storage::load_history_image(&entry) else {
            return;
        };
        let bounds = capcap_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(Rect::new(0.0, 0.0, 1920.0, 1080.0));
        self.screen_bounds = bounds;
        self.frozen = None;
        self.frozen_tex = None;
        self.doc = Some(Doc::new(img));
        self.preview_dirty = true;
        self.mode = Mode::Edit;
        self.selection = None;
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
            let abs = Pt::new(ip.x + self.screen_bounds.x, ip.y + self.screen_bounds.y);
            self.hover_window = if self.selection.is_some() {
                None
            } else {
                platform_windows::window_at(&self.window_list, abs).map(|w| {
                    (
                        Rect::new(
                            w.rect.x - self.screen_bounds.x,
                            w.rect.y - self.screen_bounds.y,
                            w.rect.w,
                            w.rect.h,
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
                        self.drag = Drag::Creating { anchor: ip };
                    }
                } else if let Some((rect, _)) = self.hover_window.clone() {
                    self.selection = Some(rect);
                    self.drag = Drag::None;
                } else {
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
                        // 边手柄保持自由拉伸（与 capcap 一致：锁比例只锁对角）。
                        let corner = matches!(handle, 0 | 2 | 4 | 6);
                        let r = if ratio.is_some() && corner {
                            let anchor = match handle {
                                0 => Pt::new(original.right(), original.bottom()),
                                2 => Pt::new(original.x, original.bottom()),
                                6 => Pt::new(original.right(), original.y),
                                _ => Pt::new(original.x, original.y),
                            };
                            aspect::constrain(anchor, ip, ratio)
                        } else {
                            let mut a = Pt::new(original.x, original.y);
                            let mut b = Pt::new(original.right(), original.bottom());
                            match handle {
                                0 => a = ip,
                                1 => a.y = ip.y,
                                2 => {
                                    a.y = ip.y;
                                    b.x = ip.x;
                                }
                                3 => b.x = ip.x,
                                4 => b = ip,
                                5 => b.y = ip.y,
                                6 => {
                                    a.x = ip.x;
                                    b.y = ip.y;
                                }
                                _ => a.x = ip.x,
                            }
                            Rect::from_points(a, b)
                        };
                        if !r.is_empty() {
                            self.selection = Some(r.clamp_to(bounds));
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
            }
            self.drag = Drag::None;
        }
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
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}
