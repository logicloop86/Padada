//! 录屏的接口契约（零 cfg）。
//!
//! 录制是长事务：start 返回一个可 stop 的句柄，句柄里持有平台进程/会话。

use std::path::{Path, PathBuf};

use super::PlatformError;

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
    /// 最终输出路径（.mp4 或 .gif）。
    pub output: PathBuf,
    pub fps: u32,
    /// true = 录完转 GIF。
    pub gif: bool,
    /// 采集系统播放的音频。
    pub system_audio: bool,
    /// 麦克风设备名；None = 不录麦克风。
    pub mic: Option<String>,
    /// 只录这块区域；None = 整屏。
    pub region: Option<RecordRegion>,
    /// 用户在设置里手动选择的 ffmpeg 路径；None = 自动查找。
    pub ffmpeg: Option<PathBuf>,
}

pub trait Recorder: Send {
    /// 停止录制并返回真正落盘的文件（GIF 转换失败时可能是临时 MP4）。
    fn stop(&mut self) -> Result<PathBuf, PlatformError>;
}

pub trait RecorderBackend: Send + Sync {
    fn supported(&self) -> bool;
    fn system_audio_supported(&self) -> bool {
        false
    }
    fn gif_supported(&self) -> bool {
        false
    }
    fn microphone_supported(&self) -> bool {
        false
    }
    fn start(&self, req: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError>;

    /// 当前请求是否仍需旧录制后端。
    fn needs_ffmpeg(&self, _request: &RecordRequest) -> bool {
        false
    }

    /// 解析 ffmpeg 可执行文件：显式路径 → 环境变量 → 程序目录 → PATH。
    /// 非 Windows 平台默认没有 ffmpeg 录屏实现，返回 None。
    fn locate_ffmpeg(&self, _explicit: Option<&Path>) -> Option<PathBuf> {
        None
    }

    /// 把已录制的 MP4 转成 GIF（手动保存时用户选 .gif）。
    fn convert_to_gif(
        &self,
        _input: &Path,
        _output: &Path,
        _ffmpeg: Option<&Path>,
    ) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(crate::api::Capability::Record))
    }
}
