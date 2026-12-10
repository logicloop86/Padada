//! macOS 菜单栏图标。状态栏项还没接 NSStatusItem，先按不支持降级。

use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::api::tray::{unsupported_tray, TrayAction, TrayBackend, TrayControl};

pub struct MacTray;

impl TrayBackend for MacTray {
    fn supported(&self) -> bool {
        false
    }

    fn spawn(&self, _wake: Arc<dyn Fn() + Send + Sync>) -> (TrayControl, Receiver<TrayAction>) {
        unsupported_tray()
    }
}
