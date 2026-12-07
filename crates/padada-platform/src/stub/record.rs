//! 录屏（Linux / 兜底）：未实现，返回 Unsupported。

use crate::api::{Capability, PlatformError, RecordRequest, Recorder, RecorderBackend};

pub struct StubRecorder;

impl RecorderBackend for StubRecorder {
    fn supported(&self) -> bool {
        false
    }

    fn start(&self, _req: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError> {
        Err(PlatformError::Unsupported(Capability::Record))
    }
}
