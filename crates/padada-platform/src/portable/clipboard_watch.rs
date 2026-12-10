//! 剪贴板变化的差分。Windows 在系统通知里调用，其它平台用低频轮询调用。
//!
//! 差分只写这一份：文件列表优先，空了再看文本。图片进剪贴板时文本通常读不到，
//! 不会因此误报一次“文本变了”。

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use super::clipboard::PortableClipboard;
use crate::api::ClipboardBackend;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardWatchEvent {
    Text(String),
    Files(Vec<PathBuf>),
}

pub struct WatchState {
    last_text: String,
    last_files: Vec<PathBuf>,
}

impl WatchState {
    pub fn new() -> Self {
        Self {
            last_text: String::new(),
            last_files: Vec::new(),
        }
    }

    /// 读一次剪贴板。内容和上次相同就返回 `None`。
    pub fn poll(&mut self) -> Option<ClipboardWatchEvent> {
        let clipboard = PortableClipboard;
        if let Ok(files) = clipboard.read_files() {
            if !files.is_empty() {
                if files != self.last_files {
                    self.last_files = files.clone();
                    self.last_text.clear();
                    return Some(ClipboardWatchEvent::Files(files));
                }
                self.last_text.clear();
                return None;
            }
            self.last_files.clear();
        }
        if let Ok(Some(text)) = clipboard.read_text() {
            if !text.trim().is_empty() && text != self.last_text {
                self.last_text = text.clone();
                return Some(ClipboardWatchEvent::Text(text));
            }
        }
        None
    }
}

impl Default for WatchState {
    fn default() -> Self {
        Self::new()
    }
}

/// 没有剪贴板通知的平台：900ms 看一次。空闲时只有这一下睡眠唤醒。
///
/// Windows 正常走系统监听，这条只在非 Windows 的装配点用到，所以 Windows 编译会看见它闲置。
#[allow(dead_code)]
pub fn spawn_polling(wake: Arc<dyn Fn() + Send + Sync>) -> Receiver<ClipboardWatchEvent> {
    let (tx, rx) = channel();
    thread::spawn(move || run_poll_loop(tx, wake));
    rx
}

pub fn run_poll_loop(tx: std::sync::mpsc::Sender<ClipboardWatchEvent>, wake: Arc<dyn Fn() + Send + Sync>) {
    let mut state = WatchState::new();
    loop {
        thread::sleep(Duration::from_millis(900));
        if let Some(ev) = state.poll() {
            if tx.send(ev).is_err() {
                break;
            }
            wake();
        }
    }
}
