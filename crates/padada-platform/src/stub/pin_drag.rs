//! 贴图拖出（Linux / 兜底）：未实现，返回 Unsupported。

use image::RgbaImage;

use crate::api::{Capability, DragBackend, PlatformError};

pub struct StubDrag;

impl DragBackend for StubDrag {
    fn supported(&self) -> bool {
        false
    }

    fn drag_out(&self, _title: &str, _image: &RgbaImage) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::DragOut))
    }
}
