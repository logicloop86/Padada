//! 应用设置：纯数据 + 默认值，落盘由 platform 层负责。

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

/// 标注字号范围（图像像素）。滑块、拖角缩放、设置钳制共用这一份。
/// padada 原版是 10–100；100 在大图上不够用，放宽到 200（2026-12-07 用户确认）。
pub const FONT_SIZE_MIN: f32 = 10.0;
pub const FONT_SIZE_MAX: f32 = 200.0;

/// 输出图片质量。真机下拉只有两项：「原图」「压缩」。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum OutputQuality {
    /// 原图：不重新编码
    Original,
    /// 压缩：按设置里的压缩参数重新编码
    Compressed,
}

impl OutputQuality {
    /// 全部可选项（顺序即下拉顺序）
    pub const ALL: [Self; 2] = [Self::Original, Self::Compressed];
}

/// MP4 录制的保存方式。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RecordFormat {
    Mp4,
    Gif,
    /// 旧配置兼容：Manual = MP4 + 询问。
    #[serde(rename = "Manual")]
    LegacyManual,
    /// 旧配置兼容：GifManual = GIF + 询问。
    #[serde(rename = "GifManual")]
    LegacyGifManual,
}

impl RecordFormat {
    pub const ALL: [Self; 2] = [Self::Mp4, Self::Gif];
}
/// 录制结束后的保存方式。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RecordSave {
    Auto,
    Ask,
}

impl RecordSave {
    pub const ALL: [Self; 2] = [Self::Auto, Self::Ask];
}

impl RecordFormat {
}

/// 文件名预设。真机下拉是这六项，「恢复默认」等价于「简短」。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum NamePreset {
    /// 自定义：模板被人改过，不对应任何预设
    Custom,
    /// 简短：`padada-{date}-{time}`
    Short,
    /// 超短链接：`c-{date}-{time}`
    ShortLink,
    /// 防重名：`padada-{date}-{time}-{rand:3}`
    Unique,
    /// 每日计数：`padada-{date}-{daily:3}`
    DailyCount,
}

impl NamePreset {
    /// 下拉里可选项的顺序（「恢复默认」是动作，不在这里）
    pub const ALL: [Self; 5] = [
        Self::Custom,
        Self::Short,
        Self::ShortLink,
        Self::Unique,
        Self::DailyCount,
    ];

    /// 该预设对应的（图片模板, 录制模板）。`Custom` 没有固定模板。
    pub fn templates(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Custom => None,
            Self::Short => Some(("padada-{date}-{time}", "padada-rec-{date}-{time}")),
            Self::ShortLink => Some(("c-{date}-{time}", "r-{date}-{time}")),
            Self::Unique => Some((
                "padada-{date}-{time}-{rand:3}",
                "padada-rec-{date}-{time}-{rand:3}",
            )),
            Self::DailyCount => Some(("padada-{date}-{daily:3}", "padada-rec-{date}-{daily:3}")),
        }
    }

    /// 按当前两个模板反推预设；对不上任何预设即「自定义」。
    pub fn detect(image: &str, record: &str) -> Self {
        for p in Self::ALL {
            if let Some((i, r)) = p.templates() {
                if i == image && r == record {
                    return p;
                }
            }
        }
        Self::Custom
    }
}

/// 单个工具记忆的样式：颜色 + 线宽 + 填充 + 字号 + 五个开关。
///
/// 「按工具独立」是刻意的：矩形用 2px 红线、箭头用 6px 蓝线时，
/// 两者互不覆盖；没单独调过的工具回落到 default_color/default_width/default_font_size。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolStyle {
    /// 颜色 RGBA
    pub color: [u8; 4],
    /// 线宽（图像像素）
    pub width: f32,
    /// 新画的矩形/椭圆是否填充
    pub filled: bool,
    /// 新文字的字号（图像像素）
    pub font_size: f32,
    /// 虚线（矩形/椭圆/直线/箭头）
    pub dash: bool,
    /// 文字加粗
    pub bold: bool,
    /// 矩形圆角
    pub rounded: bool,
    /// 文字描边
    pub outline: bool,
    /// 手绘笔触
    pub sketch: bool,
    /// 马赛克/模糊块尺寸（旧配置默认 10）。
    #[serde(default = "block_default")]
    pub block: f32,
    /// 放大镜倍率（旧配置默认 2）。
    #[serde(default = "zoom_default")]
    pub zoom: f32,
}

fn block_default() -> f32 { 10.0 }
fn zoom_default() -> f32 { 2.0 }
fn jpeg_quality_default() -> u8 { 82 }
fn gif_fps_default() -> u32 { 10 }
fn update_check_default() -> bool { true }
fn auto_download_default() -> bool { true }
fn record_save_unset() -> RecordSave { RecordSave::Auto }
fn png_compression_default() -> u8 { 6 }

impl ToolStyle {
    /// 缺项时的回落样式：默认红 + 默认线宽 + 不填充 + 默认字号 + 开关全关。
    pub fn fallback(settings: &Settings) -> Self {
        Self {
            color: settings.default_color,
            width: settings.default_width,
            filled: false,
            font_size: settings.default_font_size,
            dash: false,
            bold: false,
            rounded: false,
            outline: false,
            sketch: false,
            block: 10.0,
            zoom: 2.0,
        }
    }
}

/// 外观主题。全软件固定深色。
///
/// `Light` / `System` 仅为**反序列化兼容**而保留：旧版本落盘的配置里可能还有
/// 这两个值，读取时由 [`Settings::migrate_theme`] 一次性归一成 `Dark`。
/// 新代码不得再产生这两个变体。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemePref {
    System,
    Light,
    #[default]
    Dark,
}

impl ThemePref {
    /// 当前版本唯一支持的皮肤。
    pub fn normalized(self) -> Self {
        ThemePref::Dark
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    /// 外观主题，持久化；启动时据此应用皮肤。
    #[serde(default)]
    pub theme: ThemePref,
    /// 框选时显示放大镜镜片
    pub magnifier: bool,
    /// 放大镜倍率
    pub magnifier_zoom: f32,
    /// 选区左上角显示尺寸标签
    pub show_size_label: bool,
    /// 选区宽高比锁定（None = 自由框选）
    pub aspect_lock: Option<f32>,
    /// 复制成功后弹提示
    pub copy_toast: bool,
    /// 显示菜单栏（托盘）图标
    pub show_menu_bar_icon: bool,
    /// 首次隐藏到托盘的一次性引导是否已显示。
    #[serde(default)]
    pub tray_guide_shown: bool,
    /// 快捷键绑定：动作 id → 绑定文本（见 `core::shortcut`）。缺项 = 未设置
    pub shortcuts: std::collections::BTreeMap<String, String>,
    /// 历史记录开关
    pub history_enabled: bool,
    /// 图片与媒体历史条数（10 - 200，真机出厂 10）
    pub history_limit: usize,
    /// 是否把剪贴板文本/文件也记进历史（真机出厂关）
    pub history_clipboard: bool,
    /// 锁定历史：暂停新增条目，已有条目保留。
    #[serde(default)]
    pub history_locked: bool,
    /// 历史面板使用顶部刘海条样式（否则独立弹窗）。
    #[serde(default)]
    pub history_notch: bool,
    /// 文本 / 文件历史条数（10 - 500，真机出厂 100）
    pub history_text_limit: usize,
    /// 保存目录（None = 图片目录）
    pub save_dir: Option<String>,
    /// 保存前询问路径
    pub ask_save_path: bool,
    /// 上传时的图片质量（原图 / 压缩）
    pub quality_upload: OutputQuality,
    /// 保存到文件时的图片质量
    pub quality_save: OutputQuality,
    /// 复制到剪贴板时的图片质量
    pub quality_clipboard: OutputQuality,
    /// 压缩档 JPEG 质量（1–100）。
    #[serde(default = "jpeg_quality_default")]
    pub jpeg_quality: u8,
    /// 原图 PNG 压缩等级（0–9，越大越慢/越小）。
    #[serde(default = "png_compression_default")]
    pub png_compression: u8,
    /// 文件名预设（改模板后自动变 Custom）
    pub name_preset: NamePreset,
    /// 图片文件名模板（不含扩展名）
    pub image_template: String,
    /// 录制文件名模板（不含扩展名）
    pub record_template: String,
    /// 开机自启
    pub auto_start: bool,
    /// 默认线宽
    pub default_width: f32,
    /// 默认颜色 RGBA（也是尚未单独选过色的工具的回落值）
    pub default_color: [u8; 4],
    /// 每种工具各自记住的样式（颜色 + 线宽 + 填充 + 字号，缺项回落到默认值）。
    ///
    /// 工具栏切到椭圆时只应改变椭圆的新标注样式，不能把矩形已经调好的红色/粗线顶掉；
    /// 样式因此按工具分别保存，而不是全编辑器一套全局值。
    #[serde(default)]
    pub tool_styles: std::collections::HashMap<crate::annotation::Tool, ToolStyle>,
    /// 默认字号
    pub default_font_size: f32,
    /// 编辑器工具栏布局（主 / 侧 / 隐藏），缺失时用出厂布局
    #[serde(default)]
    pub toolbar: crate::toolbar::ToolbarLayout,
    /// 工具栏出厂顺序的迁移代次。旧文件没有这个字段时是 0，表示手型还在主栏末尾。
    ///
    /// 不能靠结构体的 `#[serde(default)]`：那会填 `Settings::default()`，而默认值已经是迁过的 1。
    #[serde(default = "toolbar_rev_unset")]
    pub toolbar_rev: u32,
    /// 快捷键默认值迁移代次。0 = 旧配置，需要把 copy 的旧默认 double:meta 清掉。
    #[serde(default)]
    pub shortcuts_rev: u32,
    /// 启动后静默检查更新（默认开）。
    #[serde(default = "update_check_default")]
    pub update_check: bool,
    /// 发现新版本后在后台自动下载（默认开）。
    ///
    /// 旧配置没有这个键时也必须按 true 处理；缺少 `#[serde(default)]` 会让整份
    /// `Settings` 反序列化失败并静默回默认值。
    #[serde(default = "auto_download_default")]
    pub auto_download_update: bool,
    /// 更新源：自动 / Gitee / GitHub。
    #[serde(default)]
    pub update_source: crate::update::UpdateSource,
    /// 上次检查更新的 Unix 时间（用于 24h 限频）。
    #[serde(default)]
    pub update_last_check: u64,
    /// 编辑器工具快捷键覆盖：工具 id → 绑定文本（"" = 显式无绑定，缺项 = 用默认）
    #[serde(default)]
    pub tool_shortcuts: std::collections::BTreeMap<String, String>,

    // ---- 截图与贴图页 ----
    /// 倒计时秒数（按住 Option 触发截图前的等待，3 - 60）
    pub countdown_secs: u32,
    /// 点选窗口截图时自动裁圆角并加投影
    pub window_shadow: bool,
    /// 投影大小（1 - 70）
    pub shadow_size: u32,
    /// 新贴图出现在所有桌面与全屏空间
    pub pin_all_spaces: bool,

    // ---- 文件与输出页 ----
    /// 录制（录屏）保存目录（None = 图片目录下的 record）
    pub record_dir: Option<String>,
    /// 录制保存方式（手动选择 / 直接保存 MP4）
    pub record_format: RecordFormat,
    /// 自动保存 / 录制后询问。旧配置缺省为 Auto。
    #[serde(default = "record_save_unset")]
    pub record_save: RecordSave,
    /// GIF 录制帧率（5/10/15）。
    #[serde(default = "gif_fps_default")]
    pub record_gif_fps: u32,
    /// 录屏时捕获应用与系统声音
    pub record_system_audio: bool,
    /// 录屏时捕获麦克风
    pub record_mic: bool,
    /// 麦克风输入设备（None = 系统默认）
    pub mic_device: Option<String>,
    /// 保存/复制后在 Finder 中显示
    pub show_in_finder: bool,

    // ---- 文字识别页 ----
    /// OCR 提供商（真机下拉默认 Apple · 本地识别）
    #[serde(default)]
    pub ocr_provider: crate::ocr::OcrProvider,
    #[serde(default)]
    pub ocr_cloud: crate::ocr::OcrCloudSettings,
    /// 美化参数（启用、背景、内边距、圆角、投影、预设等）。
    #[serde(default)]
    pub beautify: crate::beautify::BeautifySettings,

    // ---- 翻译页 ----
    /// 翻译提供商与词典模式
    #[serde(default)]
    pub translate: crate::translate::TranslateSettings,

    // ---- 图床页 ----
    /// 图床配置（Markdown 复制开关 + 各图床的字段）
    #[serde(default)]
    pub imagehost: crate::imagehost::ImageHostSettings,

    // ---- 合并图片 ----
    /// 最近一次使用的合并布局（竖向 / 横向 / 2×2）。
    #[serde(default)]
    pub merge_mode: crate::merge::MergeMode,

    // ---- 店铺水印 ----
    /// 水印参数（编辑器预览与导出共用）。
    #[serde(default)]
    pub watermark: crate::watermark::WatermarkSettings,

    // ---- 历史批量导出 ----
    /// 批量导出目录（None = 截图保存目录）。
    #[serde(default)]
    pub history_export_dir: Option<String>,
    /// 批量导出文件名后缀（不含扩展名）。
    #[serde(default = "history_export_suffix_default")]
    pub history_export_suffix: String,
    /// 批量导出格式（PNG / JPEG）。
    #[serde(default)]
    pub history_export_format: crate::history::ExportFormat,

    // ---- 业务工作流首次引导 ----
    /// 跨境运营首次轻提示是否已展示（完成后永久静默）。
    #[serde(default)]
    pub hint_seen_crossborder: bool,
    /// 电商客服首次轻提示是否已展示。
    #[serde(default)]
    pub hint_seen_cs: bool,
}

fn history_export_suffix_default() -> String {
    "-export".to_owned()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Lang::Zh,
            theme: ThemePref::Dark,
            magnifier: true,
            magnifier_zoom: 8.0,
            show_size_label: true,
            aspect_lock: None,
            copy_toast: true,
            show_menu_bar_icon: true,
            tray_guide_shown: false,
            shortcuts: crate::shortcut::default_bindings(),
            history_enabled: true,
            history_limit: 10,
            history_clipboard: false,
            history_locked: false,
            history_notch: false,
            history_text_limit: 100,
            save_dir: None,
            ask_save_path: true,
            quality_upload: OutputQuality::Original,
            quality_save: OutputQuality::Original,
            quality_clipboard: OutputQuality::Original,
            jpeg_quality: 82,
            png_compression: 6,
            name_preset: NamePreset::Short,
            image_template: "padada-{date}-{time}".into(),
            record_template: "padada-rec-{date}-{time}".into(),
            auto_start: false,
            default_width: 4.0,
            default_color: [255, 59, 48, 255],
            tool_styles: std::collections::HashMap::new(),
            default_font_size: 20.0,
            toolbar: crate::toolbar::ToolbarLayout::default_layout(),
            toolbar_rev: 6,
            shortcuts_rev: 1,
            update_check: true,
            auto_download_update: true,
            update_source: crate::update::UpdateSource::Auto,
            update_last_check: 0,
            tool_shortcuts: std::collections::BTreeMap::new(),
            countdown_secs: 3,
            window_shadow: true,
            shadow_size: 22,
            pin_all_spaces: false,
            record_dir: None,
            record_format: RecordFormat::Mp4,
            record_save: RecordSave::Ask,
            record_gif_fps: 10,
            record_system_audio: false,
            record_mic: false,
            mic_device: None,
            show_in_finder: true,
            translate: crate::translate::TranslateSettings::default(),
            ocr_provider: crate::ocr::OcrProvider::default(),
            ocr_cloud: crate::ocr::OcrCloudSettings::default(),
            beautify: crate::beautify::BeautifySettings::default(),
            imagehost: crate::imagehost::ImageHostSettings::default(),
            merge_mode: crate::merge::MergeMode::default(),
            watermark: crate::watermark::WatermarkSettings::default(),
            history_export_dir: None,
            history_export_suffix: history_export_suffix_default(),
            history_export_format: crate::history::ExportFormat::default(),
            hint_seen_crossborder: false,
            hint_seen_cs: false,
        }
    }
}

/// 旧配置没有 `toolbar_rev` 时不要用 `Default`（那已经是迁过的 2）。
fn toolbar_rev_unset() -> u32 {
    0
}

/// 旧项目名的文件名前缀。拆成两段写，源码里不出现旧名字。
const LEGACY_IMAGE_PREFIX: &str = concat!("cap", "cap-");
const LEGACY_RECORD_PREFIX: &str = concat!("cap", "cap-rec-");

impl Settings {
    pub fn shortcut_owner(
        &self,
        except: crate::shortcut::Action,
        trigger: crate::shortcut::Trigger,
    ) -> Option<crate::shortcut::Action> {
        use crate::shortcut::{Action, Trigger};
        fn canonical(t: Trigger) -> Trigger {
            #[cfg(windows)]
            {
                use crate::shortcut::{MOD_CTRL, MOD_META};
                let normalize = |m: u8| if m & MOD_CTRL != 0 {
                    (m & !MOD_CTRL) | MOD_META
                } else {
                    m
                };
                return match t {
                    Trigger::DoubleMod(m) => Trigger::DoubleMod(normalize(m)),
                    Trigger::Key { mods, key } => Trigger::Key { mods: normalize(mods), key },
                };
            }
            #[cfg(not(windows))]
            t
        }
        Action::ALL.into_iter().find(|&action| {
            action != except && self.shortcuts.get(action.id())
                .and_then(|v| Trigger::parse(v))
                .is_some_and(|other| canonical(other) == canonical(trigger))
        })
    }

    fn repair_clipboard_shortcut(&mut self) {
        use crate::shortcut::{Action, Trigger, default_bindings};
        let edit = Action::EditClipboardImage;
        let Some(trigger) = self.shortcuts.get(edit.id()).and_then(|v| Trigger::parse(v)) else {
            return;
        };
        // Capture comes first in Action::ALL. A second action would replace
        // the new desktop with the previous selection from the clipboard.
        if self.shortcut_owner(edit, trigger) == Some(Action::Capture) {
            let fallback = default_bindings().remove(edit.id()).unwrap_or_default();
            let free = Trigger::parse(&fallback)
                .is_some_and(|t| self.shortcut_owner(edit, t).is_none());
            self.shortcuts.insert(edit.id().into(), if free { fallback } else { String::new() });
        }
    }

    /// 把旧外观主题（`Light` / `System`）迁移成唯一的 `Dark`。
    ///
    /// 返回本次是否真的改动了值；重复调用返回 `false`，因此迁移是幂等的。
    /// 除 `theme` 外的所有字段保持原样。
    pub fn migrate_theme(&mut self) -> bool {
        let before = self.theme;
        self.theme = self.theme.normalized();
        before != self.theme
    }

    /// 历史保留数量收敛到合法范围。
    pub fn clamp(&mut self) {
        // 全软件固定深色：旧配置里的 Light / System 在这里一次性归一成 Dark。
        // 迁移是幂等的，重复调用只会返回 false，不会改动其它设置。
        self.migrate_theme();
        // 项目改名之前落盘的文件名模板仍是旧前缀：启动时静默换成本项目名，
        // 不让用户在保存对话框里看到别的项目名。
        for t in [&mut self.image_template, &mut self.record_template] {
            if let Some(rest) = t.strip_prefix(LEGACY_RECORD_PREFIX) {
                *t = format!("padada-rec-{rest}");
            } else if let Some(rest) = t.strip_prefix(LEGACY_IMAGE_PREFIX) {
                *t = format!("padada-{rest}");
            }
        }
        self.name_preset = NamePreset::detect(&self.image_template, &self.record_template);
        self.history_limit = self.history_limit.clamp(10, 200);
        self.history_text_limit = self.history_text_limit.clamp(10, 800);
        self.magnifier_zoom = self.magnifier_zoom.clamp(2.0, 16.0);
        self.jpeg_quality = self.jpeg_quality.clamp(1, 100);
        self.png_compression = self.png_compression.min(9);
        self.record_gif_fps = self.record_gif_fps.clamp(1, 30);
        match self.record_format {
            RecordFormat::LegacyManual => {
                self.record_format = RecordFormat::Mp4;
                self.record_save = RecordSave::Ask;
            }
            RecordFormat::LegacyGifManual => {
                self.record_format = RecordFormat::Gif;
                self.record_save = RecordSave::Ask;
            }
            _ => {}
        }
        self.default_width = self.default_width.clamp(1.0, 16.0);
        for style in self.tool_styles.values_mut() {
            style.width = style.width.clamp(1.0, 16.0);
            style.font_size = style.font_size.clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
            style.block = style.block.clamp(4.0, 32.0);
            style.zoom = style.zoom.clamp(1.5, 8.0);
        }
        self.default_font_size = self.default_font_size.clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
        // 只迁一次：仍是「手型在末尾」的旧出厂顺序时挪到主栏最前。
        // 之后用户再把工具拖走，不会被下一次启动拽回来。
        // 布局迁移只做一次；精确旧出厂形态才重置，用户改过的顺序不动。
        if self.toolbar_rev < 2 {
            self.toolbar.migrate_hand_to_front();
            // 只有旧默认 moveSelection=v 才清掉（V 归 Select）；h 等用户自定义保留。
            // 落盘值来自 Trigger::to_id()，字符已转小写，所以要忽略大小写比较。
            if self
                .tool_shortcuts
                .get("moveSelection")
                .is_some_and(|v| v.eq_ignore_ascii_case("v"))
            {
                self.tool_shortcuts.remove("moveSelection");
            }
            self.toolbar_rev = 2;
        }
        if self.toolbar_rev < 3 {
            self.toolbar.ensure_ocr_visible();
            self.toolbar_rev = 3;
        }
        if self.toolbar_rev < 4 {
            self.toolbar.ensure_translate_visible();
            self.toolbar_rev = 4;
        }
        if self.toolbar_rev < 5 {
            self.toolbar.ensure_beautify_visible();
            self.toolbar_rev = 5;
        }
        if self.toolbar_rev < 6 {
            self.toolbar.reposition_beautify();
            self.toolbar_rev = 6;
        }
        // 比例必须为正；非法值退回自由框选，避免除零
        self.aspect_lock = self.aspect_lock.filter(|r| *r > 0.05 && *r < 20.0);
        // 新版本新增的默认快捷键：老配置缺项时补上；
        // 显式清空（空串）是用户意图，保持为空。
        for (id, trigger) in crate::shortcut::default_bindings() {
            self.shortcuts.entry(id).or_insert(trigger);
        }
        // 一次性迁移：旧版 copy 默认也是 double:meta，双击 Ctrl 会同时 copy。
        // 只清理仍是旧默认值的 copy；用户自定义键或已改过的配置不动。
        if self.shortcuts_rev < 1 {
            let copy_id = crate::shortcut::Action::CopyToClipboard.id();
            if self
                .shortcuts
                .get(copy_id)
                .is_some_and(|v| v == "double:meta")
            {
                self.shortcuts.insert(copy_id.to_owned(), String::new());
            }
            self.shortcuts_rev = 1;
        }
        self.repair_clipboard_shortcut();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_default_unbinds_once_without_touching_custom_bindings() -> serde_json::Result<()> {
        use crate::shortcut::Action;
        let mut old: Settings = serde_json::from_value(serde_json::json!({
            "shortcuts": {
                "capture": "f1",
                "copy_to_clipboard": "double:meta"
            }
        }))?;
        old.clamp();
        assert_eq!(old.shortcuts.get("capture").map(String::as_str), Some("f1"));
        assert_eq!(
            old.shortcuts.get(Action::CopyToClipboard.id()).map(String::as_str),
            Some("")
        );
        assert_eq!(old.shortcuts_rev, 1);

        let mut custom: Settings = serde_json::from_value(serde_json::json!({
            "shortcuts": { "copy_to_clipboard": "ctrl+c" }
        }))?;
        custom.clamp();
        assert_eq!(
            custom.shortcuts.get(Action::CopyToClipboard.id()).map(String::as_str),
            Some("ctrl+c")
        );

        // 迁移只做一次：之后用户自己再绑 double:meta 不被清。
        let mut later: Settings = serde_json::from_value(serde_json::json!({
            "shortcuts_rev": 1,
            "shortcuts": { "copy_to_clipboard": "double:meta" }
        }))?;
        later.clamp();
        assert_eq!(
            later.shortcuts.get(Action::CopyToClipboard.id()).map(String::as_str),
            Some("double:meta")
        );
        Ok(())
    }

    #[test]
    fn legacy_manual_values_migrate_to_format_plus_ask() -> serde_json::Result<()> {
        let a: Settings = serde_json::from_value(serde_json::json!({"record_format": "Manual"}))?;
        let mut a = a;
        a.clamp();
        assert_eq!(a.record_format, RecordFormat::Mp4);
        assert_eq!(a.record_save, RecordSave::Ask);
        let b: Settings = serde_json::from_value(serde_json::json!({"record_format": "GifManual"}))?;
        let mut b = b;
        b.clamp();
        assert_eq!(b.record_format, RecordFormat::Gif);
        assert_eq!(b.record_save, RecordSave::Ask);
        Ok(())
    }

    #[test]
    fn legacy_gif_setting_maps_to_gif_format() -> serde_json::Result<()> {
        let settings: Settings = serde_json::from_value(serde_json::json!({
            "record_format": "Gif",
            "ffmpeg_path": "old-encoder.exe",
            "record_mic": true,
            "mic_device": "External microphone",
            "record_dir": "recordings",
        }))?;
        assert_eq!(settings.record_format, RecordFormat::Gif);
        assert!(settings.record_mic);
        assert_eq!(settings.mic_device.as_deref(), Some("External microphone"));
        assert_eq!(settings.record_dir.as_deref(), Some("recordings"));
        let serialized = serde_json::to_value(settings)?;
        assert_eq!(serialized["record_format"], "Gif");
        assert!(serialized.get("ffmpeg_path").is_none());
        Ok(())
    }

    #[test]
    fn default_templates_use_current_brand() {
        let s = Settings::default();
        assert_eq!(s.image_template, "padada-{date}-{time}");
        assert_eq!(s.record_template, "padada-rec-{date}-{time}");
    }

    #[test]
    fn clipboard_conflict_preserves_capture_and_other_custom_shortcuts() {
        let mut s = Settings::default();
        let edit = "edit_clipboard_image";
        s.shortcuts.insert(edit.into(), "double:meta".into());
        s.clamp();
        assert_eq!(s.shortcuts[edit], "shift+cmd+0");
        assert_eq!(s.shortcuts["capture"], "double:meta");
        s.shortcuts.insert("ocr".into(), "shift+cmd+0".into());
        s.shortcuts.insert(edit.into(), "double:meta".into());
        s.clamp();
        assert_eq!(s.shortcuts[edit], "");
        assert_eq!(s.shortcuts["ocr"], "shift+cmd+0");
        s.shortcuts.insert(edit.into(), "alt+7".into());
        s.clamp();
        assert_eq!(s.shortcuts[edit], "alt+7");
    }

    #[test]
    fn old_config_gets_new_default_shortcuts() {
        let mut s = Settings::default();
        s.shortcuts.clear();
        s.shortcuts.insert("capture".into(), "double:meta".into());
        // 显式清空的项不能被默认值补回来
        s.shortcuts.insert("ocr".into(), String::new());
        s.clamp();
        assert!(s.shortcuts.contains_key("capture_full_screen"));
        assert!(s.shortcuts.contains_key("record"));
        assert_eq!(s.shortcuts.get("ocr").map(|v| v.as_str()), Some(""));
    }

    #[test]
    fn legacy_filename_prefix_is_migrated_to_current_brand() {
        let mut s = Settings {
            image_template: concat!("cap", "cap-{date}-{time}").into(),
            record_template: concat!("cap", "cap-rec-{date}-{time}").into(),
            ..Default::default()
        };
        s.clamp();
        assert_eq!(s.image_template, "padada-{date}-{time}");
        assert_eq!(s.record_template, "padada-rec-{date}-{time}");
        assert_eq!(s.name_preset, NamePreset::Short);
    }

    #[test]
    fn aspect_lock_rejects_invalid_values() {
        let mut s = Settings {
            aspect_lock: Some(0.0),
            ..Default::default()
        };
        s.clamp();
        assert!(s.aspect_lock.is_none());

        s.aspect_lock = Some(16.0 / 9.0);
        s.clamp();
        assert!(s.aspect_lock.is_some());
    }

    #[test]
    fn old_settings_without_aspect_field_still_loads() {
        // 兼容升级：旧 settings.json 没有 aspect_lock 字段
        let old = r#"{"lang":"Zh","magnifier":true}"#;
        let s: Settings = serde_json::from_str(old).expect("旧配置应能解析");
        assert!(s.aspect_lock.is_none());
        assert!(s.history_enabled);
    }

    #[test]
    fn old_settings_without_menu_bar_field_still_loads() {
        // 兼容升级：旧 settings.json 没有 show_menu_bar_icon 字段时有默认值
        let s: Settings = serde_json::from_str(r#"{"lang":"Zh","copy_toast":false}"#).unwrap();
        assert!(s.show_menu_bar_icon);
        assert!(!s.copy_toast);
    }

    #[test]
    fn font_size_clamped_to_shared_bounds() {
        let mut s = Settings {
            default_font_size: 1000.0,
            ..Default::default()
        };
        s.clamp();
        assert_eq!(s.default_font_size, FONT_SIZE_MAX);
        s.default_font_size = 0.0;
        s.clamp();
        assert_eq!(s.default_font_size, FONT_SIZE_MIN);
    }

    #[test]
    fn old_factory_toolbar_moves_hand_to_front_once() {
        use crate::toolbar::{ToolbarItem, ToolbarLayout};

        // 精确的上一版 18+10 出厂形态（不是用户改过的布局）。
        let mut legacy = ToolbarLayout::default_layout();
        legacy.hidden = vec![ToolbarItem::Beautify, ToolbarItem::ScrollCapture];
        legacy.side = vec![
            ToolbarItem::InsertImage,
            ToolbarItem::Rotate,
            ToolbarItem::Ocr,
            ToolbarItem::ScreenshotTranslate,
            ToolbarItem::Upload,
            ToolbarItem::Save,
            ToolbarItem::Pin,
            ToolbarItem::Record,
            ToolbarItem::Close,
            ToolbarItem::Confirm,
        ];
        let mut saved = Settings {
            toolbar: legacy,
            toolbar_rev: 0,
            ..Settings::default()
        };
        let text = serde_json::to_string(&saved).unwrap();
        saved = serde_json::from_str(&text).unwrap();
        assert_eq!(saved.toolbar_rev, 0);
        assert_eq!(saved.toolbar.primary[0], ToolbarItem::Select);
        saved.clamp();
        assert_eq!(saved.toolbar.primary[0], ToolbarItem::Select);
        assert_eq!(saved.toolbar, ToolbarLayout::default_layout());
        assert_eq!(saved.toolbar_rev, 6);

        saved.toolbar.remove(ToolbarItem::MoveSelection);
        saved.toolbar.primary.push(ToolbarItem::MoveSelection);
        let rearranged = saved.toolbar.clone();
        saved.clamp();
        assert_eq!(saved.toolbar, rearranged, "迁过之后用户自己的顺序要留下");
    }

    #[test]
    fn old_move_selection_v_is_cleared_once_h_is_kept() {
        let mut s = Settings {
            toolbar_rev: 1,
            ..Settings::default()
        };
        s.tool_shortcuts
            .insert("moveSelection".to_owned(), "v".to_owned());
        s.clamp();
        assert!(!s.tool_shortcuts.contains_key("moveSelection"));
        assert_eq!(s.toolbar_rev, 6);

        let mut s = Settings {
            toolbar_rev: 1,
            ..Settings::default()
        };
        s.tool_shortcuts
            .insert("moveSelection".to_owned(), "h".to_owned());
        s.clamp();
        assert_eq!(s.tool_shortcuts.get("moveSelection").map(String::as_str), Some("h"));

        // 已迁过的配置（rev2）不再碰用户快捷键。
        let mut s = Settings {
            toolbar_rev: 2,
            ..Settings::default()
        };
        s.tool_shortcuts
            .insert("moveSelection".to_owned(), "v".to_owned());
        s.clamp();
        assert_eq!(s.tool_shortcuts.get("moveSelection").map(String::as_str), Some("v"));
    }

    #[test]
    fn tray_guide_flag_round_trips() {
        let mut s = Settings::default();
        assert!(!s.tray_guide_shown);
        s.tray_guide_shown = true;
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(back.tray_guide_shown);
        // 旧配置缺字段默认 false，只会在首次隐藏时弹一次。
        let old: Settings = serde_json::from_str(r#"{"lang":"Zh"}"#).unwrap();
        assert!(!old.tray_guide_shown);
    }

    #[test]
    fn settings_without_toolbar_rev_count_as_unmigrated() {
        let s: Settings = serde_json::from_str(r#"{"lang":"Zh"}"#).unwrap();
        assert_eq!(s.toolbar_rev, 0);
    }

    #[test]
    fn per_tool_styles_survive_round_trip_and_old_config_still_loads() {
        use crate::annotation::Tool;

        let mut s = Settings::default();
        let rect = ToolStyle {
            color: [255, 0, 0, 255],
            width: 2.0,
            filled: true,
            font_size: 18.0,
            dash: true,
            bold: false,
            rounded: true,
            outline: false,
            sketch: false,
            block: 10.0,
            zoom: 2.0,
        };
        let arrow = ToolStyle {
            color: [0, 122, 255, 255],
            width: 6.0,
            filled: false,
            font_size: 24.0,
            dash: false,
            bold: true,
            rounded: false,
            outline: true,
            sketch: true,
            block: 10.0,
            zoom: 2.0,
        };
        let mut rect = rect;
        rect.block = 18.0;
        rect.zoom = 3.0;
        s.tool_styles.insert(Tool::Rect, rect);
        s.tool_styles.insert(Tool::Arrow, arrow);
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.tool_styles.get(&Tool::Rect), Some(&rect));
        assert_eq!(back.tool_styles.get(&Tool::Rect).unwrap().block, 18.0);
        assert_eq!(back.tool_styles.get(&Tool::Rect).unwrap().zoom, 3.0);
        assert_eq!(back.tool_styles.get(&Tool::Arrow), Some(&arrow));

        // 旧配置（含已废弃的 tool_colors）仍要能解析：未知字段忽略，
        // 按工具样式为空 → 所有工具回落到默认色/默认线宽。
        let old: Settings = serde_json::from_str(
            r#"{"lang":"Zh","default_color":[1,2,3,255],"tool_colors":{"Rect":[9,9,9,255]}}"#,
        )
        .unwrap();
        assert!(old.tool_styles.is_empty());
        assert_eq!(old.default_color, [1, 2, 3, 255]);
    }

    #[test]
    fn per_tool_width_is_clamped_and_falls_back_to_red_default() {
        use crate::annotation::Tool;

        let mut s = Settings::default();
        s.tool_styles.insert(
            Tool::Line,
            ToolStyle {
                color: [0, 0, 0, 255],
                width: 99.0,
                filled: false,
                font_size: 5.0,
                dash: false,
                bold: false,
                rounded: false,
                outline: false,
                sketch: false,
                block: 10.0,
                zoom: 2.0,
            },
        );
        s.clamp();
        assert_eq!(s.tool_styles[&Tool::Line].width, 16.0);
        assert_eq!(s.tool_styles[&Tool::Line].font_size, FONT_SIZE_MIN);

        // 没有单独调过的工具：默认就是调色板第一格的红。
        let fallback = ToolStyle::fallback(&Settings::default());
        assert_eq!(fallback.color, [255, 59, 48, 255]);
        assert_eq!(fallback.width, Settings::default().default_width);
        assert!(!fallback.filled);
        assert_eq!(fallback.font_size, Settings::default().default_font_size);
    }

    #[test]
    fn aspect_lock_survives_round_trip() {
        let s = Settings {
            aspect_lock: Some(1.0),
            ..Default::default()
        };
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.aspect_lock, Some(1.0));
    }
    #[test]
    fn 嵌套设置缺字段不会让整份配置失效() {
        // 实测踩过：imagehost 少了 markdown_link 一个键，整份 Settings 反序列化失败，
        // 层层 unwrap_or_default 之后**所有**设置（语言、图床展开态、翻译配置）静默回默认值。
        let s: Settings = serde_json::from_str(
            r#"{"lang":"En","imagehost":{"forms":{"tencent-cos":{"expanded":true}}}}"#,
        )
        .unwrap();
        assert_eq!(s.lang, crate::i18n::Lang::En);
        assert!(!s.imagehost.markdown_link);
        assert!(s.imagehost.forms["tencent-cos"].expanded);

        let t: Settings =
            serde_json::from_str(r#"{"translate":{"forms":{"deepseek":{"expanded":true}}}}"#)
                .unwrap();
        assert!(t.translate.forms["deepseek"].expanded);
        assert!(t.translate.dictionary_mode);

        // 新增的合并/水印/批量导出字段同样要能缺席。
        let u: Settings = serde_json::from_str(r#"{"lang":"Zh"}"#).unwrap();
        assert_eq!(u.merge_mode, crate::merge::MergeMode::Vertical);
        assert!(!u.watermark.enabled);
        assert_eq!(u.history_export_suffix, "-export");
        assert_eq!(u.history_export_format, crate::history::ExportFormat::Png);
    }
}

#[cfg(test)]
mod auto_download_settings_tests {
    use super::*;

    #[test]
    fn auto_download_defaults_true_for_old_config_and_roundtrips() {
        // 旧配置没有该键：默认开启，且其它字段照常保留。
        let old: Settings = serde_json::from_str(r#"{"lang":"En","magnifier":false}"#).unwrap();
        assert!(old.auto_download_update);
        assert_eq!(old.lang, Lang::En);
        assert!(!old.magnifier);

        // 显式关闭必须能读回来，序列化后也不丢。
        let off: Settings = serde_json::from_str(r#"{"auto_download_update":false}"#).unwrap();
        assert!(!off.auto_download_update);
        let back: Settings =
            serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert!(!back.auto_download_update);
        assert!(Settings::default().auto_download_update);
    }
}

#[cfg(test)]
mod theme_pref_tests {
    use super::*;

    #[test]
    fn theme_defaults_to_dark_and_legacy_values_migrate_once() {
        let s = Settings::default();
        assert_eq!(s.theme, ThemePref::Dark);
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"theme\":\"Dark\""));
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.theme, ThemePref::Dark);

        // 旧配置里的 Light / System 仍可反序列化（serde 兼容），
        // 但读取后必须归一成 Dark，且其它设置原样保留。
        for legacy in ["System", "Light"] {
            let raw = format!(r#"{{"theme":"{legacy}","lang":"En","magnifier":false}}"#);
            let mut parsed: Settings = serde_json::from_str(&raw).unwrap();
            parsed.clamp();
            assert_eq!(parsed.theme, ThemePref::Dark, "legacy={legacy}");
            assert_eq!(parsed.lang, Lang::En);
            assert!(!parsed.magnifier);
            // 幂等：第二次迁移不再改动。
            assert!(!parsed.migrate_theme(), "legacy={legacy}");
            assert_eq!(parsed.theme, ThemePref::Dark);
        }
    }
}

#[cfg(test)]
mod output_quality_tests {
    use super::*;

    #[test]
    fn quality_params_default_for_old_settings_and_roundtrip() {
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.jpeg_quality, 82);
        assert_eq!(old.png_compression, 6);

        let mut s = Settings::default();
        s.jpeg_quality = 95;
        s.png_compression = 9;
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.jpeg_quality, 95);
        assert_eq!(back.png_compression, 9);
    }
}

#[cfg(test)]
mod ocr_legacy_id_tests {
    use super::*;

    #[test]
    fn old_open_ai_compatible_id_keeps_other_settings() {
        let s: Settings = serde_json::from_str(
            r#"{"lang":"En","magnifier":false,"history_limit":42,"ocr_provider":"open-ai-compatible"}"#,
        )
        .unwrap();
        assert_eq!(s.ocr_provider, crate::ocr::OcrProvider::OpenAiCompatible);
        assert_eq!(s.lang, Lang::En);
        assert!(!s.magnifier);
        assert_eq!(s.history_limit, 42);
        let back = serde_json::to_string(&s.ocr_provider).unwrap();
        assert_eq!(back, r#""openai-compatible""#);
    }

    #[test]
    fn new_settings_default_to_dark_theme() {
        assert_eq!(Settings::default().theme, ThemePref::Dark);
        let parsed: Settings = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(parsed.theme, ThemePref::Dark);
        // 旧配置保存过 Light/System 时，读取（clamp）后归一到深色。
        let mut light: Settings =
            serde_json::from_value(serde_json::json!({"theme":"Light"})).unwrap();
        light.clamp();
        assert_eq!(light.theme, ThemePref::Dark);
        let mut system: Settings =
            serde_json::from_value(serde_json::json!({"theme":"System"})).unwrap();
        system.clamp();
        assert_eq!(system.theme, ThemePref::Dark);
    }
}
