//! 开机自启（macOS 实现）—— 接口已就位，实现待接入。
//!
//! # 后续实现路径
//!
//! macOS 用 LaunchAgent：写一个 plist 到
//! `~/Library/LaunchAgents/com.padada.app.plist`，内容含 `ProgramArguments`
//! 指向可执行文件、`RunAtLoad = true`，然后 `launchctl bootstrap gui/$UID <plist>`
//! 使其立即生效，关闭时 `launchctl bootout` 并删除 plist。
//!
//! 注意：真正发布形态是 `.app` bundle，plist 应指向 bundle 内的可执行文件；
//! 开发期直接跑 `target/debug/padada` 时指向该二进制即可，路径需用
//! `std::env::current_exe()` 取，不要硬编码。
//!
//! 当前返回「不支持」，UI 只会把这一项置灰。

use crate::api::{AutoStartBackend, Capability, PlatformError};

/// macOS 开机自启后端（占位）。
pub struct MacAutoStart;

impl AutoStartBackend for MacAutoStart {
    fn supported(&self) -> bool {
        false
    }

    fn set_enabled(&self, _enabled: bool) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::AutoStart))
    }
}
