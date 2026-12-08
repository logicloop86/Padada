//! Windows Graphics Capture and native MP4 recording.

mod audio;
mod capture;
mod convert;
mod native;
mod video;

use crate::api::{Capability, PlatformError, RecordRequest, Recorder, RecorderBackend};

pub struct WinRecorder;

impl RecorderBackend for WinRecorder {
    fn supported(&self) -> bool {
        true
    }

    fn system_audio_supported(&self) -> bool {
        true
    }

    fn start(&self, req: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError> {
        // 麦克风和双路混音还没接。系统声音单独走 WASAPI 回环。
        if req.mic.is_some() {
            return Err(PlatformError::Unsupported(Capability::Record));
        }
        native::NativeRecorder::start(req.clone())
            .map(|recorder| Box::new(recorder) as Box<dyn Recorder>)
    }
}
