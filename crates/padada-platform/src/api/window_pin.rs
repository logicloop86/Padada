//! 跨虚拟桌面贴图的接口契约（零 cfg）。
//!
//! 平台能力：让一个顶层窗口出现在所有虚拟桌面上。Windows 11 用未公开的
//! VirtualDesktopPinnedApps；Windows 10 / 其他平台返回 Unsupported。

use super::PlatformError;

pub trait WindowPinBackend: Send + Sync {
    fn supported(&self) -> bool;
    /// 按窗口标题找到顶层窗口，设置/取消「在所有桌面显示」。
    fn set_pinned(&self, title: &str, pinned: bool) -> Result<(), PlatformError>;

    /// 设置整窗不透明度（WS_EX_LAYERED + LWA_ALPHA）。
    fn set_alpha(&self, _title: &str, _alpha: f32) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(super::Capability::WindowPin))
    }
}
