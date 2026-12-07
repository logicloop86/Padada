//! 录屏的接口契约（零 cfg）。
//!
//! 录制是长事务：start 返回一个可 stop 的句柄，句柄里持有平台进程/会话。

use std::path::PathBuf;

use super::PlatformError;

#[derive(Clone, Debug)]
pub struct RecordRequest {
    /// 最终输出路径（.mp4 或 .gif）。
    pub output: PathBuf,
    pub fps: u32,
    /// true = 录完转 GIF。
    pub gif: bool,
    /// 麦克风设备名；None = 不录麦克风。
    pub mic: Option<String>,
}

pub trait Recorder: Send {
    /// 停止录制并返回真正落盘的文件（GIF 转换失败时可能是临时 MP4）。
    fn stop(&mut self) -> Result<PathBuf, PlatformError>;
}

pub trait RecorderBackend: Send + Sync {
    fn supported(&self) -> bool;
    fn start(&self, req: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError>;
}
