//! 可移植实现层。
//!
//! 这里的每一份代码都**同时服务 Windows 与 macOS**，靠跨平台 crate
//! （`xcap` 采集屏幕与窗口、`arboard` 读写剪贴板）把系统差异消化掉。
//!
//! 纪律：能放这一层的，绝不放进 `win/` 或 `macos/`，否则就是重复代码。
//! 判断标准：这段逻辑在另一个系统上是否需要改一行？不需要 → 属于这里。

#[cfg(unix)]
mod clock;
mod clipboard;
pub(crate) mod clipboard_watch;
mod screen;
mod ocr_cloud;
mod translate;
pub(crate) mod update;
mod upload;
// 窗口枚举只在非 Windows 走 xcap：Windows 的 xcap 枚举不到 Chrome /
// 资源管理器 / 系统设置（见 `win/window.rs` 的说明），那一端改用原生实现。
#[cfg(not(windows))]
mod window;

#[cfg(unix)]
pub use clock::unix_local_now;
pub use clipboard::PortableClipboard;
pub use screen::PortableScreen;
pub(crate) use screen::GrabbedFrame;
pub use ocr_cloud::{recognize as recognize_cloud_ocr, CloudOcrRequest};
pub use translate::PortableTranslate;
pub use upload::PortableUpload;
#[cfg(not(windows))]
pub use window::PortableWindow;
