//! 兜底实现：Linux 及任何未列出的平台。
//!
//! # 为什么这是「预留接口」而不是「空壳」
//!
//! 屏幕采集、窗口枚举、剪贴板都走 `portable/`，而 `xcap` 与 `arboard`
//! 本身支持 Linux，所以这三项在 Linux 上**开箱即用**。真正缺的只有三项：
//!
//! | 能力 | Linux 后续实现 | 备注 |
//! |---|---|---|
//! | 目录约定 | `$XDG_DATA_HOME` → 退 `~/.local/share/padada` | 下面已按 XDG 规则写好 |
//! | 全局按键 | 读 `/dev/input/event*` 或 X11 `XGrabKey` | Wayland 无全局钩子，只能降级 |
//! | 开机自启 | `~/.config/autostart/padada.desktop` | 写 Desktop Entry 即可 |
//!
//! 也就是说，接入 Linux 只需要新建 `linux/` 目录、写这三个 trait 实现，
//! **装配点改一行**，`api/`、`portable/`、`storage/`、`app/`、`ui/` 全部零改动。

mod audio;
mod clock;
mod fonts;
mod permission;
mod ocr;
mod pointer;
mod record;
pub(crate) mod record_frame;
mod shell;
pub(crate) mod update;
mod window_pin;
mod pin_drag;
mod tray;

pub use audio::StubAudio;
pub use clock::StubClock;
pub use fonts::StubFonts;
pub use permission::StubPermission;
pub use ocr::StubOcr;
pub use pointer::StubPointer;
pub use record::StubRecorder;
pub use shell::StubShell;
pub use window_pin::StubWindowPin;
pub use pin_drag::StubDrag;
pub use tray::StubTray;

use crate::api::hotkey::closed_hotkey_service;
use crate::api::{
    AutoStartBackend, Capability, HotkeyBackend, HotkeyService, PathsBackend, PlatformError,
};

/// 兜底目录后端：按 XDG 规范取数据目录，直接可用于 Linux。
pub struct StubPaths;

impl PathsBackend for StubPaths {
    fn data_dir(&self) -> std::path::PathBuf {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            return std::path::PathBuf::from(xdg).join("padada");
        }
        home().join(".local").join("share").join("padada")
    }

    fn save_dir(&self) -> std::path::PathBuf {
        let pics = home().join("Pictures").join("padada");
        if std::fs::create_dir_all(&pics).is_ok() {
            return pics;
        }
        self.data_dir()
    }
}

/// 兜底全局按键后端：不支持，通道立即关闭。
pub struct StubHotkey;

impl HotkeyBackend for StubHotkey {
    fn supported(&self) -> bool {
        false
    }

    fn spawn(
        &self,
        _bindings: &std::collections::BTreeMap<String, String>,
        _wake: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> HotkeyService {
        closed_hotkey_service()
    }
}

/// 兜底开机自启后端：不支持。
pub struct StubAutoStart;

impl AutoStartBackend for StubAutoStart {
    fn supported(&self) -> bool {
        false
    }

    fn set_enabled(&self, _enabled: bool) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::AutoStart))
    }
}

fn home() -> std::path::PathBuf {
    std::env::var("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
}
