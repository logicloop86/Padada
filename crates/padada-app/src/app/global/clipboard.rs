//! 剪贴板文本/文件历史与历史切换。

use crate::app::App;

impl App {
    /// 剪贴板文本历史：开启时把文本渲染成卡片写进历史列表。
    pub(crate) fn record_clipboard_text(&mut self, ctx: &egui::Context, text: &str) {
        if !self.settings.history_clipboard || self.settings.history_locked {
            return;
        }
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let short: String = if trimmed.chars().count() > 4000 {
            trimmed.chars().take(4000).collect()
        } else {
            trimmed.to_owned()
        };
        let img = padada_core::export::text_card(&short);
        if let Ok(entry) = padada_platform::storage::push_history_kind_text(
            &img,
            self.settings.history_text_limit,
            padada_core::history::HistoryKind::Text,
            Some(&short),
        ) {
            self.history.insert(0, entry);
            // 缩略图不在这里上传：隐藏态/其它页看不到历史，等真正打开历史页再懒加载。
            if self.history_popup {
                self.load_thumbs(ctx);
            }
            ctx.request_repaint();
        }
    }

    /// 剪贴板文件历史：开启时记录文件引用，不复制文件。

    pub(crate) fn record_clipboard_files(
        &mut self,
        ctx: &egui::Context,
        files: &[std::path::PathBuf],
    ) {
        if !self.settings.history_clipboard || self.settings.history_locked {
            return;
        }
        for path in files.iter().take(20) {
            if let Ok(entry) = padada_platform::storage::push_file_history(
                path,
                self.settings.history_text_limit,
            ) {
                self.history.retain(|e| e.id != entry.id);
                self.history.insert(0, entry);
            }
        }
        if self.history_popup {
            self.load_thumbs(ctx);
        }
        ctx.request_repaint();
    }

    /// 把当前画布上传到设置页启用的图床（当前实现：自定义 HTTP）。

    /// 上一张 / 下一张历史截图（只在编辑态有效）。
    pub(crate) fn cycle_history(&mut self, ctx: &egui::Context, delta: isize) {
        if self.history.is_empty() {
            self.toast("还没有历史截图");
            return;
        }
        let len = self.history.len();
        let current = self
            .current_history
            .as_ref()
            .and_then(|id| self.history.iter().position(|e| &e.id == id));
        let next = match current {
            Some(i) => (i as isize + delta).rem_euclid(len as isize) as usize,
            None => 0,
        };
        let id = self.history[next].id.clone();
        self.open_history_doc(ctx, &id);
    }
}
