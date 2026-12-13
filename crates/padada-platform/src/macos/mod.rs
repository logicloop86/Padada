//! macOS 平台特异实现。
//!
//! 与 Windows 一样，这里只放真正平台强绑定的三项：目录约定、全局按键、
//! 开机自启。屏幕采集 / 窗口枚举 / 剪贴板走 `portable/`，共用同一份代码。
//!
//! 当前状态：
//! - 目录约定：已实现（`~/Library/Application Support/padada`）
//! - 屏幕采集 / 窗口枚举 / 剪贴板：走 `portable/`，开箱可用，
//!   但屏幕采集需要用户在「系统设置 → 隐私与安全性 → 屏幕录制」授权
//! - 全局按键：占位（待接 `CGEventTap`）
//! - 开机自启：占位（待接 LaunchAgent）
//! - 系统授权状态：已实现（辅助功能 / 屏幕录制 / 麦克风）

mod audio;
mod autostart;
mod clock;
mod fonts;
mod hotkey;
mod ocr;
mod paths;
mod permission;
mod pointer;
mod record;
pub(crate) mod record_frame;
mod shell;
pub(crate) mod update;
mod window_pin;
mod pin_drag;
mod tray;

pub use audio::MacAudio;
pub use autostart::MacAutoStart;
pub use clock::MacClock;
pub use fonts::MacFonts;
pub use hotkey::MacHotkey;
pub use paths::MacPaths;
pub use ocr::MacOcr;
pub use permission::MacPermission;
pub use pointer::MacPointer;
pub use record::MacRecorder;
pub use shell::MacShell;
pub use window_pin::MacWindowPin;
pub use pin_drag::MacDrag;
pub use tray::MacTray;
