//! 设置的持久化与历史/缩略图加载。

use std::sync::mpsc::TryRecvError;

use padada_platform::storage;
use padada_ui::tex;
use egui::Context;

use crate::app::App;

impl App {
    /// 把当前编辑态默认值回写进设置并落盘。
    pub(crate) fn persist_settings(&mut self) {
        // default_* 只作「没单独调过的工具」的回落基线，不再跟着当前工具漂移：
        // 否则选了蓝色之后，所有没调过的工具都会跟着变蓝（默认应当始终是红的）。
        let fallback = padada_core::settings::ToolStyle::fallback(&self.settings);
        self.settings.tool_styles = self
            .tool_styles
            .iter()
            .filter(|(_, style)| **style != fallback)
            .map(|(tool, style)| (*tool, *style))
            .collect();
        self.settings.clamp();
        // 快捷键是"注册到系统"的状态：变了才重新注册，滑块拖动不动它。
        if self.hotkey_bound != self.settings.shortcuts {
            if let Some(hotkeys) = self.hotkeys.as_ref() {
                hotkeys.control.update(&self.settings.shortcuts);
            }
            self.hotkey_bound = self.settings.shortcuts.clone();
        }
        let _ = storage::save_settings(&self.settings);
    }

    pub(crate) fn load_history(&mut self) {
        self.history = storage::list_history();
        self.prune_editor_drafts();
        // 截图/端到端脚本用：启动即全选，省去逐行点勾选框。
        if std::env::var_os("PADADA_DEBUG_SELECT_HISTORY").is_some() {
            self.history_selected = self.history.iter().map(|e| e.id.clone()).collect();
        }
    }

    /// 历史缩略图只在后台解码；主线程每帧非阻塞收结果、上传纹理。
    pub(crate) fn load_thumbs(&mut self, ctx: &Context) {
        if self.thumb_rx.is_some() {
            return;
        }
        let mut jobs = Vec::new();
        for entry in &self.history {
            if self.thumbs.contains_key(&entry.id) || entry.thumb.is_empty() {
                continue;
            }
            jobs.push((entry.id.clone(), storage::thumb_path(entry)));
        }
        if jobs.is_empty() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for (id, path) in jobs {
                if let Ok(img) = image::open(&path) {
                    let _ = tx.send((id, img.to_rgba8()));
                }
            }
        });
        self.thumb_rx = Some(rx);
        ctx.request_repaint();
    }

    /// 隐藏态历史弹窗没有主窗口帧循环，异步 poll 跑不起来；无后台任务时每帧同步补 16 张。
    pub(crate) fn load_thumbs_now(&mut self, ctx: &Context) {
        let mut budget = 16usize;
        for entry in &self.history {
            if budget == 0 { break; }
            if self.thumbs.contains_key(&entry.id) || entry.thumb.is_empty() {
                continue;
            }
            if let Ok(img) = image::open(storage::thumb_path(entry)) {
                let handle = tex::upload_owned(
                    ctx,
                    format!("thumb-{}", entry.id),
                    img.to_rgba8(),
                    egui::TextureOptions::LINEAR,
                );
                self.thumbs.insert(entry.id.clone(), handle);
                budget -= 1;
            }
        }
    }

    /// 非阻塞收缩略图解码结果并上传纹理；解码期间定时唤醒。
    pub(crate) fn poll_thumbs(&mut self, ctx: &Context) {
        let Some(rx) = self.thumb_rx.as_ref() else {
            return;
        };
        let mut any = false;
        loop {
            match rx.try_recv() {
                Ok((id, rgba)) => {
                    if self.thumbs.contains_key(&id) {
                        continue;
                    }
                    // 缩略图是解码产物、随用随丢，直接交所有权（省一次整图拷贝）。
                    let handle = tex::upload_owned(ctx, format!("thumb-{id}"), rgba, egui::TextureOptions::LINEAR);
                    self.thumbs.insert(id, handle);
                    any = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.thumb_rx = None;
                    // 解码期间可能又来了新历史：收完这一批再看看还缺不缺。
                    self.load_thumbs(ctx);
                    break;
                }
            }
        }
        if any {
            ctx.request_repaint();
        }
        if self.thumb_rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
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
    // Windows 的 HOME 可能是 `C:\Users\x`，直接拼 "~/" 会得到
    // `~/Documents\screenshots` 混用正反斜杠；分隔符跟随平台。
    let sep = std::path::MAIN_SEPARATOR;
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = std::path::PathBuf::from(home);
        if let Ok(rest) = p.strip_prefix(&home) {
            return format!("~{sep}{}", rest.display());
        }
    }
    p.display().to_string()
}