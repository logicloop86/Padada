//! Linux 音频设备枚举占位。
//!
//! 接入时按 ALSA 枚举 `snd_device_name_hint("pcm")` 并筛 `IOID == Input`，
//! 或直接读 `/proc/asound/cards` 的 `capture` 字段。接口已定，换实现即可。

use super::super::api::AudioBackend;

pub struct StubAudio;

impl AudioBackend for StubAudio {
    fn input_devices(&self) -> Vec<String> {
        Vec::new()
    }
}
