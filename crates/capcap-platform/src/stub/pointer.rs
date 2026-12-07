//! 指针所在显示器（兜底实现）。
//!
//! 未实现平台一律回退到主屏——框选窗口铺满主屏是**功能可用**的下限，
//! 不是错误。Linux 接入时在此补 `XQueryPointer`（X11）即可，其余层零改动。

use crate::api::{MonitorInfo, PointerBackend};

pub struct StubPointer;

impl PointerBackend for StubPointer {
    fn pointer_monitor(&self, monitors: &[MonitorInfo]) -> Option<MonitorInfo> {
        monitors.iter().find(|m| m.primary).cloned()
    }
}
