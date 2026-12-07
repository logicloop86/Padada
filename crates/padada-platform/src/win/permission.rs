//! 系统授权状态（Windows 实现）。
//!
//! Windows 上没有「屏幕录制」「辅助功能」这两个授权概念：抓屏走 BitBlt/PrintWindow，
//! 全局按键走 `GetAsyncKeyState`，都是进程直接可用。因此固定返回 `Unsupported`，
//! 由 UI 显示「不适用」，而不是谎报「未授权」让用户去找一个不存在的开关。
//!
//! 麦克风在 Windows 上属于「应用功能 → 麦克风」隐私设置，需要 `winrt` 才能查，
//! 目前录屏尚未实现，一并返回 `Unsupported`；接录屏时在这里补。

use crate::api::{Capability, PermissionBackend, PermissionKind, PermissionState, PlatformError};

pub struct WinPermission;

impl PermissionBackend for WinPermission {
    fn state(&self, _kind: PermissionKind) -> PermissionState {
        PermissionState::Unsupported
    }

    fn open_settings(&self, _kind: PermissionKind) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::Permission))
    }
}
