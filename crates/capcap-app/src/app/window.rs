//! 窗口形态的唯一实现：切换模式必须走这里，禁止在别处零散地发视口命令。

use capcap_core::Rect;
use capcap_platform::monitors;
use capcap_ui::map::physical_to_points;
use egui::{pos2, vec2, Context, ViewportCommand, WindowLevel};

use super::{Drag, Mode};

const HIDDEN_POS: f32 = -4000.0;
/// 设置窗口固定尺寸：与 capcap 真机实测一致（760×560，不可缩放）。
/// 界面按这个尺寸做逐像素对齐，因此不提供缩放，避免布局漂移。
const SETTINGS_SIZE: (f32, f32) = (760.0, 560.0);

impl super::App {
    /// 把窗口铺满给定的物理像素矩形，并置顶、去边框、锁定尺寸。
    pub(crate) fn fill_screen(&self, ctx: &Context, bounds: Rect) {
        let (pos, size) = physical_to_points(ctx.pixels_per_point(), bounds);
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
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
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(2.0, 2.0)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(HIDDEN_POS, HIDDEN_POS)));
        self.mode = Mode::Hidden;
        self.selection = None;
        self.drag = Drag::None;
        self.doc = None;
        self.active_id = None;
        self.selected = None;
        self.text_editor = None;
        self.eyedropper = false;
        self.hide_at = None;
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
        let ppp = ctx.pixels_per_point().max(0.1);
        let (w, h) = SETTINGS_SIZE;
        let center = pos2(
            (bounds.x + bounds.w / 2.0) / ppp - w / 2.0,
            (bounds.y + bounds.h / 2.0) / ppp - h / 2.0,
        );

        // capcap 设置窗口没有系统标题栏，顶栏由界面自绘
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(center));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }
}
