//! Linux 预留：托盘图标以后补，现在按不支持降级。

use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::api::tray::{unsupported_tray, TrayAction, TrayBackend, TrayControl};

pub struct StubTray;

impl TrayBackend for StubTray {
    fn supported(&self) -> bool {
        false
    }

    fn spawn(&self, _wake: Arc<dyn Fn() + Send + Sync>) -> (TrayControl, Receiver<TrayAction>) {
        unsupported_tray()
    }
}
