//! 录屏的接口契约（零 cfg）。
//!
//! 录制是长事务：start 返回一个可 stop 的句柄，句柄里持有平台会话。

use std::path::PathBuf;

use super::{Capability, PlatformError};

/// 录制区域。原点是虚拟桌面逻辑坐标乘以当前截图的倍率，尺寸是截图像素。
#[derive(Clone, Copy, Debug)]
pub struct RecordRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// 截图像素与桌面逻辑点的比值，用于需要逻辑坐标的采集接口。
    pub pixels_per_point: f32,
}

#[derive(Clone, Debug)]
pub struct RecordRequest {
    /// 最终输出路径（.mp4）。
    pub output: PathBuf,
    pub fps: u32,
    /// 采集系统播放的音频。
    pub system_audio: bool,
    /// 麦克风设备名。`None` = 不录。`Some("")` = 系统默认录音设备。
    pub mic: Option<String>,
    /// 只录这块区域；None = 整屏。
    pub region: Option<RecordRegion>,
}

pub trait Recorder: Send {
    /// 停止录制并返回已落盘的 MP4。
    fn stop(&mut self) -> Result<PathBuf, PlatformError>;

    /// 暂停写样本；恢复后时间戳连续，成片不含暂停段。
    fn pause(&mut self) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::Record))
    }

    fn resume(&mut self) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::Record))
    }

    /// 当前后端是否真的支持暂停/继续。
    fn pause_supported(&self) -> bool {
        false
    }
}

pub trait RecorderBackend: Send + Sync {
    fn supported(&self) -> bool;
    fn system_audio_supported(&self) -> bool {
        false
    }
    fn microphone_supported(&self) -> bool {
        false
    }
    fn start(&self, req: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError>;
}
