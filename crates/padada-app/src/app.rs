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

mod canvas_pan;
mod capture;
mod edit;
mod global;
mod history_popup;
mod image_picker;
mod merge_panel;
mod mode;
mod output;
mod perf_probe;
mod pin;
mod recording;
mod recording_clock;
mod update;
mod recording_exit;
mod settings_mode;
mod stitch_drawer;
pub(crate) mod timing;
mod toast;
mod tray;
mod watermark;
mod window;
mod workflow;

pub use mode::{Drag, Mode, WorkflowPreset};
use output::SaveDone;
use perf_probe::PerfProbe;
use pin::{PinCommand, PinWindow};

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use padada_platform::tray::TrayControl;
use std::time::{Duration, Instant};

use egui::{Color32, TextureHandle};
use padada_core::{Annotation, Doc, Pt, Rect, Settings, Tool};
use padada_platform::storage;
use padada_ui::settings_panel::SettingsTab;
use padada_ui::theme;

pub(crate) const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 剪贴板后台线程送给主线程的事件。差分在平台层，这里只收结果。
pub(crate) use padada_platform::clipboard::ClipboardWatchEvent as ClipboardEvent;

/// 批量上传后台线程 -> 主线程：第 index 项的结果。
pub(crate) struct BatchUploadEvent {
    pub index: usize,
    pub result: Result<String, String>,
}

/// 编辑中被切走时暂存的完整编辑态（Doc 含撤销栈）。
pub(crate) struct EditorDraft {
    doc: Doc,
    active_id: Option<u64>,
    selected: Option<u64>,
    multi: std::collections::BTreeSet<u64>,
    canvas_offset: egui::Vec2,
    canvas_zoom: f32,
    touched: u64,
}

struct PendingCapture {
    bounds: Rect,
    started: Instant,
    fullscreen: bool,
}

pub struct App {
    /// 全局快捷键服务。**必须等事件循环建好之后再启动**，见 `start_hotkeys`。
    pub(crate) hotkeys: Option<padada_platform::hotkey::HotkeyService>,
    /// 热键专用的唤醒：先打延迟探针的时间戳，再请求重绘。
    /// 其它后台线程（剪贴板/托盘/第二个实例）各用自己那份，不进延迟统计。
    hotkey_wake: Arc<dyn Fn() + Send + Sync>,
    /// 上一次真正注册到系统的绑定，避免滑块每动一下都重注册。
    pub(crate) hotkey_bound: std::collections::BTreeMap<String, String>,
    /// 平台钩子最近一次双击修饰键（设置页录制用）。
    pub(crate) pending_mod_tap: Option<u8>,
    pub(crate) tray: TrayControl,
    pub(crate) tray_events: Receiver<padada_platform::tray::TrayAction>,
    pub(crate) settings: Settings,
    pub(crate) mode: Mode,

    // 框选态
    pub(crate) frozen: Option<std::sync::Arc<image::RgbaImage>>,
    pub(crate) frozen_tex: Option<TextureHandle>,
    /// 冻结帧的像素尺寸（整屏）。进编辑器后 `frozen` 的 CPU 像素要放掉，
    /// 但坐标换算、旋转夹取、整屏判定还得知道"冻结帧多大"——尺寸留在这里。
    pub(crate) capture_pixels: Option<(u32, u32)>,
    /// 冻结帧在桌面上的逻辑点外接矩形。
    pub(crate) screen_bounds: Rect,
    /// 冻结帧每逻辑点占多少像素（= image 尺寸 / bounds 尺寸）。
    ///
    /// 三者是三个坐标空间，换算必须走这个值，不许凭 `pixels_per_point` 猜：
    /// 桌面逻辑点（`screen_bounds` / 窗口枚举）→ 冻结帧像素（`selection`）。
    pub(crate) screen_scale: f32,
    pub(crate) selection: Option<Rect>,
    /// 当前选区是否由「点选窗口」得到：决定确认时要不要加圆角与投影。
    pub(crate) selection_is_window: bool,
    pub(crate) drag: Drag,
    pub(crate) hover_window: Option<(Rect, String)>,
    pub(crate) window_list: Vec<padada_platform::windows::WindowInfo>,
    /// 框选开始时窗口枚举和抓屏并行。抓屏返回后若枚举还没完，下一帧再收。
    pub(crate) window_list_rx: Option<Receiver<Vec<padada_platform::windows::WindowInfo>>>,
    /// 开发期用（`--capture-rect=x,y,w,h`）：抓完屏直接按这个矩形进编辑器。
    ///
    /// 存在的理由：合成鼠标事件会被 Windows 的前台窗口锁定挡住，
    /// 「框选 → 编辑」这条路径没法脚本化验收。单位是**冻结帧像素**。
    pub(crate) dev_capture_rect: Option<Rect>,
    /// 仅调试：`--components` 组件总览。
    pub(crate) gallery: bool,
    /// 仅调试：组件总览分页。
    pub(crate) gallery_page: Option<usize>,
    /// 仅调试：`--ui-zoom=` 覆盖 egui 缩放（100%/150% DPI 截图用）。
    pub(crate) ui_zoom: Option<f32>,

    // 编辑态
    pub(crate) doc: Option<Doc>,
    // IDs omitted from the current texture, including the entire active spotlight mask.
    pub(crate) preview_excluded: Vec<u64>,
    pub(crate) preview_base: std::sync::Weak<image::RgbaImage>,
    pub(crate) preview_tex: Option<(TextureHandle, egui::Rect)>,
    pub(crate) preview_dirty: bool,
    /// 正在拖动/变换、由矢量叠加实时绘制的标注 id。
    ///
    /// 非空期间预览纹理**不逐帧重烘**（一帧要整图光栅 + 整图重采样 + 24MB 上传，
    /// 鼠标一动就是百毫秒级），只在进入/退出拖动时各烘一次。
    /// 这些标注同时从烘焙纹理里排除，否则拖动会留下旧位置的残影。
    pub(crate) live_annotations: Vec<u64>,
    /// 需要按最新的 live_annotations 重烘一次（进入拖动 / 松手收尾各一次）。
    pub(crate) live_bake_pending: bool,
    pub(crate) canvas_offset: egui::Vec2,
    /// 预览图缩放倍数（1.0 = 适应窗口）。Ctrl+滚轮 / Ctrl+± / Ctrl+0 控制。
    pub(crate) canvas_zoom: f32,
    pub(crate) hand_tool: bool,
    /// Space 临时抓手：只由空格按下置位，松开时若仍是它置的就复位。
    pub(crate) space_hand: bool,
    pub(crate) block: f32,
    pub(crate) magnifier_zoom: f32,
    /// 编辑态拖选区手柄时的草稿矩形（图片坐标）。
    pub(crate) frame_crop: Option<Rect>,
    pub(crate) tool: Tool,
    /// 当前样式条生效的颜色（始终等于当前工具那份 `tool_styles`，除非正在预览选中标注的样式）。
    pub(crate) color: Color32,
    /// 每种工具各自记住的样式（颜色 + 线宽 + 填充 + 字号）；切工具时读它，调样式时写它，
    /// 这样「矩形 2px 红、箭头 6px 蓝」互不影响。
    pub(crate) tool_styles: HashMap<Tool, padada_core::settings::ToolStyle>,
    pub(crate) width: f32,
    pub(crate) font_size: f32,
    /// 新画的矩形/椭圆是否填充（样式条按钮控制）。
    pub(crate) filled: bool,
    /// 描边虚线开关（矩形/椭圆/直线/箭头）。
    pub(crate) dash: bool,
    /// 新文字是否加粗。
    pub(crate) bold: bool,
    /// 新矩形是否圆角。
    pub(crate) rounded: bool,
    /// 新文字是否描边。
    pub(crate) outline: bool,
    /// 新画笔是否手绘风格。
    pub(crate) sketch: bool,
    pub(crate) active_id: Option<u64>,
    pub(crate) selected: Option<u64>,
    /// 鼠标悬停的标注 id（只用于悬停高亮）。
    pub(crate) hover: Option<u64>,
    /// 多选集合；始终包含 selected（primary），Shift 点击扩展。
    pub(crate) multi: BTreeSet<u64>,
    /// 历史页批量选择。
    pub(crate) history_selected: BTreeSet<String>,
    /// 历史页搜索词（仅视图过滤，不落盘）。
    pub(crate) history_query: String,
    /// 本地时区偏移（秒），历史列表的键盘导航/全选按本地时间过滤时使用。
    pub(crate) history_offset_secs: i64,
    /// 历史键盘光标（条目 id）。
    pub(crate) history_cursor: Option<String>,
    /// 历史来源筛选；None = 全部。
    pub(crate) history_kind: Option<padada_core::history::HistoryKind>,
    /// 独立历史弹窗是否打开。
    pub(crate) history_popup: bool,
    /// 历史弹窗键盘光标。
    pub(crate) history_popup_cursor: usize,
    /// 刘海面板位置缓存：只在打开时取一次主屏，避免每帧枚举显示器。
    pub(crate) history_popup_pos: Option<[f32; 2]>,
    /// 合并图片布局选择浮窗是否打开（竖向 / 横向 / 2×2）。
    pub(crate) merge_panel: bool,
    /// 托盘入口带入的工作流预设：框选确认后一次性消费。
    pub(crate) pending_workflow: Option<WorkflowPreset>,
    /// 凭证模式（默认马赛克 + 凭证水印 + 自动打码入口）。
    pub(crate) credential_mode: bool,
    /// 凭证水印开关（样式条「凭证水印」胶囊）。
    pub(crate) credential_watermark: bool,
    /// 自动打码后台 OCR 的结果通道。
    pub(crate) auto_mask_rx: Option<Receiver<Result<Vec<Rect>, String>>>,
    /// 最近一帧画布在屏幕上的矩形（翻译浮窗贴选区右侧用）。
    pub(crate) last_image_rect: Option<egui::Rect>,
    /// 翻译浮窗是否要贴到画布右侧（截图即译入口）。
    pub(crate) translate_panel_anchor_right: bool,
    /// 历史竖拼抽屉是否打开。
    pub(crate) stitch_drawer: bool,
    /// 竖拼抽屉勾选的条目 id。
    pub(crate) stitch_selected: BTreeSet<String>,
    /// 竖拼抽屉的缩略图纹理。
    pub(crate) stitch_tex: HashMap<String, egui::TextureHandle>,
    /// 首次进入业务工作流时显示的一行轻提示（36pt 胶囊，不阻塞）。
    pub(crate) workflow_hint: Option<String>,
    /// 标注剪贴板（Ctrl+C / Ctrl+V）。
    pub(crate) annotation_clipboard: Option<Vec<Annotation>>,
    /// 裁剪工具拖拽中的矩形（图片坐标）；None = 没在拖。
    pub(crate) crop_draft: Option<Rect>,
    pub(crate) crop_anchor: Option<Pt>,
    /// 当前选中的表情（表情工具单击画布时放置）。
    pub(crate) emoji: String,
    /// 右键删除菜单的锚点（屏幕点）；None = 菜单没开。
    pub(crate) delete_menu: Option<egui::Pos2>,
    pub(crate) eyedropper: bool,
    /// 编辑器里的展开调色盘是否打开。
    pub(crate) color_panel: bool,
    pub(crate) text_editor: Option<edit::TextEditor>,

    // 反馈
    pub(crate) toast: Option<(String, Instant)>,
    pub(crate) hide_at: Option<Instant>,

    // 设置 / 历史
    pub(crate) history: Vec<padada_core::history::HistoryEntry>,
    pub(crate) thumbs: HashMap<String, TextureHandle>,
    pub(crate) settings_tab: SettingsTab,
    /// 录制页的麦克风名字。只在进入该页时问一次系统，避免每帧枚举设备。
    pub(crate) mic_device_names: Vec<String>,
    pub(crate) mic_devices_ready: bool,
    /// 正在录制的快捷键动作（设置页「录制」按钮触发）
    pub(crate) recording: Option<padada_core::shortcut::Action>,
    /// 双击修饰键录制的瞬态：上次按下的修饰键与四个键的上一帧状态。
    pub(crate) rec_mod_last: Option<(u8, Instant)>,
    pub(crate) rec_mod_down: [bool; 4],
    /// 正在录制的工具快捷键（工具栏页点格子触发）
    pub(crate) recording_tool: Option<padada_core::toolbar::ToolbarItem>,
    /// 工具栏页正在拖拽的格子（拖拽期间的瞬态，不落盘）
    pub(crate) toolbar_drag: Option<padada_ui::settings_panel::ToolbarDrag>,
    /// 工具栏页右键菜单（None = 没打开）
    pub(crate) toolbar_menu: Option<padada_ui::settings_panel::ToolbarMenu>,
    /// 首帧设置内容区滚动偏移（`--scroll=`，用掉即清空）
    pub(crate) scroll_init: Option<f32>,
    /// 文件名「变量」按钮当前插入目标：0 = 图片模板，1 = 录制模板（跨帧记住）
    pub(crate) naming_target: u8,
    /// 最近一次截图的像素尺寸（文件名预览里 `{width}x{height}` 用它）
    pub(crate) last_capture_size: Option<(u32, u32)>,
    /// 倒计时截止时刻与目标屏（逻辑点）；None = 不在倒计时。
    pub(crate) countdown_until: Option<Instant>,
    pub(crate) countdown_bounds: Option<Rect>,
    pub(crate) countdown_total: u32,
    /// 倒计时归零后待抓屏的目标屏；等窗口移出屏幕后再抓，避免拍到自身。
    pub(crate) countdown_pending_capture: Option<Rect>,
    pending_capture: Option<PendingCapture>,
    /// 后台 OCR 的结果通道（None = 没在识别）。
    pub(crate) ocr_rx: Option<Receiver<Result<String, String>>>,
    /// 最近一次发起的 OCR provider id，用于结果面板来源标识。
    pub(crate) ocr_last_provider: Option<String>,
    /// 云端 OCR 等待时的取消位（Azure 轮询会检查）。
    pub(crate) ocr_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// OCR 结果面板；None = 没有结果面板。
    pub(crate) ocr_panel: Option<crate::app::edit::ocr_panel::OcrPanel>,
    /// 上一帧 OCR 面板的屏幕矩形，用于把画布输入挡在外面。
    pub(crate) ocr_panel_rect: Option<egui::Rect>,
    /// OCR 面板位置（自定义无标题栏窗口的拖动状态）。
    pub(crate) ocr_panel_pos: Option<egui::Pos2>,
    /// 美化面板与预览纹理、壁纸缓存。
    pub(crate) beautify_panel: bool,
    pub(crate) beautify_panel_rect: Option<egui::Rect>,
    pub(crate) beautify_preview: Option<egui::TextureHandle>,
    /// 主画布用的整张美化结果纹理与布局（输出尺寸、源图偏移）。
    pub(crate) beautify_canvas_tex: Option<egui::TextureHandle>,
    pub(crate) beautify_canvas_layout: Option<((u32, u32), (u32, u32))>,
    pub(crate) beautify_main_dirty: bool,
    pub(crate) beautify_preview_worker:
        Option<crate::app::edit::beautify_worker::BackgroundWorker<
            crate::app::edit::beautify_worker::PreviewJob,
            crate::app::edit::beautify_worker::PreviewResult,
        >>,
    pub(crate) beautify_preview_in_flight: bool,
    pub(crate) beautify_preview_rev: u64,
    pub(crate) beautify_preview_applied_rev: u64,
    pub(crate) beautify_preview_base: Option<(std::sync::Arc<image::RgbaImage>, f32)>,
    pub(crate) beautify_preview_base_token: u64,
    pub(crate) beautify_canvas_worker:
        Option<crate::app::edit::beautify_worker::BackgroundWorker<
            crate::app::edit::beautify_worker::CanvasJob,
            crate::app::edit::beautify_worker::CanvasResult,
        >>,
    pub(crate) beautify_canvas_in_flight: bool,
    pub(crate) beautify_canvas_rev: u64,
    pub(crate) beautify_canvas_applied_rev: u64,
    pub(crate) beautify_source_rev: u64,
    pub(crate) beautify_canvas_src: Option<std::sync::Arc<image::RgbaImage>>,
    pub(crate) beautify_persist_at: Option<std::time::Instant>,
    pub(crate) beautify_wallpaper: Option<std::sync::Arc<image::RgbaImage>>,
    pub(crate) beautify_wallpaper_rx:
        Option<Receiver<Option<(String, std::sync::Arc<image::RgbaImage>)>>>,
    /// 截图翻译（OCR + 在线翻译）的结果通道。
    pub(crate) translate_rx: Option<Receiver<Result<(String, String, bool), String>>>,
    pub(crate) translate_panel: Option<crate::app::edit::translate_panel::TranslatePanel>,
    pub(crate) translate_panel_rect: Option<egui::Rect>,
    pub(crate) translate_panel_pos: Option<egui::Pos2>,
    /// 图床上传的结果通道，以及本次使用的提供商 id（用于写日志）。
    pub(crate) upload_rx: Option<Receiver<Result<String, String>>>,
    pub(crate) upload_provider: Option<String>,
    /// 当前上传是否是设置页的「测试上传」（成功不复制链接）。
    pub(crate) upload_is_test: bool,
    /// 历史页批量上传队列（None = 没有队列）。
    pub(crate) upload_queue: Option<padada_core::upload_queue::UploadQueue>,
    /// 当前是否有批量上传任务在后台跑。
    pub(crate) upload_queue_busy: bool,
    /// 队列结束的汇总 Toast 是否已弹过（重试后重置）。
    pub(crate) upload_queue_notified: bool,
    /// 批量队列使用的图床 id（写日志与 UI 显示）。
    pub(crate) upload_queue_provider: Option<String>,
    /// 批量上传单项完成事件的通道。
    pub(crate) upload_batch_tx: Sender<BatchUploadEvent>,
    pub(crate) upload_batch_rx: Receiver<BatchUploadEvent>,
    /// 后台保存（编码 + 落盘 + 写历史）的结果通道。
    pub(crate) save_rx: Option<Receiver<SaveDone>>,
    /// 后台复制（压缩 + 剪贴板 + 历史）的完成信号。
    pub(crate) copy_rx: Option<Receiver<Result<(), String>>>,
    /// 后台文本导出（OCR 结果 → .txt）的完成信号。
    pub(crate) text_export_rx: Option<Receiver<output::TextExportDone>>,
    /// 历史多选批量导出的完成信号。
    pub(crate) batch_export_rx: Option<Receiver<output::BatchExportDone>>,
    /// 图片水印预加载（导出线程共享；路径变化时重读）。
    pub(crate) watermark_image: Option<std::sync::Arc<image::RgbaImage>>,
    /// 图片水印的预览纹理（只在编辑窗口用）。
    pub(crate) watermark_tex: Option<egui::TextureHandle>,
    /// 复制提示浮窗：编辑器已经立刻收起，提示改用独立小窗口显示到点为止。
    pub(crate) toast_view_until: Option<std::time::Instant>,
    pub(crate) toast_view_level: u8,
    pub(crate) toast_view_text: Option<String>,
    /// 后台写历史（PNG 编码 + 缩略图）完成后回传条目。
    pub(crate) history_done_tx: std::sync::mpsc::Sender<padada_core::history::HistoryEntry>,
    pub(crate) history_done_rx: Receiver<padada_core::history::HistoryEntry>,
    /// 保存对话框期间是否把编辑窗口临时降成了普通层。
    pub(crate) save_lowered: bool,
    /// 文本导出对话框期间是否把编辑窗口临时降成了普通层。
    pub(crate) text_export_lowered: bool,
    /// 历史缩略图后台解码的结果通道。
    pub(crate) thumb_rx: Option<Receiver<(String, image::RgbaImage)>>,
    image_picker: image_picker::ImagePicker,
    /// 正在录制时的句柄与开始时间；保存结果走 record_rx。
    pub(crate) scroll: Option<crate::app::mode::ScrollCapture>,
    /// 滚动截图时按 P 放大查看已拼接的长图。
    pub(crate) scroll_preview_open: bool,
    pub(crate) scroll_preview_zoom: f32,
    pub(crate) scroll_preview_offset: egui::Vec2,
    pub(crate) scroll_preview_tex: Option<egui::TextureHandle>,
    pub(crate) scroll_preview_at: std::time::Instant,
    /// 预览纹理重建节流时间戳（全屏大图时每笔都重建会拖慢输入）。
    pub(crate) preview_last: std::time::Instant,
    /// 画布显示的物理像素尺寸（按 8px 量化），预览按它烘焙以命中 1:1 直拷。
    pub(crate) last_image_px: Option<(u32, u32)>,
    /// `last_image_px` 是为哪张底图算的。换图/裁剪/旋转/撤销换图后自动失效，
    /// 不依赖各入口手动复位。
    pub(crate) preview_target_src: std::sync::Weak<image::RgbaImage>,
    /// 预览纹理里已烘焙的标注数量（之后的用矢量叠加，不等导出）。
    pub(crate) baked: usize,
    pub(crate) recorder: Option<Box<dyn padada_platform::record::Recorder>>,
    pub(crate) gif: Option<recording::GifSession>,
    pub(crate) record_started: Option<Instant>,
    pub(crate) pending_record: Option<padada_platform::record::RecordRequest>,
    pub(crate) record_rx: Option<Receiver<Result<PathBuf, String>>>,
    pub(crate) update_info: Option<padada_core::update::UpdateInfo>,
    /// 自动下载状态机（唯一的状态源；显示文案/进度都从它派生）。
    pub(crate) update_state: padada_core::update::AutoUpdateState,
    /// 已下载并校验完成、等待安装的更新。
    pub(crate) update_ready: Option<padada_core::update::ReadyUpdate>,
    /// 最近一次更新失败的原因（关于页错误日志显示）。
    pub(crate) update_error: Option<String>,
    pub(crate) update_status: String,
    /// 本次检查是否由用户手动触发（手动检查发现新版本后总是下载）。
    pub(crate) update_manual_check: bool,
    /// 最后一次写进托盘提示的下载百分比（每 10% 更新一次，避免刷爆托盘线程）。
    pub(crate) update_tray_pct: Option<u32>,
    pub(crate) update_check_rx: Option<Receiver<Result<(Option<padada_core::update::UpdateInfo>, String), String>>>,
    pub(crate) update_download_rx: Option<Receiver<update::DownloadEvent>>,
    pub(crate) update_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(crate) update_startup_at: Option<Instant>,
    /// 刚隐藏根窗口后，忽略由我们自己恢复可见触发的 activate，避免闪设置窗。
    pub(crate) suppress_activate_until: Option<Instant>,
    pub(crate) record_output: Option<PathBuf>,
    /// 录制格式为「手动选择」：先录到临时 MP4，停止后再弹保存/格式选择。
    pub(crate) record_manual: bool,
    pub(crate) record_default_name: Option<String>,
    /// 本次停止是否丢弃录制（控制条 ×）。
    pub(crate) record_discard: bool,
    /// 手动保存的异步文件对话框结果。
    pub(crate) record_save_rx: Option<Receiver<Option<PathBuf>>>,
    pub(crate) record_save_meta: Option<(PathBuf, String)>,
    /// 录制区红虚线覆盖窗（平台能力；Drop 即关闭）。
    pub(crate) record_frame: Option<padada_platform::record_frame::RecordFrame>,
    pub(crate) record_paused_at: Option<Instant>,
    pub(crate) record_paused_total: Duration,
    /// 剪贴板文本变化（后台线程轮询，主线程只收结果）。
    pub(crate) clipboard_rx: Receiver<ClipboardEvent>,
    /// 当前正在编辑的历史条目 id（上一张/下一张快捷键用）。
    pub(crate) current_history: Option<String>,
    /// 历史图按 id 暂存的编辑草稿；切回同一张时恢复。
    pub(crate) editor_drafts: std::collections::BTreeMap<String, EditorDraft>,
    pub(crate) editor_draft_clock: u64,
    /// 从编辑器打开设置，关闭设置后回到编辑。
    pub(crate) resume_edit_after_settings: bool,
    /// 钉图「另存为」的后台结果。
    pub(crate) pin_save_rx: Option<Receiver<Result<std::path::PathBuf, String>>>,
    pub(crate) pin_render_rx: Option<Receiver<image::RgbaImage>>,

    // 贴图
    pub(crate) pins: Vec<PinWindow>,
    /// 贴图窗口发回主线程的动作（编辑等）。
    pub(crate) pin_commands: Arc<Mutex<Vec<PinCommand>>>,
    pub(crate) pin_counter: u64,

    // 数据目录缓存（避免每帧重新拼路径）
    pub(crate) data_dir: PathBuf,

    /// 启动时指定的初始模式（调试入口 `--settings` / `--capture`），只消费一次。
    pub(crate) pending_initial: Option<Mode>,
    /// 命令行传入的图片（资源管理器「打开方式」/拖到 exe）：首帧打开第一张。
    pub(crate) pending_image: Option<std::path::PathBuf>,

    /// 帧时间探针（`--bench`）。只统计，不改变任何业务行为。
    pub(crate) bench: Option<Bench>,

    /// 系统授权状态（后台线程查、主线程只读缓存）。
    ///
    /// 绝不能改成每帧直接 `permission_states()`：那是三次同步 XPC 到 tccd，
    /// 实测 21.5ms/帧，会把整窗帧率从 82 拖到 37。详见 `permission_watch.rs`。
    pub(crate) perm: padada_platform::PermissionWatch,

    /// `show-settings.req` 上次看到的时间戳。后台线程发现它变了才叫醒界面。
    show_req_seen: Option<std::time::SystemTime>,

    /// 开发期唤起延迟探针（`--perf-probe=<n>`）。正常启动是 None。
    pub(crate) perf_probe: Option<PerfProbe>,

    /// 设置页「保存目录 / 录制目录」两行文案的缓存（含算它时的两个原始设置值）。
    ///
    /// 这两行背后是 `save_dir()`（含 create_dir_all）与路径展开，都是系统调用；
    /// 帧内每帧算一次等于每帧两次建目录。缓存以「原始设置值」为键：任何一处改了
    /// 目录（选目录 / 恢复默认）下一帧自动重算，不需要在每个写入点记得手动失效。
    pub(crate) dir_labels: Option<(String, String)>,
    pub(crate) dir_labels_src: (Option<String>, Option<String>),
    /// 文件名预览的 daily 计数缓存（保存目录, 录制目录）与缓存键（两目录+日期）。
    pub(crate) naming_daily: (u32, u32),
    pub(crate) naming_daily_key: Option<(String, String, String)>,
}

impl App {
    /// 资源管理器/命令行图片：首帧作为底图进编辑器。
    pub fn set_initial_image(&mut self, path: std::path::PathBuf) {
        self.pending_image = Some(path);
    }

    /// 开发期入口：`--capture-rect=x,y,w,h`（冻结帧像素）。
    ///
    /// 合成鼠标事件会被 Windows 的前台窗口锁定挡住，故给一个参数直接进编辑器，
    /// 让「框选 → 编辑」这条路径可以脚本化验收。不改变任何业务行为。
    pub fn set_dev_capture_rect(&mut self, rect: Option<Rect>) {
        self.dev_capture_rect = rect;
    }

    /// 仅调试：组件总览。
    pub fn set_gallery(&mut self, on: bool) {
        self.gallery = on;
    }

    /// 仅调试：覆盖 egui 缩放（1.0 = 100% DPI，1.5 = 150% DPI）。
    pub fn set_ui_zoom(&mut self, zoom: Option<f32>) {
        self.ui_zoom = zoom;
    }

    /// 仅调试：组件总览分页。
    pub fn set_gallery_page(&mut self, page: Option<usize>) {
        self.gallery_page = page;
    }

    pub fn new(
        ctx: &egui::Context,
        initial: Option<Mode>,
        initial_tab: Option<SettingsTab>,
        scroll_init: Option<f32>,
    ) -> Self {
        theme::install_fonts(
            ctx,
            padada_platform::cjk_font(),
            padada_platform::symbol_font(),
            padada_platform::cjk_bold_font(),
            padada_platform::emoji_font(),
        );
        theme::apply_style(ctx);
        // 启动形态可能是隐藏（--tray）或设置窗；让外壳在第一次 about_to_wait 就应用正确的
        // 根窗口样式（Alt-Tab / 任务栏按钮），不用等第一帧 ui。
        padada_shell::set_root_hidden(matches!(initial, Some(Mode::Hidden)));

        let settings = storage::load_settings();
        // 启动即回写一次：把旧项目名的文件名模板迁移成 Padada 后立刻落盘，
        // 用户哪怕直接强杀进程，磁盘上的配置也不会再出现别的项目名。
        // 文件坏到修不了时不要回写：否则出厂默认会盖掉用户原来的配置。
        if storage::persist_loaded_settings() {
            let _ = storage::save_settings(&settings);
        }
        let wake_ctx = ctx.clone();
        let wake: std::sync::Arc<dyn Fn() + Send + Sync> =
            std::sync::Arc::new(move || wake_ctx.request_repaint());
        // 热键单独一份：先打延迟探针的时间戳，再叫醒界面。
        // 其它后台线程（剪贴板/托盘/第二个实例）不参与唤起延迟统计。
        let hotkey_wake: std::sync::Arc<dyn Fn() + Send + Sync> = {
            let inner = wake.clone();
            std::sync::Arc::new(move || {
                // 先记触发点与事件入队，再叫醒界面：两笔都是"这一声之前"的事。
                timing::on_hotkey();
                inner();
                timing::on_enqueued();
            })
        };
        // 剪贴板、托盘、热键、第二个实例都在自己的线程里等系统消息，
        // 有事才叫醒界面。隐藏态不再靠定时器空转。
        let clipboard_rx = padada_platform::clipboard::spawn_clipboard_watch(wake.clone());
        spawn_show_request_watch(wake.clone());
        padada_platform::single_instance::spawn_show_wake(wake.clone());
        let (tray, tray_events) = padada_platform::tray::spawn_tray(wake.clone());
        let (history_done_tx, history_done_rx) = std::sync::mpsc::channel();
        let (upload_batch_tx, upload_batch_rx) = std::sync::mpsc::channel();
        // 每种工具的样式从设置恢复；没记过的工具先种成默认样式（红 + 默认线宽）。
        // 这样切到椭圆调绿/调粗之后，从没调过的箭头仍是默认红，不会继承椭圆的样式。
        let default_style = padada_core::settings::ToolStyle::fallback(&settings);
        let mut tool_styles: HashMap<Tool, padada_core::settings::ToolStyle> =
            settings.tool_styles.clone();
        for tool in Tool::ALL {
            tool_styles.entry(tool).or_insert(default_style);
        }
        let rect_style = tool_styles
            .get(&Tool::Rect)
            .copied()
            .unwrap_or(default_style);
        let color = theme::to_color(rect_style.color);
        let (beautify_wallpaper_tx, beautify_wallpaper_rx) = std::sync::mpsc::channel();
        let beautify_wallpaper_rx = {
            let path = settings.beautify.wallpaper_path.trim().to_owned();
            if path.is_empty() {
                None
            } else {
                let wake = wake.clone();
                std::thread::spawn(move || {
                    let out = image::open(&path).ok().map(|img| {
                        (path, std::sync::Arc::new(img.to_rgba8()))
                    });
                    let _ = beautify_wallpaper_tx.send(out);
                    wake();
                });
                Some(beautify_wallpaper_rx)
            }
        };
        // 数据目录在构造前算一次：更新就绪标记与失败日志都放在它下面。
        let data_dir = storage::data_dir();
        let mut app = Self {
            // 热键线程推迟到首帧再起：见 start_hotkeys 的注释。
            hotkeys: None,
            hotkey_wake,
            hotkey_bound: settings.shortcuts.clone(),
            pending_mod_tap: None,
            tray,
            tray_events,
            tool: Tool::Rect,
            color,
            tool_styles,
            width: rect_style.width,
            font_size: rect_style.font_size,
            filled: rect_style.filled,
            dash: rect_style.dash,
            bold: rect_style.bold,
            rounded: rect_style.rounded,
            outline: rect_style.outline,
            sketch: rect_style.sketch,
            settings,
            mode: Mode::Hidden,
            frozen: None,
            frozen_tex: None,
            capture_pixels: None,
            screen_bounds: Rect::ZERO,
            screen_scale: 1.0,
            selection: None,
            selection_is_window: false,
            drag: Drag::None,
            hover_window: None,
            window_list: Vec::new(),
            window_list_rx: None,
            dev_capture_rect: None,
            gallery: false,
            gallery_page: None,
            ui_zoom: None,
            doc: None,
            preview_excluded: Vec::new(),
            preview_base: Default::default(),
            preview_tex: None,
            preview_dirty: false,
            live_annotations: Vec::new(),
            live_bake_pending: false,
            canvas_offset: egui::Vec2::ZERO,
            canvas_zoom: 1.0,
            hand_tool: false,
            space_hand: false,
            block: 10.0,
            magnifier_zoom: 2.0,
            frame_crop: None,
            active_id: None,
            selected: None,
            hover: None,
            multi: BTreeSet::new(),
            history_selected: BTreeSet::new(),
            history_query: String::new(),
            history_offset_secs: 0,
            history_cursor: None,
            history_kind: None,
            // 调试：PADADA_DEBUG_HISTORY=1 启动即打开历史面板，便于截图核对缩略图。
            history_popup: std::env::var_os("PADADA_DEBUG_HISTORY").is_some(),
            history_popup_cursor: 0,
            history_popup_pos: None,
            merge_panel: false,
            // 验收/调试：PADADA_WORKFLOW=credential|translate|steps|ocr|scroll|compare
            // 让 --capture-rect 启动时直接带上工作流预设。
            pending_workflow: std::env::var("PADADA_WORKFLOW").ok().and_then(|v| {
                match v.as_str() {
                    "translate" => Some(WorkflowPreset::Translate),
                    "compare" => Some(WorkflowPreset::Compare),
                    "scroll" => Some(WorkflowPreset::Scroll),
                    "ocr" => Some(WorkflowPreset::Ocr),
                    "credential" => Some(WorkflowPreset::Credential),
                    "steps" => Some(WorkflowPreset::Steps),
                    "upload" => Some(WorkflowPreset::UploadAfter),
                    _ => None,
                }
            }),
            credential_mode: false,
            credential_watermark: false,
            auto_mask_rx: None,
            last_image_rect: None,
            translate_panel_anchor_right: false,
            stitch_drawer: false,
            stitch_selected: BTreeSet::new(),
            stitch_tex: HashMap::new(),
            workflow_hint: None,
            annotation_clipboard: None,
            crop_draft: None,
            crop_anchor: None,
            emoji: "😀".to_string(),
            delete_menu: None,
            eyedropper: false,
            // 默认收起：点四色格子再展开 40 色面板；默认色仍是第一种（红）。
            color_panel: false,
            text_editor: None,
            toast: None,
            hide_at: None,
            history: Vec::new(),
            thumbs: HashMap::new(),
            settings_tab: initial_tab.unwrap_or(SettingsTab::General),
            mic_device_names: Vec::new(),
            mic_devices_ready: false,
            recording: None,
            rec_mod_last: None,
            rec_mod_down: [false; 4],
            recording_tool: None,
            toolbar_drag: None,
            toolbar_menu: None,
            scroll_init,
            show_req_seen: show_request_mtime(),
            perf_probe: None,
            dir_labels: None,
            dir_labels_src: (None, None),
            naming_daily: (1, 1),
            naming_daily_key: None,
            naming_target: 0,
            last_capture_size: None,
            countdown_until: None,
            countdown_bounds: None,
            countdown_total: 0,
            countdown_pending_capture: None,
            pending_capture: None,
            ocr_rx: None,
            ocr_last_provider: None,
            ocr_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            ocr_panel: None,
            ocr_panel_rect: None,
            ocr_panel_pos: None,
            beautify_panel: false,
            beautify_panel_rect: None,
            beautify_preview: None,
            beautify_canvas_tex: None,
            beautify_canvas_layout: None,
            beautify_main_dirty: false,
            beautify_preview_worker: None,
            beautify_preview_in_flight: false,
            beautify_preview_rev: 0,
            beautify_preview_applied_rev: 0,
            beautify_preview_base: None,
            beautify_preview_base_token: 0,
            beautify_canvas_worker: None,
            beautify_canvas_in_flight: false,
            beautify_canvas_rev: 0,
            beautify_canvas_applied_rev: 0,
            beautify_source_rev: 0,
            beautify_canvas_src: None,
            beautify_persist_at: None,
            beautify_wallpaper: None,
            beautify_wallpaper_rx,
            translate_rx: None,
            translate_panel: None,
            translate_panel_rect: None,
            translate_panel_pos: None,
            upload_rx: None,
            upload_provider: None,
            upload_is_test: false,
            upload_queue: None,
            upload_queue_busy: false,
            upload_queue_notified: false,
            upload_queue_provider: None,
            upload_batch_tx,
            upload_batch_rx,
            save_rx: None,
            copy_rx: None,
            text_export_rx: None,
            batch_export_rx: None,
            watermark_image: None,
            watermark_tex: None,
            toast_view_until: None,
            toast_view_level: 0,
            toast_view_text: None,
            history_done_tx,
            history_done_rx,
            save_lowered: false,
            text_export_lowered: false,
            thumb_rx: None,
            image_picker: image_picker::ImagePicker::new(),
            scroll: None,
            scroll_preview_open: false,
            scroll_preview_zoom: 1.0,
            scroll_preview_offset: egui::Vec2::ZERO,
            scroll_preview_tex: None,
            scroll_preview_at: std::time::Instant::now(),
            preview_last: std::time::Instant::now(),
            last_image_px: None,
            preview_target_src: std::sync::Weak::new(),
            baked: 0,
            recorder: None,
            gif: None,
            record_started: None,
            pending_record: None,
            record_rx: None,
            update_info: None,
            update_state: padada_core::update::AutoUpdateState::Idle,
            update_ready: None,
            update_error: None,
            update_status: String::new(),
            update_manual_check: false,
            update_tray_pct: None,
            update_check_rx: None,
            update_download_rx: None,
            update_cancel: None,
            update_startup_at: Some(Instant::now() + std::time::Duration::from_secs(5)),
            suppress_activate_until: None,
            record_output: None,
            record_manual: false,
            record_default_name: None,
            record_discard: false,
            record_save_rx: None,
            record_save_meta: None,
            record_frame: None,
            record_paused_at: None,
            record_paused_total: Duration::ZERO,
            clipboard_rx,
            current_history: None,
            editor_drafts: std::collections::BTreeMap::new(),
            editor_draft_clock: 0,
            resume_edit_after_settings: false,
            pin_save_rx: None,
            pin_render_rx: None,
            pins: Vec::new(),
            pin_commands: Arc::new(Mutex::new(Vec::new())),
            pin_counter: 0,
            data_dir: data_dir.clone(),
            pending_initial: initial,
            pending_image: None,
            bench: std::env::args()
                .any(|a| a == "--bench")
                .then(Bench::default),
            perm: padada_platform::PermissionWatch::spawn(),
        };
        // 启动路径的一次性更新状态恢复（不在 UI 帧里）：
        // 1) 自动下载开关 → 初始状态（关 = Disabled）；
        // 2) 上次已下载好的更新（ready.json）→ 恢复 Ready，让「下次退出自动安装」跨重启成立；
        // 3) 上次失败原因（错误日志 + 安装脚本回滚 note）→ 关于页错误日志。
        padada_core::update::advance_auto_update(
            &mut app.update_state,
            padada_core::update::AutoUpdateEvent::SetAutoDownload(
                app.settings.auto_download_update,
            ),
        );
        app.update_error = storage::load_update_error();
        if let Some(ready) = storage::load_ready_update() {
            if std::path::Path::new(&ready.staged).exists() {
                app.update_state = padada_core::update::AutoUpdateState::Ready;
                app.update_status = format!("更新已就绪 v{}", ready.version);
                app.update_ready = Some(ready);
                // 已就绪视为成功路径：清掉上次失败日志。
                app.update_error = None;
                storage::clear_update_error();
            } else {
                // 暂存文件被系统清理：丢弃标记，提示重新检查更新。
                storage::clear_ready_update();
                app.record_update_failure("上次下载的更新文件已丢失，请重新检查更新");
            }
        }
        if let Some(note) = padada_platform::update::take_failure_note() {
            app.record_update_failure(note.clone());
            app.toast(note);
        }
        app.apply_debug_hooks();
        app.sync_tray();
        // 图片水印只在启动时读一次；之后路径变化由设置动作触发重读。
        app.reload_watermark_image();
        app
    }

    /// 开发期截图钩子：只有显式设置环境变量才生效，正常启动不进入任何分支。
    ///
    /// - `PADADA_DEBUG_TOAST=<文本>`：启动即弹一条长驻提示，便于拍 1/2/3 行截图；
    /// - `PADADA_DEBUG_UPDATE=available|progress`：打开「关于」页时注入假的更新信息。
    fn apply_debug_hooks(&mut self) {
        if let Ok(text) = std::env::var("PADADA_DEBUG_TOAST") {
            if !text.is_empty() {
                self.toast(text.clone());
                let until = Instant::now() + std::time::Duration::from_secs(120);
                self.toast_view_until = Some(until);
                self.toast = Some((text, until));
            }
        }
        if std::env::var_os("PADADA_DEBUG_UPLOAD_QUEUE").is_some() {
            // 截图/布局核对用：注入一份已结束的队列（成功/失败/跳过各一项）。
            self.upload_queue = Some(padada_core::upload_queue::UploadQueue::new(vec![
                padada_core::upload_queue::QueueItem {
                    id: "debug-ok".to_owned(),
                    label: "2026-12-14 10:00".to_owned(),
                    state: padada_core::upload_queue::ItemState::Done(
                        "https://img.example/a.png".to_owned(),
                    ),
                },
                padada_core::upload_queue::QueueItem {
                    id: "debug-fail".to_owned(),
                    label: "2026-12-14 10:01".to_owned(),
                    state: padada_core::upload_queue::ItemState::Failed(
                        "请求限流（HTTP 429）".to_owned(),
                    ),
                },
                padada_core::upload_queue::QueueItem {
                    id: "debug-skip".to_owned(),
                    label: "note.txt".to_owned(),
                    state: padada_core::upload_queue::ItemState::Skipped(
                        "仅图片历史可上传".to_owned(),
                    ),
                },
            ]));
            self.upload_queue_provider = Some("custom-http".to_owned());
            self.upload_queue_notified = true;
        }
        if let Ok(which) = std::env::var("PADADA_DEBUG_TRANSLATE_EXPAND") {
            for p in padada_core::translate::providers() {
                let form = self
                    .settings
                    .translate
                    .forms
                    .entry(p.id.to_owned())
                    .or_default();
                form.expanded = p.id == which.as_str();
            }
        }
        if let Ok(mode) = std::env::var("PADADA_DEBUG_UPDATE") {
            use padada_core::update::{AutoUpdateState, UpdateAsset, UpdateInfo};
            let notes = std::env::var("PADADA_DEBUG_UPDATE_NOTES").unwrap_or_else(|_| {
                "• 修复 Toast 多行高度与截断\n• 翻译页卡片间距与输入框居中\n• 更新弹窗遮罩与行高"
                    .to_owned()
            });
            self.update_info = Some(UpdateInfo {
                version: "9.9.9".to_owned(),
                notes,
                asset_key: padada_core::update::WINDOWS_ASSET.to_owned(),
                asset: UpdateAsset {
                    urls: Vec::new(),
                    sha256: String::new(),
                    size: 1000,
                },
            });
            // 仅用于截图核对：available / progress / ready / failed。
            self.update_state = match mode.as_str() {
                "progress" => AutoUpdateState::Downloading {
                    got: 410,
                    total: 1000,
                },
                "ready" => AutoUpdateState::Ready,
                "failed" => AutoUpdateState::Failed("下载失败：连接被重置".to_owned()),
                _ => AutoUpdateState::Idle,
            };
            self.update_status = match mode.as_str() {
                "progress" => "正在下载 v9.9.9…".to_owned(),
                "ready" => "更新已就绪 v9.9.9".to_owned(),
                "failed" => "更新失败：下载失败：连接被重置".to_owned(),
                _ => "发现新版本 v9.9.9（来源：Gitee）".to_owned(),
            };
            if mode == "failed" {
                self.update_error = Some("下载失败：连接被重置".to_owned());
            }
        }
    }
}

impl App {
    /// 后台导出线程用：拿走设置与壁纸，不碰 UI。
    pub(crate) fn beautify_parts(
        &self,
    ) -> (
        padada_core::beautify::BeautifySettings,
        Option<std::sync::Arc<image::RgbaImage>>,
    ) {
        (self.settings.beautify.clone(), self.beautify_wallpaper.clone())
    }

    /// 轻量排障日志：只在“显示/热键”这类关键路径写一行，超过 256KB 自截断。
    pub(crate) fn debug_log(&self, msg: &str) {
        use std::io::Write;
        // 抓屏路径会调用这里。默认不碰磁盘，只有排障时才打开。
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !ON.get_or_init(|| std::env::var_os("PADADA_DEBUG_LOG").is_some()) {
            return;
        }
        let dir = padada_platform::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("debug.log");
        if let Ok(meta) = std::fs::metadata(&path) {
            if meta.len() > 256 * 1024 {
                let _ = std::fs::remove_file(&path);
            }
        }
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "[{secs}] {msg}");
        }
    }
}

impl App {
    /// 启动全局快捷键线程。**只在首帧调用一次**，晚到「事件循环已经建好」。
    ///
    /// 为什么不能放在 App::new：winit 在 EventLoop::build() 里会把键盘 Raw Input
    /// 注册到自己那个隐藏窗口上（它只用鼠标/设备事件，键盘用不到）。Raw Input 是
    /// **进程级、后注册覆盖先注册**，所以先起的线程会被静默顶掉 —— 表现就是
    /// 「双击 Ctrl 完全没反应，但 Ctrl+Shift+数字 正常」（后者走 RegisterHotKey）。
    /// 首帧一定在 run_app 之后，这时再注册才是最后一步、才拿得到键盘。
    fn start_hotkeys(&mut self) {
        if self.hotkeys.is_some() {
            return;
        }
        self.hotkeys = Some(padada_platform::hotkey::spawn_hotkeys(
            &self.hotkey_bound,
            self.hotkey_wake.clone(),
        ));
    }
}

impl padada_shell::App for App {
    /// 清屏色与窗口底一致。窗口不透明，四角不再靠透明挖空。
    fn accelerate_canvas(&self) -> bool {
        matches!(self.mode, Mode::Capture | Mode::Edit)
    }

    fn clear_color(&self) -> egui::Color32 {
        theme::window_bg()
    }

    /// 关闭窗口 = 隐藏到托盘（托盘菜单“退出”才真的退进程）。
    ///
    /// 托盘图标没挂上时不能藏：低完整性目录（UIPI 拒绝 Shell_NotifyIcon）、
    /// Explorer 未就绪等情况会让窗口再也没有入口。此时保持窗口打开并提示，
    /// 等托盘线程的重试把图标挂上（根窗口已 skip_taskbar，最小化也没有任务栏按钮）。
    fn on_close(&mut self, ctx: &egui::Context) -> bool {
        if self.resume_edit_after_settings(ctx) {
            return false;
        }
        if self.tray.icon_ready() {
            self.go_hidden(ctx);
        } else {
            // 根窗口已 skip_taskbar：「最小化到任务栏」已经没有可点的入口。
            // 保持窗口打开，等托盘线程的 1.5s 重试把图标挂上再允许关闭。
            self.toast(padada_core::i18n::tr(
                self.settings.lang,
                "托盘图标不可用，窗口保持打开",
                "Tray icon unavailable; keeping the window open",
            ));
        }
        false
    }

    /// 窗口被激活（例如第二个实例叫醒、或外部工具切换）时，如果仍处于隐藏态，
    /// 把设置窗拉回屏幕并抢前台。
    ///
    /// 隐藏态根窗口已加 `WS_EX_TOOLWINDOW`、不在任务栏 / Alt-Tab 里，
    /// 所以这里不是用户找入口的主路径；稳定入口是托盘菜单。
    fn on_activate(&mut self, ctx: &egui::Context) {
        if self.mode == Mode::Hidden
            && !padada_shell::root_is_offscreen()
            && self.pending_initial.is_none()
            && self.record_started.is_none()
            && self.gif.is_none()
            && self.record_rx.is_none()
            && self
                .suppress_activate_until
                .is_none_or(|t| Instant::now() >= t)
        {
            self.show_settings_window(ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    /// 一帧已交给合成器：唤起延迟轨迹的最后一笔在这里。
    ///
    /// 放在外壳里而不是 egui 的帧回调里：只有 softbuffer present 返回，
    /// 才意味着「用户马上能看见」；在此之前都还只是本进程内部的构建。
    fn on_present(&mut self) {
        timing::on_present();
    }

    /// 根视口每帧入口。传入的 `Ui` 无内边距、无背景，正好等于整个窗口矩形。
    fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let t_frame = Instant::now();
        // 唤醒之后的第一个帧：记下"热键 → 开始跑帧"这一段。
        timing::on_frame_start();
        // 开发期探针（--perf-probe）：按真实时序自己触发截图，见 perf_probe.rs。
        self.run_perf_probe(&ctx);
        self.poll_update(&ctx);
        self.poll_pending_capture(&ctx);
        // 调试入口：首帧消费一次，之后完全走正常流程。
        if let Some(initial) = self.pending_initial.take() {
            match initial {
                Mode::Settings => self.show_settings_window(&ctx),
                Mode::Capture => self.begin_capture(&ctx),
                Mode::Hidden => self.go_hidden(&ctx),
                Mode::Edit | Mode::Countdown | Mode::Scroll => {}
            }
        }
        if let Some(path) = self.pending_image.take() {
            self.debug_log(&format!("open image {:?}", path));
            match image::open(&path) {
                Ok(img) => self.open_image_doc(&ctx, img.to_rgba8()),
                Err(e) => self.toast(format!("打开图片失败：{e}")),
            }
        }
        // 必须放在 pending_initial.take() 之后：--settings 启动时首帧 mode 还是 Hidden，
        // 先写标记会让设置窗先闪一帧「隐藏态」（WS_EX_TOOLWINDOW / 删任务栏按钮）。
        padada_shell::set_root_hidden(matches!(self.mode, Mode::Hidden));
        self.start_hotkeys();
        let mut hotkey_batch = Vec::new();
        let mut hotkey_errors = Vec::new();
        if let Some(hotkeys) = self.hotkeys.as_ref() {
            while let Ok(ev) = hotkeys.events.try_recv() {
                hotkey_batch.push(ev);
            }
            while let Ok(tap) = hotkeys.mod_taps.try_recv() {
                self.pending_mod_tap = Some(tap);
            }
            while let Ok(err) = hotkeys.errors.try_recv() {
                hotkey_errors.push(err);
            }
        }
        if !hotkey_errors.is_empty() {
            let lang = self.settings.lang;
            let names: Vec<String> = hotkey_errors
                .iter()
                .map(|err| {
                    let name = padada_core::shortcut::Action::ALL
                        .iter()
                        .find(|a| a.id() == err.action_id)
                        .map(|a| a.name(lang))
                        .unwrap_or("快捷键");
                    let keys = padada_core::shortcut::Trigger::parse(&err.trigger)
                        .map(|t| t.label_platform(lang, cfg!(target_os = "macos")))
                        .unwrap_or_else(|| err.trigger.clone());
                    format!("{name} {keys}")
                })
                .collect();
            let msg = if names.len() == 1 {
                format!(
                    "{} {}",
                    names[0],
                    padada_core::i18n::tr(lang, "注册失败，可能被其它程序占用", "could not be registered (already in use)")
                )
            } else {
                format!(
                    "{} {} {}",
                    names.len(),
                    padada_core::i18n::tr(lang, "个快捷键注册失败：", "shortcuts could not be registered:"),
                    names.join(" / ")
                )
            };
            self.toast(msg);
        }
        for ev in hotkey_batch {
            let binding = self.mode == Mode::Settings
                && (self.recording.is_some() || self.recording_tool.is_some());
            if !binding && !self.image_picker.is_pending() {
                self.handle_hotkey(&ctx, ev);
            }
        }
        self.poll_ocr(&ctx);
        self.poll_pin_render(&ctx);
        self.poll_beautify_wallpaper();
        self.poll_beautify_workers(&ctx);
        self.poll_translate(&ctx);
        self.poll_upload(&ctx);
        self.poll_upload_queue(&ctx);
        self.pump_upload_queue(&ctx);
        self.poll_save(&ctx);
        self.poll_copy(&ctx);
        self.poll_text_export(&ctx);
        self.poll_batch_export(&ctx);
        self.poll_auto_mask(&ctx);
        self.show_toast_viewport(&ctx);
        self.show_merge_panel(&ctx);
        self.show_stitch_drawer(&ctx);
        self.poll_thumbs(&ctx);
        self.poll_record(&ctx);
        if !self.image_picker.is_pending() {
            self.poll_pin_commands(&ctx);
        }
        while let Ok(entry) = self.history_done_rx.try_recv() {
            self.history.insert(0, entry);
        }
        while let Ok(ev) = self.clipboard_rx.try_recv() {
            match ev {
                ClipboardEvent::Text(text) => self.record_clipboard_text(&ctx, &text),
                ClipboardEvent::Files(files) => self.record_clipboard_files(&ctx, &files),
            }
        }
        self.poll_tray(&ctx);
        self.poll_image_picker(&ctx);
        // 第二个实例被单实例守卫拦下时会写一个请求文件。
        // 后台线程看到时间戳变化才把界面叫醒，这里只在已经醒着的帧上读一次。
        // 设置窗已经开着时也要处理：连续点两次应用，期望是把被压住的同一扇窗
        // 拉回前台（解除最小化 + 抢焦点），而不是什么都不发生。
        if !self.image_picker.is_pending() {
            // 文件请求与命名事件两条路都算；事件不依赖数据目录可写。
            let mut show_now = padada_platform::single_instance::take_show_pending();
            let mut open_image = false;
            if let Some(t) = show_request_mtime() {
                if Some(t) != self.show_req_seen {
                    self.show_req_seen = Some(t);
                    let req = padada_platform::data_dir()
                        .join(padada_platform::single_instance::show_request_file_name());
                    if let Ok(body) = std::fs::read_to_string(req) {
                        if let Some(path) = body.strip_prefix("open:") {
                            self.pending_image = Some(std::path::PathBuf::from(path));
                            open_image = true;
                        }
                    }
                    show_now = !open_image;
                }
            }
            if open_image {
                // 下一帧 pending_image 直接进编辑器，不要先闪设置窗；
                // 第二实例的命名事件已经负责把它拉到前台。
                show_now = false;
                ctx.request_repaint();
            }
            if show_now {
                if self.mode != Mode::Settings {
                    self.show_settings_window(&ctx);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        self.expire_toast();

        // 框选窗从屏幕外拉上来时，窗口 DPI 和屏幕 DPI 可能差一倍。
        // 尺寸对上之后这一支什么都不做。
        // 倒计时现在是 240×120 的小胶囊，不再铺满屏幕。
        if matches!(self.mode, Mode::Capture | Mode::Edit) {
            self.ensure_fullscreen(&ctx);
        }

        match self.mode {
            Mode::Hidden if self.record_started.is_some() || self.record_rx.is_some() => {
                self.view_recording(ui);
            }
            Mode::Hidden => {
                // 隐藏态停在屏幕外的 2×2 窗口上，不再定时重绘。
                // 热键、托盘、剪贴板、第二个实例各自在后台等消息，到了再 request_repaint。
                // 复制提示、录制条这些还在进行的事，由它们自己的 request_repaint_after 续上。
            }
            Mode::Countdown => self.view_countdown(ui),
            Mode::Capture => self.view_capture(ui),
            Mode::Edit => self.view_edit(ui),
            Mode::Scroll => self.view_scroll(ui),
            Mode::Settings => self.view_settings(ui),
        }

        // 框选和编辑都在处理完指针事件后统一绘制，避免重复叠加光环。
        if matches!(self.mode, Mode::Capture | Mode::Edit) {
            edit::show_drag_feedback(&ctx, &self.drag);
        }
        if self.mode == Mode::Edit {
            self.show_ocr_panel(&ctx);
            self.show_translate_panel(&ctx);
            self.show_beautify_panel(&ctx);
        }
        self.update_pins(&ctx);
        self.show_history_popup(&ctx);

        if let Some(b) = &mut self.bench {
            b.record(t_frame.elapsed());
            ctx.request_repaint();
        }
    }
}

/// 帧时间探针。
///
/// 存在的理由：性能问题不能靠"感觉卡"来定位。这里把两件事分开量：
/// - `cpu`：本帧从进入 `ui()` 到提交完 shape 的耗时（布局 + 文本 + tessellation 前的构建）
/// - `gap`：与上一帧的间隔（受 vsync / 合成器限制）
///
/// 判定口径：cpu 逼近 gap 说明「绘制本身重」；cpu 远小于 gap 说明「在等 vsync」，
/// 那卡的根因就在合成/窗口层，不在绘制代码里。
#[derive(Default)]
pub(crate) struct Bench {
    last: Option<Instant>,
    cpu: Vec<Duration>,
    gap: Vec<Duration>,
    frames: u32,
    started: Option<Instant>,
}

impl Bench {
    fn record(&mut self, cpu: Duration) {
        let now = Instant::now();
        if let Some(prev) = self.last {
            self.gap.push(now - prev);
        }
        self.last = Some(now);
        self.cpu.push(cpu);
        self.frames += 1;
        let s = *self.started.get_or_insert(now);
        if s.elapsed() >= Duration::from_secs(2) {
            let pct = |v: &mut Vec<Duration>, p: f32| {
                v.sort_unstable();
                v.get(((v.len() as f32 - 1.0) * p) as usize)
                    .copied()
                    .unwrap_or_default()
            };
            let (c50, c95, cmax) = (
                pct(&mut self.cpu.clone(), 0.5),
                pct(&mut self.cpu.clone(), 0.95),
                self.cpu.iter().copied().max().unwrap_or_default(),
            );
            let (g50, g95, gmax) = (
                pct(&mut self.gap.clone(), 0.5),
                pct(&mut self.gap.clone(), 0.95),
                self.gap.iter().copied().max().unwrap_or_default(),
            );
            let fps = self.frames as f32 / s.elapsed().as_secs_f32();
            eprintln!(
                "[bench] fps={fps:5.1}  cpu p50={:5.2} p95={:5.2} max={:5.2}  gap p50={:5.2} p95={:5.2} max={:5.2} (ms)",
                ms(c50), ms(c95), ms(cmax), ms(g50), ms(g95), ms(gmax)
            );
            self.cpu.clear();
            self.gap.clear();
            self.frames = 0;
            self.started = Some(now);
        }
    }
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

/// 第二个实例写请求文件。这里每 100ms 看一次时间戳，变了才叫醒界面。
/// 这一下是睡眠唤醒，不跑 egui。
fn spawn_show_request_watch(wake: std::sync::Arc<dyn Fn() + Send + Sync>) {
    std::thread::Builder::new()
        .name("padada-show-req".into())
        .spawn(move || {
            let mut seen = show_request_mtime();
            loop {
                std::thread::sleep(Duration::from_millis(100));
                let now = show_request_mtime();
                if now.is_some() && now != seen {
                    seen = now;
                    wake();
                }
            }
        })
        .ok();
}

/// 请求文件的时间戳。文件不存在 = `None`（未请求过）。
fn show_request_mtime() -> Option<std::time::SystemTime> {
    std::fs::metadata(
        padada_platform::data_dir()
            .join(padada_platform::single_instance::show_request_file_name()),
    )
    .ok()
    .and_then(|m| m.modified().ok())
}
