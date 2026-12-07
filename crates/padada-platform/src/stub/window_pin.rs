//! 跨虚拟桌面贴图（Linux / 兜底）：未实现，返回 Unsupported。

use crate::api::{Capability, PlatformError, WindowPinBackend};

pub struct StubWindowPin;

impl WindowPinBackend for StubWindowPin {
    fn supported(&self) -> bool {
        false
    }

    fn set_pinned(&self, _title: &str, _pinned: bool) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::WindowPin))
    }
}
