//! Windows Graphics Capture and native MP4 recording.

mod capture;
mod native;
mod video;

use crate::api::{Capability, PlatformError, RecordRequest, Recorder, RecorderBackend};

pub struct WinRecorder;

impl RecorderBackend for WinRecorder {
    fn supported(&self) -> bool {
        true
    }

    fn start(&self, req: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError> {
        if req.system_audio || req.mic.is_some() {
            return Err(PlatformError::Unsupported(Capability::Record));
        }
        native::NativeRecorder::start(req.clone())
            .map(|recorder| Box::new(recorder) as Box<dyn Recorder>)
    }
}
