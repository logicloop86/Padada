//! 窗口形态的唯一实现：切换模式必须走这里，禁止在别处零散地发视口命令。

use egui::{pos2, vec2, Context, ViewportCommand, WindowLevel};
use padada_core::Rect;
use padada_platform::monitors;

use super::{Drag, Mode};

const HIDDEN_POS: f32 = -4000.0;
/// 设置窗口默认尺寸与最小尺寸（规范 Q2：880×640，最小 780×560，可缩放）。
const SETTINGS_SIZE: (f32, f32) = (padada_ui::layout::WINDOW_W, padada_ui::layout::WINDOW_H);

impl super::App {
    pub(crate) fn show_recording_window(&self, ctx: &Context) {
        let [mut w, h] = padada_ui::layout::recording::STOP_WINDOW_SIZE;
        if self.gif.is_some() {
            w = w.max(570.0);
        }
        let display = self.screen_bounds;
        let rect = Rect::new(
            display.x + (display.w - w) / 2.0,
            display.y + display.h / 4.0,
            w,
            h,
        );
        let (x, y, vw, vh) = viewport_points(rect, self.screen_scale, ctx.pixels_per_point());
        ctx.send_viewport_cmd(ViewportCommand::Title(
            padada_ui::recording::title(self.settings.lang).into(),
        ));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(0.0, 0.0)));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
        // 调试：仅在 dev 构建且 PADADA_DEBUG_RECORD_BAR_VISIBLE 严格等于 "1" 时
        // 允许截屏拍控制条；release 永远开启内容保护。
        let debug_visible = cfg!(debug_assertions)
            && std::env::var("PADADA_DEBUG_RECORD_BAR_VISIBLE").ok().as_deref() == Some("1");
        ctx.send_viewport_cmd(ViewportCommand::ContentProtected(!debug_visible));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(vw, vh)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(x, y)));
    }

    fn reset_recording_window(&self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::Title(padada_core::brand::NAME.into()));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::ContentProtected(false));
    }

    /// 把窗口铺满给定的矩形，并置顶、去边框、锁定尺寸。
    ///
    /// `bounds` 是**逻辑点**。egui 收到 `InnerSize` / `OuterPosition` 之后，
    /// 还会乘上**当前窗口**的 `pixels_per_point` 才变成物理像素。
    /// 目标物理像素 = 逻辑点 × 这块屏的 `screen_scale`，所以交给 egui 的
    /// 点要先乘 `screen_scale / pixels_per_point`（见 [`viewport_points`]）。
    ///
    /// 两个方向都踩过：
    /// - 再除一次 `pixels_per_point`：逻辑点已经归一，窗口倍率又和屏幕一致时，
    ///   3360×1080 会被除成 1680×540。
    /// - 原样把逻辑点交出去：窗口还停在屏幕外时，Windows 给它的倍率可能仍是 1，
    ///   而屏幕是 2。1536×960 会落成 1536×960 物理像素，只盖住 3072×1920 的一半。
    pub(crate) fn fill_screen(&self, ctx: &Context, bounds: Rect) {
        self.debug_log(&format!("fill_screen {:?}", bounds));
        let (x, y, w, h) = viewport_points(bounds, self.screen_scale, ctx.pixels_per_point());
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        self.reset_recording_window(ctx);
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(0.0, 0.0)));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(x, y)));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    /// 框选 / 编辑全屏时，窗口实际尺寸和 [`fill_screen`] 的目标不一致就再摆一次。
    ///
    /// 尺寸命令是异步的，而且窗口从屏幕外挪上这块屏时 DPI 可能晚一帧才变。
    /// 只在启动那一帧摆一次，会停在「半块屏」上。每帧用视口矩形对一下，
    /// 已经铺满就什么都不发。
    ///
    /// 录制即将开始时窗口要挪走，这里不能把它再拽回全屏。
    pub(crate) fn ensure_fullscreen(&self, ctx: &Context) {
        if self.pending_record.is_some() || self.recorder.is_some() || self.record_started.is_some()
        {
            return;
        }
        if self.screen_bounds.w <= 1.0 || self.screen_bounds.h <= 1.0 {
            return;
        }
        let (_, _, w, h) = viewport_points(
            self.screen_bounds,
            self.screen_scale,
            ctx.pixels_per_point(),
        );
        if w <= 1.0 || h <= 1.0 {
            return;
        }
        // `viewport_rect` 是窗口内坐标，原点在窗口左上，只能对宽高。
        let got = ctx.viewport_rect();
        let ppp = ctx.pixels_per_point();
        if (got.width() * ppp).round() == (w * ppp).round()
            && (got.height() * ppp).round() == (h * ppp).round()
        {
            return;
        }
        self.fill_screen(ctx, self.screen_bounds);
    }

    /// 回到隐藏态：真正 `Visible(false)` 并挪到屏幕外，再清空所有临时状态。
    ///
    /// 隐藏后 Windows 不再给这扇窗派发 `RedrawRequested`；shell 的
    /// `show_root_for_redraw` 会在下一次热键/定时唤醒、请求重绘之前先把根窗恢复
    /// 可见（此时仍在屏幕外），所以双击 Ctrl 与剪贴板唤醒仍能进入下一帧。
    /// 从编辑器打开设置后关闭设置：恢复全屏编辑器与草稿。
    pub(crate) fn resume_edit_after_settings(&mut self, ctx: &Context) -> bool {
        if !self.resume_edit_after_settings {
            return false;
        }
        self.resume_edit_after_settings = false;
        if self.doc.is_some() {
            self.mode = Mode::Edit;
            self.fill_screen(ctx, self.screen_bounds);
            self.rebuild_preview(ctx);
            return true;
        }
        false
    }

    pub(crate) fn go_hidden(&mut self, ctx: &Context) {
        // 历史浮窗是独立 viewport，不随根窗隐藏；主窗关闭/重开前先收起，
        // 否则它会盖在选区/编辑器上，看起来只剩「最近截图」。
        if self.history_popup {
            self.close_history_popup(ctx);
        }
        self.flush_beautify_persist();
        // 退出编辑会丢掉当前文档，OCR 结果面板不再有效；钉住的文字是独立窗口，保留。
        self.translate_panel = None;
        self.translate_panel_rect = None;
        self.translate_panel_pos = None;
        self.ocr_panel = None;
        self.ocr_panel_rect = None;
        self.ocr_panel_pos = None;
        self.beautify_panel = false;
        self.beautify_panel_rect = None;
        // 录制中退出编辑：先把录制收尾（后台线程保存），再隐藏窗口。
        if self.recorder.is_some() {
            self.stop_recording(ctx);
        }
        self.reset_recording_window(ctx);
        self.move_window_offscreen(ctx);
        // 真正隐藏，而不是只挪到屏幕外：残留的全屏 overlay 在某些 DWM/DPI
        // 组合下会被合成器继续拉伸显示，桌面看起来像蒙了一层模糊的旧截图。
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        self.debug_log("root hide: offscreen + Visible(false)");
        // shell 会在下一次重绘前把仍在屏幕外的根窗恢复可见；这次 activate
        // 不是用户打开设置，1 秒内不要弹设置窗，否则截图结束会闪一下。
        self.suppress_activate_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(1));
        self.mode = Mode::Hidden;
        // Q6/D20：首次隐藏到托盘时提示一次入口（持久化 tray_guide_shown）。
        if self.tray.icon_ready() && !self.settings.tray_guide_shown {
            self.settings.tray_guide_shown = true;
            self.persist_settings();
            self.toast(padada_core::i18n::tr(
                self.settings.lang,
                "拍嗒已在后台运行：双击 Ctrl 截图；托盘图标若在右下角「^」内，可拖出固定",
                "Padada is running in the background: double-tap Ctrl to capture. If the tray icon is under \"^\", drag it out to pin it",
            ));
        }
        // A late copy completion must not hide a subsequent screenshot.
        // The worker owns its export and history data independently.
        self.copy_rx = None;
        self.recording = None;
        self.recording_tool = None;
        self.pending_mod_tap = None;
        self.reset_canvas_pan();
        self.selection = None;
        self.selection_is_window = false;
        self.drag = Drag::None;
        self.doc = None;
        self.active_id = None;
        self.selected = None;
        self.crop_draft = None;
        self.crop_anchor = None;
        self.text_editor = None;
        self.delete_menu = None;
        self.eyedropper = false;
        self.hide_at = None;
        // 缩略图纹理只在设置/历史可见时有意义，收起窗口就释放（30MB 级）。
        self.thumbs.clear();
        // 冻结帧与预览图（4K 屏各 24MB，还有同尺寸 GPU 纹理）也只服务这一次框选：
        // 不释放的话，截完一张图回到待机，内存会从 65MB 永久涨到 130MB+。
        // 下一次框选会重新抓屏，历史/贴图走各自的加载路径，不依赖这里的残留。
        self.frozen = None;
        self.frozen_tex = None;
        self.capture_pixels = None;
        self.window_list.clear();
        self.window_list_rx = None;
        self.preview_tex = None;
        self.beautify_canvas_tex = None;
        self.beautify_canvas_layout = None;
        self.beautify_canvas_src = None;
        self.beautify_source_rev = self.beautify_source_rev.wrapping_add(1);
        self.beautify_canvas_rev = self.beautify_canvas_rev.wrapping_add(1);
        self.beautify_panel = false;
        self.beautify_panel_rect = None;
        self.invalidate_beautify_preview_base();
        self.beautify_main_dirty = false;
        self.preview_dirty = false;
        self.live_annotations.clear();
        self.live_bake_pending = false;
        // 大块缓冲刚释放，主动把工作集还给系统（Windows 下 RSS 会立刻回落）。
        padada_platform::trim_working_set();
    }

    pub(crate) fn move_window_offscreen(&self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(0.0, 0.0)));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(2.0, 2.0)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(HIDDEN_POS, HIDDEN_POS)));
    }

    /// 以常规窗口打开设置界面（居中、可缩放、带边框）。
    pub(crate) fn show_settings_window(&mut self, ctx: &Context) {
        self.debug_log("show_settings_window");
        if self.history_popup {
            self.close_history_popup(ctx);
        }
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        if self.mode == Mode::Edit && self.doc.is_some() {
            self.resume_edit_after_settings = true;
        }
        self.mode = Mode::Settings;
        self.load_history();
        // 缩略图**不在这里预载**：61 条历史要占 30MB 级纹理，打开「通用」页用不到。
        // 真正的加载点在 view_settings 里，只有切到「历史记录」页才载。

        let list = monitors();
        let primary = list.iter().find(|m| m.primary);
        let bounds = primary
            .map(|m| m.bounds)
            .unwrap_or(Rect::new(0.0, 0.0, 1920.0, 1080.0));
        let scale = primary.map(|m| m.scale).unwrap_or(1.0);
        let (w, h) = SETTINGS_SIZE;
        // 先在逻辑点里算居中，再按「窗口 ppp / 屏幕 scale」折成视口命令。
        // 从屏幕外的隐藏窗直接打开设置时，两者可能不相等。
        let rect = Rect::new(
            bounds.x + bounds.w / 2.0 - w / 2.0,
            bounds.y + bounds.h / 2.0 - h / 2.0,
            w,
            h,
        );
        let (x, y, mut vw, mut vh) = viewport_points(rect, scale, ctx.pixels_per_point());
        let (mut x, mut y) = (x, y);
        if self.gallery && self.ui_zoom.is_some() {
            // 调试缩放：窗口物理尺寸保持不变，交给 egui 的 ppp 放大/缩小界面。
            // InnerSize 由 winit 按原生 scale 解释，这里必须用原生逻辑尺寸；
            // 位置固定到屏幕左上，避免任务栏压住截图底部。
            vw = w;
            vh = h;
            x = bounds.x + 20.0;
            y = bounds.y + 20.0;
        }

        // 重开设置窗 = 回到已保存值：清掉翻译页跨帧草稿。
        let draft_ids: Vec<egui::Id> = padada_core::translate::providers()
            .iter()
            .map(|p| egui::Id::unique(("tr-draft", p.id)))
            .collect();
        ctx.data_mut(|d| {
            for id in draft_ids {
                d.remove_temp::<padada_core::translate::ProviderForm>(id);
            }
        });

        // padada 设置窗口没有系统标题栏，顶栏由界面自绘
        self.reset_recording_window(ctx);
        // 从托盘/任务栏回来时窗口可能还是最小化状态，先还原再定位。
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(true));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(
            padada_ui::layout::WINDOW_MIN_W,
            padada_ui::layout::WINDOW_MIN_H,
        )));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(vw, vh)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(x, y)));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }
}

/// 逻辑点矩形 → egui 视口命令使用的点。
///
/// 物理像素 = 逻辑点 × `monitor_scale`。
/// egui 再乘一次当前窗口的 `pixels_per_point`，所以这里先除掉它。
/// 两者相等时倍数是 1，和「原样透传逻辑点」相同。
pub(crate) fn viewport_points(
    logical: Rect,
    monitor_scale: f32,
    pixels_per_point: f32,
) -> (f32, f32, f32, f32) {
    let ppp = if pixels_per_point.is_finite() && pixels_per_point > 0.05 {
        pixels_per_point
    } else {
        1.0
    };
    let scale = if monitor_scale.is_finite() && monitor_scale > 0.05 {
        monitor_scale
    } else {
        ppp
    };
    let k = scale / ppp;
    (logical.x * k, logical.y * k, logical.w * k, logical.h * k)
}

#[cfg(test)]
mod tests {
    use super::viewport_points;
    use padada_core::Rect;

    #[test]
    fn same_scale_passes_logical_points_through() {
        let r = Rect::new(0.0, 0.0, 1536.0, 960.0);
        assert_eq!(viewport_points(r, 2.0, 2.0), (0.0, 0.0, 1536.0, 960.0));
    }

    #[test]
    fn ppp_one_on_2x_monitor_requests_physical_size() {
        // 窗口还在屏幕外、ppp 仍是 1，屏幕 scale 是 2。
        // 不放大就会变成 1536×960 物理像素，只盖住半块 3072×1920 的屏。
        let r = Rect::new(0.0, 0.0, 1536.0, 960.0);
        assert_eq!(viewport_points(r, 2.0, 1.0), (0.0, 0.0, 3072.0, 1920.0));
    }

    #[test]
    fn one_to_one_display_is_unchanged() {
        let r = Rect::new(10.0, 20.0, 1920.0, 1080.0);
        assert_eq!(viewport_points(r, 1.0, 1.0), (10.0, 20.0, 1920.0, 1080.0));
    }
}
