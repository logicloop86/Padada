//! 跨虚拟桌面贴图（macOS）：未接入，返回 Unsupported。

use crate::api::{Capability, PlatformError, WindowPinBackend};

pub struct MacWindowPin;

impl WindowPinBackend for MacWindowPin {
    fn supported(&self) -> bool {
        false
    }

    fn set_pinned(&self, _title: &str, _pinned: bool) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::WindowPin))
    }
}
