//! 轻提示（toast）与「延时自动收起」的唯一实现。

use std::time::{Duration, Instant};

use super::App;

const TOAST_MS: u64 = 1600;

impl App {
    /// 弹一条提示。
    pub(crate) fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_millis(TOAST_MS)));
    }

    /// 取当前仍然有效的提示文本。
    pub(crate) fn toast_text(&self) -> Option<&str> {
        self.toast
            .as_ref()
            .filter(|(_, until)| *until > Instant::now())
            .map(|(m, _)| m.as_str())
    }

    /// 每帧调用：到期的提示自动清除。
    pub(crate) fn expire_toast(&mut self) {
        if let Some((_, until)) = &self.toast {
            if *until <= Instant::now() {
                self.toast = None;
            }
        }
    }

    /// 安排「过一会儿自动隐藏窗口」（复制成功后用）。
    pub(crate) fn schedule_close(&mut self, ms: u64) {
        self.hide_at = Some(Instant::now() + Duration::from_millis(ms));
    }

    /// 到点则该隐藏。
    pub(crate) fn close_due(&self) -> bool {
        self.hide_at.map(|at| Instant::now() >= at).unwrap_or(false)
    }
}
