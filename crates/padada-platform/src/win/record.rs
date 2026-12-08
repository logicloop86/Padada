//! Windows Graphics Capture and native MP4 recording.

mod audio;
mod capture;
mod convert;
mod device;
mod mix;
mod native;
mod video;

use crate::api::{PlatformError, RecordRequest, Recorder, RecorderBackend};

pub struct WinRecorder;

impl RecorderBackend for WinRecorder {
    fn supported(&self) -> bool {
        true
    }

    fn system_audio_supported(&self) -> bool {
        true
    }

    fn microphone_supported(&self) -> bool {
        true
    }

    fn start(&self, req: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError> {
        native::NativeRecorder::start(req.clone())
            .map(|recorder| Box::new(recorder) as Box<dyn Recorder>)
    }
}
