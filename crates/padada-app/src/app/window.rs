//! 窗口形态的唯一实现：切换模式必须走这里，禁止在别处零散地发视口命令。

use padada_core::Rect;
use padada_platform::monitors;
use egui::{pos2, vec2, Context, ViewportCommand, WindowLevel};

use super::{Drag, Mode};

const HIDDEN_POS: f32 = -4000.0;
/// 设置窗口固定尺寸：与真机实测一致（`layout::WINDOW_W/H`，760×560，不可缩放）。
/// 界面按这个尺寸做逐像素对齐，因此不提供缩放，避免布局漂移。
const SETTINGS_SIZE: (f32, f32) = (
    padada_ui::layout::WINDOW_W,
    padada_ui::layout::WINDOW_H,
);

impl super::App {
    pub(crate) fn show_recording_window(&self, ctx: &Context) {
        let [w, h] = padada_ui::layout::recording::STOP_WINDOW_SIZE;
        let display = self.screen_bounds;
        ctx.send_viewport_cmd(ViewportCommand::Title(
            padada_ui::recording::title(self.settings.lang).into(),
        ));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(ViewportCommand::ContentProtected(true));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(
            display.x + (display.w - w) / 2.0,
            display.y + display.h / 4.0,
        )));
    }

    fn reset_recording_window(&self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::Title(padada_core::brand::NAME.into()));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::ContentProtected(false));
    }

    /// 把窗口铺满给定的矩形，并置顶、去边框、锁定尺寸。
    ///
    /// `bounds` 是**逻辑点**（[`padada_platform::monitors`] 与
    /// [`padada_platform::capture_virtual_screen`] 都已归一），
    /// egui 的 `ViewportCommand` 也吃逻辑点，因此这里**原样透传**。
    ///
    /// 历史事故：这里曾调 `physical_to_points(ctx.pixels_per_point(), bounds)`
    /// 再除一次，双屏虚拟桌面 3360×1080 被除成 1680×540，框选窗口只盖住半屏。
    /// 教训：**“上游已给的单位”和“下游要的单位”必须显式对齐，
    /// 任何一次多余的换算都会在 Retina/多屏上被放大成灾难。**
    pub(crate) fn fill_screen(&self, ctx: &Context, bounds: Rect) {
        let pos = pos2(bounds.x, bounds.y);
        let size = vec2(bounds.w, bounds.h);
        self.reset_recording_window(ctx);
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    /// 回到隐藏态：挪到屏幕外并清空所有临时状态。
    ///
    /// 注意不能用 `Visible(false)`：Windows 下窗口不可见后重绘回调会停，
    /// 双击 Ctrl 的轮询和剪贴板事件都会睡死。
    pub(crate) fn go_hidden(&mut self, ctx: &Context) {
        // 录制中退出编辑：先把录制收尾（后台线程保存），再隐藏窗口。
        if self.recorder.is_some() {
            self.stop_recording(ctx);
        }
        self.reset_recording_window(ctx);
        self.move_window_offscreen(ctx);
        self.mode = Mode::Hidden;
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
        self.eyedropper = false;
        self.hide_at = None;
    }

    pub(crate) fn move_window_offscreen(&self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(2.0, 2.0)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(HIDDEN_POS, HIDDEN_POS)));
    }

    /// 以常规窗口打开设置界面（居中、可缩放、带边框）。
    pub(crate) fn show_settings_window(&mut self, ctx: &Context) {
        self.mode = Mode::Settings;
        self.load_history();
        self.load_thumbs(ctx);

        let bounds = monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(Rect::new(0.0, 0.0, 1920.0, 1080.0));
        let (w, h) = SETTINGS_SIZE;
        // bounds 已是逻辑点；egui 的视口命令也是逻辑点，直接把窗口摆到
        // 主屏逻辑中心即可，不需要 `pixels_per_point` 参与。
        let center = pos2(
            bounds.x + bounds.w / 2.0 - w / 2.0,
            bounds.y + bounds.h / 2.0 - h / 2.0,
        );

        // padada 设置窗口没有系统标题栏，顶栏由界面自绘
        self.reset_recording_window(ctx);
        ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(center));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }
}
