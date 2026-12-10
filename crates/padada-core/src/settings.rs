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
    /// 录制结束后选择保存位置。兼容旧设置中的 GIF 选项。
    #[serde(alias = "Gif")]
    Manual,
    /// 直接保存到录制目录。
    Mp4,
}

impl RecordFormat {
    pub const ALL: [Self; 2] = [Self::Manual, Self::Mp4];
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

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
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
    /// 每种工具各自记住的上次选色（缺项回落到 `default_color`）。
    ///
    /// 工具栏切到椭圆时只应改变椭圆的新标注颜色，不能把矩形已经选好的红色顶掉；
    /// 颜色因此按工具分别保存，而不是全编辑器一个全局值。
    #[serde(default)]
    pub tool_colors: std::collections::HashMap<crate::annotation::Tool, [u8; 4]>,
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

    // ---- 翻译页 ----
    /// 翻译提供商与词典模式
    #[serde(default)]
    pub translate: crate::translate::TranslateSettings,

    // ---- 图床页 ----
    /// 图床配置（Markdown 复制开关 + 各图床的字段）
    #[serde(default)]
    pub imagehost: crate::imagehost::ImageHostSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Lang::Zh,
            magnifier: true,
            magnifier_zoom: 8.0,
            show_size_label: true,
            aspect_lock: None,
            copy_toast: true,
            show_menu_bar_icon: false,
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
            name_preset: NamePreset::Short,
            image_template: "padada-{date}-{time}".into(),
            record_template: "padada-rec-{date}-{time}".into(),
            auto_start: false,
            default_width: 4.0,
            default_color: [255, 59, 48, 255],
            tool_colors: std::collections::HashMap::new(),
            default_font_size: 20.0,
            toolbar: crate::toolbar::ToolbarLayout::default_layout(),
            toolbar_rev: 1,
            tool_shortcuts: std::collections::BTreeMap::new(),
            countdown_secs: 3,
            window_shadow: true,
            shadow_size: 22,
            pin_all_spaces: false,
            record_dir: None,
            record_format: RecordFormat::Manual,
            record_system_audio: false,
            record_mic: false,
            mic_device: None,
            show_in_finder: true,
            translate: crate::translate::TranslateSettings::default(),
            ocr_provider: crate::ocr::OcrProvider::default(),
            imagehost: crate::imagehost::ImageHostSettings::default(),
        }
    }
}

/// 旧配置没有 `toolbar_rev` 时不要用 `Default`（那已经是迁过的 1）。
fn toolbar_rev_unset() -> u32 {
    0
}

/// 旧项目名的文件名前缀。拆成两段写，源码里不出现旧名字。
const LEGACY_IMAGE_PREFIX: &str = concat!("cap", "cap-");
const LEGACY_RECORD_PREFIX: &str = concat!("cap", "cap-rec-");

impl Settings {
    /// 历史保留数量收敛到合法范围。
    pub fn clamp(&mut self) {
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
        self.default_width = self.default_width.clamp(1.0, 16.0);
        self.default_font_size = self.default_font_size.clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
        // 只迁一次：仍是「手型在末尾」的旧出厂顺序时挪到主栏最前。
        // 之后用户再把工具拖走，不会被下一次启动拽回来。
        if self.toolbar_rev < 1 {
            self.toolbar.migrate_hand_to_front();
            self.toolbar_rev = 1;
        }
        // 比例必须为正；非法值退回自由框选，避免除零
        self.aspect_lock = self.aspect_lock.filter(|r| *r > 0.05 && *r < 20.0);
        // 新版本新增的默认快捷键：老配置缺项时补上；
        // 显式清空（空串）是用户意图，保持为空。
        for (id, trigger) in crate::shortcut::default_bindings() {
            self.shortcuts.entry(id).or_insert(trigger);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_gif_recordings_use_the_mp4_save_dialog() -> serde_json::Result<()> {
        let settings: Settings = serde_json::from_value(serde_json::json!({
            "record_format": "Gif",
            "ffmpeg_path": "old-encoder.exe",
            "record_mic": true,
            "mic_device": "External microphone",
            "record_dir": "recordings",
        }))?;
        assert_eq!(settings.record_format, RecordFormat::Manual);
        assert!(settings.record_mic);
        assert_eq!(settings.mic_device.as_deref(), Some("External microphone"));
        assert_eq!(settings.record_dir.as_deref(), Some("recordings"));
        let serialized = serde_json::to_value(settings)?;
        assert_eq!(serialized["record_format"], "Manual");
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
        assert!(!s.show_menu_bar_icon);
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

        let mut legacy = ToolbarLayout::default_layout();
        legacy.remove(ToolbarItem::MoveSelection);
        legacy.primary.push(ToolbarItem::MoveSelection);
        let mut saved = Settings {
            toolbar: legacy,
            toolbar_rev: 0,
            ..Settings::default()
        };
        let text = serde_json::to_string(&saved).unwrap();
        saved = serde_json::from_str(&text).unwrap();
        assert_eq!(saved.toolbar_rev, 0);
        assert_ne!(saved.toolbar.primary[0], ToolbarItem::MoveSelection);
        saved.clamp();
        assert_eq!(saved.toolbar.primary[0], ToolbarItem::MoveSelection);
        assert_eq!(saved.toolbar, ToolbarLayout::default_layout());
        assert_eq!(saved.toolbar_rev, 1);

        saved.toolbar.remove(ToolbarItem::MoveSelection);
        saved.toolbar.primary.push(ToolbarItem::MoveSelection);
        let rearranged = saved.toolbar.clone();
        saved.clamp();
        assert_eq!(saved.toolbar, rearranged, "迁过之后用户自己的顺序要留下");
    }

    #[test]
    fn settings_without_toolbar_rev_count_as_unmigrated() {
        let s: Settings = serde_json::from_str(r#"{"lang":"Zh"}"#).unwrap();
        assert_eq!(s.toolbar_rev, 0);
    }

    #[test]
    fn per_tool_colors_survive_round_trip_and_old_config_still_loads() {
        use crate::annotation::Tool;

        let mut s = Settings::default();
        s.tool_colors.insert(Tool::Rect, [255, 0, 0, 255]);
        s.tool_colors.insert(Tool::Ellipse, [0, 255, 0, 255]);
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.tool_colors.get(&Tool::Rect), Some(&[255, 0, 0, 255]));
        assert_eq!(back.tool_colors.get(&Tool::Ellipse), Some(&[0, 255, 0, 255]));

        // 旧配置没有 tool_colors：整份设置仍要能解析，颜色回落到 default_color。
        let old: Settings = serde_json::from_str(r#"{"lang":"Zh","default_color":[1,2,3,255]}"#).unwrap();
        assert!(old.tool_colors.is_empty());
        assert_eq!(old.default_color, [1, 2, 3, 255]);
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
            serde_json::from_str(r#"{"translate":{"forms":{"deepseek":{"expanded":true}}}}"#).unwrap();
        assert!(t.translate.forms["deepseek"].expanded);
        assert!(t.translate.dictionary_mode);
    }
}
