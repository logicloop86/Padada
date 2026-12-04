//! ccWin 平台层。
//!
//! 所有操作系统相关能力集中在这里，界面层只面对纯 Rust 接口。

pub mod clipboard;
pub mod hotkey;
pub mod screen;
pub mod storage;
pub mod windows;

pub use screen::{capture_virtual_screen, monitors, MonitorInfo, Snapshot};
pub use windows::{list_top_windows, WindowInfo};