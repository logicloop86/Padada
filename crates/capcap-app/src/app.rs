//! 应用编排：只做「字段聚合 + 每帧调度」。
//!
//! 业务用例全部拆到同级模块里，本文件不允许出现抓屏、绘制、存盘等具体实现：
//! - `window`        窗口形态（隐藏/全屏/设置窗口）
//! - `capture`       框选用例
//! - `edit`          标注编辑用例
//! - `output`        复制/保存/预览重建/历史写入
//! - `pin`           贴图窗口
//! - `settings_mode` 设置用例与持久化
//! - `toast`         轻提示
//! - `mode`          状态类型

mod capture;
mod edit;
mod mode;
mod output;
mod pin;
mod settings_mode;
mod toast;
mod window;

pub use mode::{Drag, Mode};
use pin::PinWindow;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use capcap_core::{Doc, Rect, Settings, Tool};
use capcap_platform::storage;
use capcap_ui::settings_panel::SettingsTab;
use capcap_ui::theme;
use egui::{Color32, TextureHandle};

pub(crate) const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct App {
    pub(crate) trigger: Receiver<()>,
    pub(crate) settings: Settings,
    pub(crate) mode: Mode,

    // 框选态
    pub(crate) frozen: Option<image::RgbaImage>,
    pub(crate) frozen_tex: Option<TextureHandle>,
    pub(crate) screen_bounds: Rect,
    pub(crate) selection: Option<Rect>,
    pub(crate) drag: Drag,
    pub(crate) hover_window: Option<(Rect, String)>,
    pub(crate) window_list: Vec<capcap_platform::windows::WindowInfo>,

    // 编辑态
    pub(crate) doc: Option<Doc>,
    pub(crate) preview_tex: Option<TextureHandle>,
    pub(crate) preview_dirty: bool,
    pub(crate) tool: Tool,
    pub(crate) color: Color32,
    pub(crate) width: f32,
    pub(crate) font_size: f32,
    pub(crate) active_id: Option<u64>,
    pub(crate) selected: Option<u64>,
    pub(crate) eyedropper: bool,
    pub(crate) text_editor: Option<edit::TextEditor>,

    // 反馈
    pub(crate) toast: Option<(String, Instant)>,
    pub(crate) hide_at: Option<Instant>,

    // 设置 / 历史
    pub(crate) history: Vec<capcap_core::history::HistoryEntry>,
    pub(crate) thumbs: HashMap<String, TextureHandle>,
    pub(crate) settings_tab: SettingsTab,
    /// 正在录制的快捷键动作（设置页「录制」按钮触发）
    pub(crate) recording: Option<capcap_core::shortcut::Action>,
    /// 正在录制的工具快捷键（工具栏页点格子触发）
    pub(crate) recording_tool: Option<capcap_core::toolbar::ToolbarItem>,
    /// 工具栏页正在拖拽的格子（拖拽期间的瞬态，不落盘）
    pub(crate) toolbar_drag: Option<capcap_ui::settings_panel::ToolbarDrag>,
    /// 工具栏页右键菜单（None = 没打开）
    pub(crate) toolbar_menu: Option<capcap_ui::settings_panel::ToolbarMenu>,
    /// 首帧设置内容区滚动偏移（`--scroll=`，用掉即清空）
    pub(crate) scroll_init: Option<f32>,
    /// 文件名「变量」按钮当前插入目标：0 = 图片模板，1 = 录制模板（跨帧记住）
    pub(crate) naming_target: u8,
    /// 最近一次截图的像素尺寸（文件名预览里 `{width}x{height}` 用它）
    pub(crate) last_capture_size: Option<(u32, u32)>,

    // 贴图
    pub(crate) pins: Vec<PinWindow>,
    pub(crate) pin_counter: u64,

    // 数据目录缓存（避免每帧重新拼路径）
    pub(crate) data_dir: PathBuf,

    /// 启动时指定的初始模式（调试入口 `--settings` / `--capture`），只消费一次。
    pub(crate) pending_initial: Option<Mode>,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        trigger: Receiver<()>,
        initial: Option<Mode>,
        initial_tab: Option<SettingsTab>,
        scroll_init: Option<f32>,
    ) -> Self {
        theme::install_fonts(
            &cc.egui_ctx,
            capcap_platform::cjk_font(),
            capcap_platform::symbol_font(),
            capcap_platform::cjk_bold_font(),
        );
        theme::apply_style(&cc.egui_ctx);

        let settings = storage::load_settings();
        Self {
            trigger,
            tool: Tool::Rect,
            color: theme::to_color(settings.default_color),
            width: settings.default_width,
            font_size: settings.default_font_size,
            settings,
            mode: Mode::Hidden,
            frozen: None,
            frozen_tex: None,
            screen_bounds: Rect::ZERO,
            selection: None,
            drag: Drag::None,
            hover_window: None,
            window_list: Vec::new(),
            doc: None,
            preview_tex: None,
            preview_dirty: false,
            active_id: None,
            selected: None,
            eyedropper: false,
            text_editor: None,
            toast: None,
            hide_at: None,
            history: Vec::new(),
            thumbs: HashMap::new(),
            settings_tab: initial_tab.unwrap_or(SettingsTab::General),
            recording: None,
            recording_tool: None,
            toolbar_drag: None,
            toolbar_menu: None,
            scroll_init,
            naming_target: 0,
            last_capture_size: None,
            pins: Vec::new(),
            pin_counter: 0,
            data_dir: storage::data_dir(),
            pending_initial: initial,
        }
    }
}

impl eframe::App for App {
    /// 窗口是透明的（自绘圆角），所以清屏必须是全透明，不能铺 egui 默认面板色。
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    /// 根视口每帧入口。0.37 起 `App::update` 已被 `App::ui` 取代。
    ///
    /// 传入的 `Ui` 无内边距、无背景，正好等于整个窗口矩形，框选遮罩直接铺满它。
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // 调试入口：首帧消费一次，之后完全走正常流程。
        if let Some(initial) = self.pending_initial.take() {
            match initial {
                Mode::Settings => self.show_settings_window(&ctx),
                Mode::Capture => self.begin_capture(&ctx),
                Mode::Hidden => self.go_hidden(&ctx),
                Mode::Edit => {}
            }
        }
        if self.trigger.try_recv().is_ok() && self.mode == Mode::Hidden {
            self.begin_capture(&ctx);
        }
        self.expire_toast();

        match self.mode {
            Mode::Hidden => {
                // 隐藏态在屏幕外保留 2×2 窗口，让事件循环与轮询保持活着。
                ctx.request_repaint_after(Duration::from_millis(60));
            }
            Mode::Capture => self.view_capture(ui),
            Mode::Edit => self.view_edit(ui),
            Mode::Settings => self.view_settings(ui),
        }

        self.update_pins(&ctx);
    }
}
