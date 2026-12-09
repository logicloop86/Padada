//! Windows 平台特异实现。
//!
//! 只放真正和系统强绑定、且无法用跨平台 crate 表达的能力：目录约定、
//! 全局按键、开机自启。
//!
//! 屏幕采集 / 窗口枚举 / 剪贴板在 Windows 与 macOS 上逻辑一致，统一放在
//! `portable/` 共用，**此处不重复实现**。

mod audio;
mod autostart;
mod clock;
mod fonts;
mod hotkey;
mod input;
mod ocr;
mod paths;
mod permission;
mod pointer;
mod record;
mod shell;
mod window_pin;
mod pin_drag;
mod tray;

pub use audio::WinAudio;
pub use autostart::WinAutoStart;
pub use clock::WinClock;
pub use fonts::WinFonts;
pub use hotkey::WinHotkey;
pub use input::WinInput;
pub use paths::WinPaths;
pub use ocr::WinOcr;
pub use permission::WinPermission;
pub use pointer::WinPointer;
pub use record::WinRecorder;
pub use shell::WinShell;
pub use window_pin::WinWindowPin;
pub use pin_drag::WinDrag;
pub use tray::WinTray;
