//! 设置的持久化与历史/缩略图加载。

use padada_platform::storage;
use padada_ui::tex;
use padada_ui::theme;
use egui::Context;

use crate::app::App;

impl App {
    /// 把当前编辑态默认值回写进设置并落盘。
    pub(crate) fn persist_settings(&mut self) {
        self.settings.default_width = self.width;
        self.settings.default_font_size = self.font_size;
        self.settings.default_color = theme::to_rgba(self.color);
        self.settings.clamp();
        // 快捷键是"注册到系统"的状态：变了才重新注册，滑块拖动不动它。
        if self.hotkey_bound != self.settings.shortcuts {
            self.hotkey_control.update(&self.settings.shortcuts);
            self.hotkey_bound = self.settings.shortcuts.clone();
        }
        let _ = storage::save_settings(&self.settings);
    }

    pub(crate) fn load_history(&mut self) {
        self.history = storage::list_history();
    }

    pub(crate) fn load_thumbs(&mut self, ctx: &Context) {
        for entry in &self.history {
            if self.thumbs.contains_key(&entry.id) {
                continue;
            }
            if entry.thumb.is_empty() {
                continue;
            }
            if let Ok(img) = image::open(storage::thumb_path(entry)) {
                let rgba = img.to_rgba8();
                let handle = tex::upload(ctx, format!("thumb-{}", entry.id), &rgba);
                self.thumbs.insert(entry.id.clone(), handle);
            }
        }
    }
}

/// 把绝对路径缩成真机那种 `~/Documents/...`。
/// 只做显示用，不参与任何落盘判断。
/// 默认录制目录：真机是 `~/Documents/record`（与截图的 `~/Documents/screenshots` 并列）。
pub(super) fn default_record_dir() -> std::path::PathBuf {
    storage::default_save_dir()
        .parent()
        .map(|p| p.join("record"))
        .unwrap_or_else(|| storage::default_save_dir().join("record"))
}

pub(super) fn user_path_label(p: &std::path::Path) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home = std::path::PathBuf::from(home);
        if let Ok(rest) = p.strip_prefix(&home) {
            return format!("~/{}", rest.display());
        }
    }
    p.display().to_string()
}
