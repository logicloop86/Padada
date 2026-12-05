//! 应用设置：纯数据 + 默认值，落盘由 platform 层负责。

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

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
    /// 历史保留条数（5 - 100）
    pub history_limit: usize,
    /// 保存目录（None = 图片目录）
    pub save_dir: Option<String>,
    /// 保存前询问路径
    pub ask_save_path: bool,
    /// 开机自启
    pub auto_start: bool,
    /// 默认线宽
    pub default_width: f32,
    /// 默认颜色 RGBA
    pub default_color: [u8; 4],
    /// 默认字号
    pub default_font_size: f32,
    /// 编辑器工具栏布局（主 / 侧 / 隐藏），缺失时用出厂布局
    #[serde(default)]
    pub toolbar: crate::toolbar::ToolbarLayout,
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
            history_limit: 30,
            save_dir: None,
            ask_save_path: false,
            auto_start: false,
            default_width: 4.0,
            default_color: [255, 59, 48, 255],
            default_font_size: 20.0,
            toolbar: crate::toolbar::ToolbarLayout::default_layout(),
            tool_shortcuts: std::collections::BTreeMap::new(),
            countdown_secs: 3,
            window_shadow: true,
            shadow_size: 22,
            pin_all_spaces: false,
        }
    }
}

impl Settings {
    /// 历史保留数量收敛到合法范围。
    pub fn clamp(&mut self) {
        self.history_limit = self.history_limit.clamp(5, 100);
        self.magnifier_zoom = self.magnifier_zoom.clamp(2.0, 16.0);
        self.default_width = self.default_width.clamp(1.0, 16.0);
        self.default_font_size = self.default_font_size.clamp(10.0, 100.0);
        // 比例必须为正；非法值退回自由框选，避免除零
        self.aspect_lock = self.aspect_lock.filter(|r| *r > 0.05 && *r < 20.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn aspect_lock_survives_round_trip() {
        let s = Settings {
            aspect_lock: Some(1.0),
            ..Default::default()
        };
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.aspect_lock, Some(1.0));
    }
}