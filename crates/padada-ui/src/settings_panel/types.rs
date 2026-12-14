//! 设置窗口的类型：页面枚举、动作枚举、视图结构体与瞬态状态。

use std::collections::HashMap;

use padada_core::i18n::tr;
use padada_core::shortcut::Action;
use padada_core::{Lang, Settings};
use padada_core::{PermissionKind, PermissionState};

use crate::nav_icons::NavIcon;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    General,
    Shortcuts,
    Toolbar,
    Capture,
    Recording,
    History,
    Files,
    ImageHost,
    Ocr,
    Translate,
    Permission,
    About,
}

impl SettingsTab {
    /// 侧栏顺序，与 原版 一致（12 项、分三组）。
    /// 未实现的页也列出来：菜单与原版保持同一张，点开是占位页而不是藏入口。
    pub const ALL: [SettingsTab; 12] = [
        SettingsTab::General,
        SettingsTab::Shortcuts,
        SettingsTab::Toolbar,
        SettingsTab::Capture,
        SettingsTab::Recording,
        SettingsTab::History,
        SettingsTab::Files,
        SettingsTab::ImageHost,
        SettingsTab::Ocr,
        SettingsTab::Translate,
        SettingsTab::Permission,
        SettingsTab::About,
    ];

    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            SettingsTab::General => tr(lang, "通用", "General"),
            SettingsTab::Shortcuts => tr(lang, "快捷键", "Shortcuts"),
            SettingsTab::Toolbar => tr(lang, "工具栏", "Toolbar"),
            SettingsTab::Capture => tr(lang, "截图与贴图", "Capture & Pin"),
            SettingsTab::Recording => tr(lang, "录制", "Recording"),
            SettingsTab::History => tr(lang, "历史记录", "History"),
            SettingsTab::Files => tr(lang, "文件与输出", "Files & Output"),
            SettingsTab::ImageHost => tr(lang, "图床", "Image Host"),
            SettingsTab::Ocr => tr(lang, "文字识别", "OCR"),
            SettingsTab::Translate => tr(lang, "翻译", "Translate"),
            SettingsTab::Permission => tr(lang, "权限", "Permissions"),
            SettingsTab::About => tr(lang, "关于", "About"),
        }
    }

    pub fn icon(self) -> NavIcon {
        match self {
            SettingsTab::General => NavIcon::General,
            SettingsTab::Shortcuts => NavIcon::Keyboard,
            SettingsTab::Toolbar => NavIcon::Sliders,
            SettingsTab::Capture => NavIcon::Capture,
            SettingsTab::Recording => NavIcon::Record,
            SettingsTab::History => NavIcon::History,
            SettingsTab::Files => NavIcon::Output,
            SettingsTab::ImageHost => NavIcon::ImageHost,
            SettingsTab::Ocr => NavIcon::Ocr,
            SettingsTab::Translate => NavIcon::Translate,
            SettingsTab::Permission => NavIcon::Shield,
            SettingsTab::About => NavIcon::Info,
        }
    }

    /// 稳定标识，用于调试入口 `--tab=<id>` 与将来的深链接。
    pub fn id(self) -> &'static str {
        match self {
            SettingsTab::General => "general",
            SettingsTab::Shortcuts => "shortcuts",
            SettingsTab::Toolbar => "toolbar",
            SettingsTab::Capture => "capture",
            SettingsTab::Recording => "recording",
            SettingsTab::History => "history",
            SettingsTab::Files => "files",
            SettingsTab::ImageHost => "imagehost",
            SettingsTab::Ocr => "ocr",
            SettingsTab::Translate => "translate",
            SettingsTab::Permission => "permission",
            SettingsTab::About => "about",
        }
    }

    pub fn from_id(id: &str) -> Option<SettingsTab> {
        SettingsTab::ALL.into_iter().find(|t| t.id() == id)
    }

    /// 侧栏分组（规范 §2.3：基础 / 捕捉与录制 / 历史与输出 / 扩展与系统）。
    pub fn group(self) -> usize {
        match self {
            SettingsTab::General | SettingsTab::Shortcuts | SettingsTab::Toolbar => 0,
            SettingsTab::Capture | SettingsTab::Recording => 1,
            SettingsTab::History | SettingsTab::Files | SettingsTab::ImageHost => 2,
            SettingsTab::Ocr
            | SettingsTab::Translate
            | SettingsTab::Permission
            | SettingsTab::About => 3,
        }
    }

    /// 是否为组首项（组标题再画一次）。
    pub fn starts_group(self) -> bool {
        matches!(
            self,
            SettingsTab::General | SettingsTab::Capture | SettingsTab::History | SettingsTab::Ocr
        )
    }

    /// 分组小标题。
    pub fn group_title(group: usize, lang: Lang) -> &'static str {
        match group {
            0 => tr(lang, "基础", "Basics"),
            1 => tr(lang, "捕捉与录制", "Capture & Recording"),
            2 => tr(lang, "历史与输出", "History & Output"),
            _ => tr(lang, "扩展与系统", "Extensions & System"),
        }
    }

    /// 搜索关键词（标题之外提供少量同义词，便于侧栏搜索命中）。
    pub fn keywords(self) -> &'static str {
        match self {
            SettingsTab::General => "theme skin appearance language tray 外观 主题 语言 托盘",
            SettingsTab::Shortcuts => "hotkey key binding 热键 键位 冲突",
            SettingsTab::Toolbar => "tool layout preview 工具 布局 预览",
            SettingsTab::Capture => "shadow pin countdown 阴影 贴图 倒计时",
            SettingsTab::Recording => "record video mic 录制 麦克风",
            SettingsTab::History => "history clipboard 历史 剪贴板",
            SettingsTab::Files => "save path template output 保存 路径 模板 输出",
            SettingsTab::ImageHost => "upload oss cos s3 图床 上传",
            SettingsTab::Ocr => "ocr text 文字识别",
            SettingsTab::Translate => "translate 翻译",
            SettingsTab::Permission => "permission privacy 权限 授权",
            SettingsTab::About => "about version log 关于 版本 日志",
        }
    }
}

/// 工具栏页拖拽过程中的瞬态状态（app 层持有，UI 每帧读）。
///
/// 只在拖动期间存在，松手即提交 `SettingsAction::ToolbarLayout` 并清空，
/// 所以它不属于任何落盘设置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarDrag {
    pub item: padada_core::toolbar::ToolbarItem,
    pub from: padada_core::toolbar::Section,
    /// 最后一次有效落点。松手那一帧 egui 已不再报 `dragged()`，
    /// 所以落点必须逐帧存下来，不能只在拖动帧现算。
    pub target: Option<(padada_core::toolbar::Section, usize)>,
}

/// 右键工具格弹出的菜单状态（由 app 层持有，UI 层只读）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarMenu {
    pub item: padada_core::toolbar::ToolbarItem,
    /// 右键落点（屏幕坐标）：菜单以它为锚弹出
    pub at: egui::Pos2,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    /// 关闭设置窗口（隐藏到托盘）。右上关闭钮发它；Esc 走同一条 `on_close` 判定。
    Close,
    /// 侧栏「退出应用」：真正结束进程。
    QuitApp,
    ClearHistory,
    CopyHistory(String),
    EditHistory(String),
    DeleteHistory(String),
    ToggleHistoryStar(String),
    ToggleHistorySelected(String),
    SelectAllHistory,
    ClearHistorySelection,
    DeleteSelectedHistory,
    HistoryCursor(String),
    HistoryMove(i32),
    HistoryActivate,
    SetHistoryKind(Option<padada_core::history::HistoryKind>),
    ToggleHistoryLock,
    ToggleHistoryNotch,
    ChooseSaveDir,
    ResetSaveDir,
    OpenSaveDir,
    Lang(Lang),
    /// 外观主题（跟随系统 / 浅色 / 深色），立即应用并持久化。
    Theme(padada_core::ThemePref),
    AutoStart(bool),
    ShowMenuBarIcon(bool),
    /// 「复制成功后显示提示」。关掉后不再弹剪贴板成功提示，错误提示仍走 `toast`。
    CopyToast(bool),
    /// 开始录制某个动作的快捷键
    ShortcutRecord(Action),
    /// 清空某个动作的快捷键
    ShortcutClear(Action),
    /// 全部恢复默认绑定
    ShortcutsReset,
    /// 工具栏布局变更（拖拽排序 / 跨栏移动后提交）
    ToolbarLayout(Box<padada_core::toolbar::ToolbarLayout>),
    /// 工具栏布局恢复出厂
    ToolbarReset,
    /// 只重置编辑器工具快捷键（不能误删全局快捷键）。
    ToolbarShortcutsReset,
    /// 打开系统设置里某一项授权面板
    OpenPermission(PermissionKind),
    /// 文件与输出页：选择截图保存目录 / 在 Finder 中显示截图目录
    PickSaveDir,
    RevealSaveDir,
    /// 同上，录制目录
    PickRecordDir,
    RevealRecordDir,
    /// 「在 Finder 中显示」开关
    ShowInFinder(bool),
    /// 翻译页有改动（开关 / 收起展开 / 字段 / 清空保存）需要落盘
    TranslateChanged,
    /// 文字识别页：换了 OCR 提供商
    OcrProvider(padada_core::ocr::OcrProvider),
    /// 图床页有改动（开关 / 字段 / 保存 / 设为默认）需要立刻落盘
    ImageHostSaved,
    /// 图床页：用 64×64 测试图真实上传一次。
    ImageHostTest(padada_core::imagehost::Provider),
    /// 复制一段文本（关于页版本信息等）。
    CopyText(String),
    /// 打开数据目录 / 日志目录。
    OpenDataDir,
    OpenLogDir,
    /// 选择新的数据目录（复制现有设置/历史并写 pointer，重启后生效）。
    ChangeDataDir,
    /// 「询问保存位置」开关
    AskSavePath(bool),
    /// 截图质量：上传 / 保存到文件 / 复制到剪贴板
    QualityUpload(padada_core::settings::OutputQuality),
    QualitySave(padada_core::settings::OutputQuality),
    QualityClipboard(padada_core::settings::OutputQuality),
    /// 压缩档 JPEG 质量 / 原图 PNG 压缩等级。
    JpegQuality(u8),
    PngCompression(u8),
    /// 文件名规则：预设 / 模板 / 变量变更（app 层直接读 settings 落盘）
    FileNaming,
    /// 水印参数变更（文字 / 位置 / 不透明度 / 边距 / 图片路径）需要落盘。
    WatermarkChanged,
    /// 选择水印图片（rfd 文件选择）。
    PickWatermarkImage,
    /// 历史记录页：图片 / 文本条数滑杆改动，需要立刻落盘
    HistoryLimit,
    /// 历史记录页：两个开关改动，需要立刻落盘。
    HistorySettingsChanged,
    /// 历史批量导出：选择导出目录。
    PickHistoryExportDir,
    /// 历史批量导出的后缀 / 格式有改动，需要落盘。
    HistoryExportSettings,
    /// 导出当前筛选结果里选中的历史（另存）。
    ExportSelectedHistory,
    /// 把当前筛选结果里选中的历史批量上传到图床。
    StartBatchUpload,
    /// 批量上传失败项单独重试。
    RetryUploadItem(usize),
    /// 关闭批量上传队列（正在上传时由 app 忽略）。
    ClearUploadQueue,
    /// 复制某条历史的上传链接：`markdown` 决定 Markdown 还是纯 URL。
    CopyHistoryLink { id: String, markdown: bool },
    /// 用系统默认浏览器打开某条历史的上传链接。
    OpenHistoryLink(String),
    /// 删除某条历史的链接记录（本地历史与图片保留）。
    RemoveHistoryLink(String),
    /// 录制页：格式 / 系统音频 / 麦克风 / 输入设备
    RecordFormat(padada_core::settings::RecordFormat),
    RecordSave(padada_core::settings::RecordSave),
    CheckUpdate,
    /// 立即重启并安装已就绪的更新。
    InstallUpdate,
    CancelUpdate,
    SetUpdateSource(padada_core::update::UpdateSource),
    SetUpdateCheck(bool),
    /// 「自动下载更新」开关。
    SetAutoDownload(bool),
    RecordGifFps(u32),
    RecordSystemAudio(bool),
    RecordMic(bool),
    MicDevice(Option<String>),
    /// 重新枚举麦克风设备（热插拔后的手动刷新）。
    RefreshMicDevices,
    /// 录制某个工具的快捷键
    ToolbarShortcutRecord(padada_core::toolbar::ToolbarItem),
    /// 清除某个工具的快捷键
    ToolbarShortcutClear(padada_core::toolbar::ToolbarItem),
    /// 右键某个工具格：请求弹出上下文菜单
    ToolbarMenuOpen {
        item: padada_core::toolbar::ToolbarItem,
        at: egui::Pos2,
    },
    /// 关掉上下文菜单（点别处 / Esc）
    ToolbarMenuClose,
    /// 截图与贴图页：倒计时秒数
    CountdownSecs(u32),
    /// 窗口截图阴影开关
    WindowShadow(bool),
    /// 投影大小（1 - 70）
    ShadowSize(u32),
    /// 贴图跨桌面显示
    PinAllSpaces(bool),
}

pub struct SettingsView<'a> {
    pub settings: &'a mut Settings,
    pub history: &'a [padada_core::HistoryEntry],
    pub thumbs: &'a HashMap<String, egui::TextureHandle>,
    /// 历史页批量选中的 id。
    pub history_selected: &'a std::collections::BTreeSet<String>,
    /// 历史页搜索词（视图过滤）。
    pub history_query: &'a mut String,
    /// 历史键盘光标。
    pub history_cursor: Option<&'a str>,
    /// 批量上传队列；None = 没有进行中的队列。
    pub upload_queue: Option<&'a padada_core::upload_queue::UploadQueue>,
    /// 当前是否有上传任务在后台跑。
    pub upload_busy: bool,
    /// 队列当前使用的图床 id（显示在进度行）。
    pub upload_provider: Option<&'a str>,
    /// 历史来源筛选；None = 全部。
    pub history_kind: Option<padada_core::history::HistoryKind>,
    pub tab: &'a mut SettingsTab,
    pub version: &'a str,
    pub data_dir: &'a str,
    /// 正在录制的动作（由 app 层持有）
    pub recording: Option<Action>,
    /// 正在录制快捷键的工具栏项目（由 app 层持有）
    pub recording_tool: Option<padada_core::toolbar::ToolbarItem>,
    /// 首帧把内容区滚到这个偏移（调试/截图用，用完由调用方清空）
    pub scroll_init: &'a mut Option<f32>,
    /// 工具栏页正在拖拽的项目（app 层持有）
    pub toolbar_drag: &'a mut Option<ToolbarDrag>,
    /// 工具栏页右键菜单（app 层持有）
    pub toolbar_menu: Option<ToolbarMenu>,
    /// 三项系统授权状态（辅助功能 / 屏幕录制 / 麦克风），由 app 层查询后注入。
    ///
    /// UI 层不查系统：`padada-ui` 一个 OS 调用都不许有（铁律三）。
    pub permissions: [PermissionState; 3],
    /// 文件与输出页要显示的目录文案（`~/Documents/screenshots` 形式）。
    /// 由 app 层从 platform 取真实目录后注入 —— UI 层不碰路径（铁律三）。
    pub save_dir_label: &'a str,
    pub record_dir_label: &'a str,
    /// 文件名预览用的当前时刻与尺寸（app 层从平台时钟取值注入 —— UI 层不取系统时间）。
    pub naming: &'a padada_core::naming::ExpandCtx,
    /// 录制模板预览（daily 按录制目录计数）。
    pub naming_record: &'a padada_core::naming::ExpandCtx,
    /// 「变量」按钮把变量插进哪个输入框：0 = 图片，1 = 录制（app 层持有，跨帧记住）。
    pub naming_target: &'a mut u8,
    /// 录制页「麦克风输入设备」可选设备名（app 层从平台枚举后注入 —— UI 层不碰 CoreAudio）。
    /// 空表示只有「系统默认」。
    pub mic_devices: &'a [String],
    pub record_system_audio_available: bool,
    pub record_microphone_available: bool,
    pub update_status: &'a str,
    /// 自动更新状态机（检查 / 下载 / 就绪 / 失败 / 安装）。
    pub update_state: &'a padada_core::update::AutoUpdateState,
    /// 更新版本号（发现新版本或已就绪时用于显示）。
    pub update_version: Option<&'a str>,
    /// 最近一次更新失败原因（关于页错误日志卡）。
    pub update_error: Option<&'a str>,
    pub update_source: padada_core::update::UpdateSource,
    pub update_check: bool,
    /// 当前墙上时钟 `HH:MM:SS`，由 app 层查平台注入（UI 不碰系统时间，铁律三）。
    pub clock: &'a str,
    /// 仅调试：`--components` 打开组件总览页（不入业务、不出现在侧栏）。
    pub gallery: bool,
    /// 仅调试：组件总览分页（`--gallery-page=N`，None = 连续长页）。
    pub gallery_page: Option<usize>,
    /// 窗口控制按钮（关闭）在标题栏左侧（macOS 红绿灯）；否则在右侧（Windows）。
    /// 由 app 层问平台注入，UI 不写平台判断（铁律五）。
    pub window_controls_left: bool,
    /// 本地时区相对 UTC 的秒数（东八区 = 28800），由 app 层计算注入。
    /// 历史条目的时间必须按它换算成本地时间。
    pub local_offset_secs: i64,
}
