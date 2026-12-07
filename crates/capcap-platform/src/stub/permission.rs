//! 系统授权状态（Linux 预留位）。
//!
//! Linux 的抓屏走 PipeWire/Portal，是否需要授权取决于桌面环境与发行版，
//! 接入时在这里查询 `org.freedesktop.portal.ScreenCast`；当前返回 `Unsupported`。

use crate::api::{Capability, PermissionBackend, PermissionKind, PermissionState, PlatformError};

pub struct StubPermission;

impl PermissionBackend for StubPermission {
    fn state(&self, _kind: PermissionKind) -> PermissionState {
        PermissionState::Unsupported
    }

    fn open_settings(&self, _kind: PermissionKind) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::Permission))
    }
}
