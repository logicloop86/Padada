//! Windows 平台特异实现。
//!
//! 只放真正和系统强绑定、且无法用跨平台 crate 表达的能力：目录约定、
//! 全局按键、开机自启。
//!
//! 屏幕采集与剪贴板在 Windows 与 macOS 上逻辑一致，统一放在 `portable/` 共用，
//! **此处不重复实现**。
//!
//! 顶层窗口枚举是例外：xcap 在 Windows 上拿不到 Chrome / 资源管理器 / 系统设置
//! 这类窗口，只能用 `EnumWindows` 原生实现（见 `window.rs`）。macOS 仍走
//! `portable::window`，两条实现由 `assembly::window_backend` 选，上层看不到。

mod audio;
mod autostart;
mod clipboard_watch;
mod clock;
mod d3d;
pub(crate) mod desktop_icons;
mod elevation;
mod fonts;
mod hotkey;
pub(crate) mod hotkey_helper;
mod input;
mod ocr;
mod paths;
mod permission;
mod pointer;
mod record;
pub(crate) mod record_frame;
mod screen;
mod shell;
pub(crate) mod update;
mod window;
mod window_pin;
mod pin_drag;
mod tray;

pub use audio::WinAudio;
pub use autostart::WinAutoStart;
pub use clipboard_watch::spawn as spawn_clipboard_watch;
pub use clock::WinClock;
pub use elevation::WinElevation;
pub use fonts::WinFonts;
pub use hotkey::WinHotkey;
pub use input::WinInput;
pub use paths::WinPaths;
pub use ocr::WinOcr;
pub use permission::WinPermission;
pub use pointer::WinPointer;
pub use record::WinRecorder;
pub use screen::WinScreen;
pub use shell::WinShell;
pub use window::WinWindow;
pub use window_pin::WinWindowPin;
pub use pin_drag::WinDrag;
pub use tray::WinTray;

pub mod theme;
