//! WASAPI loopback of the default render endpoint.
//!
//! The capture thread asks the engine for 16-bit stereo. When that shared-mode
//! conversion is refused, the mix format is decoded in `convert`. The result is
//! always interleaved stereo PCM at 44100 or 48000 Hz, which is what the AAC
//! writer accepts.

use super::convert::{decode_frame, resample, SampleKind, SourceFormat};

use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{anyhow, ensure, Context, Result};
use windows::core::GUID;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    WAVE_FORMAT_PCM,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

const WAVE_FORMAT_IEEE_FLOAT: u32 = 3;
const WAVE_FORMAT_EXTENSIBLE: u32 = 0xFFFE;
const PCM_SUBTYPE: GUID = GUID::from_u128(0x0000_0001_0000_0010_8000_00aa_0038_9b71);
const FLOAT_SUBTYPE: GUID = GUID::from_u128(0x0000_0003_0000_0010_8000_00aa_0038_9b71);
const BUFFER_100NS: i64 = 2_000_000;

pub(super) struct Packet {
    /// Interleaved stereo samples at [`Loopback::rate`].
    pub pcm: Vec<i16>,
    /// QPC time of the first sample. `None` when the engine did not stamp it.
    pub time: Option<Duration>,
}

pub(super) struct Loopback {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    source: SourceFormat,
    output_rate: u32,
    phase: f64,
}

impl Loopback {
    pub(super) fn open() -> Result<Self> {
        unsafe {
            ensure_com()?;
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .context("audio device enumerator")?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .context("default render endpoint")?;
            open_endpoint(&device, true).context("system audio loopback")
        }
    }

    /// `name` 为空时用系统默认录音设备。名字来自设置页的 winmm 列表，可能被截成 31 个字符。
    pub(super) fn open_microphone(name: Option<&str>) -> Result<Self> {
        unsafe {
            ensure_com()?;
            let device = super::device::capture_device(name)?;
            open_endpoint(&device, false).context("microphone")
        }
    }

    pub(super) fn rate(&self) -> u32 {
        self.output_rate
    }

    pub(super) fn pull(&mut self) -> Result<Option<Packet>> {
        let queued = unsafe { self.capture.GetNextPacketSize()? };
        if queued == 0 {
            return Ok(None);
        }
        let mut data = std::ptr::null_mut();
        let mut frames = 0u32;
        let mut flags = 0u32;
        let mut qpc = 0u64;
        unsafe {
            self.capture
                .GetBuffer(&mut data, &mut frames, &mut flags, None, Some(&mut qpc))?;
        }
        let packet = if flags & 2 != 0 || data.is_null() || frames == 0 {
            Packet {
                pcm: self.silence(frames as usize),
                time: qpc_time(qpc),
            }
        } else {
            let bytes = frames as usize * self.source.block as usize;
            let raw = unsafe { std::slice::from_raw_parts(data, bytes) };
            Packet {
                pcm: self.convert(raw, frames as usize),
                time: qpc_time(qpc),
            }
        };
        unsafe { self.capture.ReleaseBuffer(frames)? };
        Ok(Some(packet))
    }

    fn silence(&mut self, frames: usize) -> Vec<i16> {
        let decoded = vec![(0.0f32, 0.0f32); frames];
        resample(&decoded, self.source.rate, self.output_rate, &mut self.phase)
    }

    fn convert(&mut self, raw: &[u8], frames: usize) -> Vec<i16> {
        let mut decoded = Vec::with_capacity(frames);
        for index in 0..frames {
            decoded.push(decode_frame(raw, index, &self.source));
        }
        resample(
            &decoded,
            self.source.rate,
            self.output_rate,
            &mut self.phase,
        )
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

fn ensure_com() -> Result<()> {
    // 录制线程上 Media Foundation 也会初始化 COM。这里再调一次只是把引用
    // 计数加上，失败才说明套间模型冲突。不在 Drop 里配对释放。
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
        .ok()
        .context("initialize COM for audio")
}

fn stream_flags(loopback: bool) -> u32 {
    let mut flags =
        AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    if loopback {
        flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
    }
    flags
}

unsafe fn open_endpoint(device: &IMMDevice, loopback: bool) -> Result<Loopback> {
    let flags = stream_flags(loopback);
    match open_converted(device, flags) {
        Ok(endpoint) => Ok(endpoint),
        Err(converted) => open_mix(device, flags)
            .with_context(|| format!("16-bit stereo capture ({converted:#}); mix format")),
    }
}

unsafe fn open_converted(device: &IMMDevice, flags: u32) -> Result<Loopback> {
    let client = activate(device)?;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: 48_000,
        nAvgBytesPerSec: 48_000 * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    client
        .Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            flags,
            BUFFER_100NS,
            0,
            &format,
            None,
        )
        .context("16-bit stereo capture")?;
    finish(
        client,
        SourceFormat {
            kind: SampleKind::Pcm16,
            channels: 2,
            rate: 48_000,
            block: 4,
        },
    )
}

unsafe fn open_mix(device: &IMMDevice, flags: u32) -> Result<Loopback> {
    let client = activate(device)?;
    let mix = client.GetMixFormat().context("mix format")?;
    let described = describe(mix);
    let started = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER_100NS, 0, mix, None);
    CoTaskMemFree(Some(mix.cast()));
    started.context("capture in mix format")?;
    finish(client, described?)
}

unsafe fn activate(device: &IMMDevice) -> Result<IAudioClient> {
    device
        .Activate(CLSCTX_ALL, None)
        .context("activate audio client")
}

unsafe fn finish(client: IAudioClient, source: SourceFormat) -> Result<Loopback> {
    ensure!(source.channels >= 1 && source.rate >= 8_000 && source.block >= 2);
    let capture: IAudioCaptureClient = client.GetService().context("capture client")?;
    client.Start().context("start audio capture")?;
    let output_rate = if source.rate == 44_100 || source.rate == 48_000 {
        source.rate
    } else {
        48_000
    };
    Ok(Loopback {
        client,
        capture,
        source,
        output_rate,
        phase: 0.0,
    })
}

unsafe fn describe(format: *const WAVEFORMATEX) -> Result<SourceFormat> {
    ensure!(!format.is_null(), "mix format missing");
    let head = std::ptr::read_unaligned(format);
    let channels = head.nChannels;
    let rate = head.nSamplesPerSec;
    let block = head.nBlockAlign;
    ensure!(channels >= 1 && rate >= 8_000 && block >= 2, "invalid mix format");
    let tag = head.wFormatTag;
    let bits = head.wBitsPerSample;
    let extra = head.cbSize;
    let kind = match u32::from(tag) {
        WAVE_FORMAT_PCM if bits == 16 => SampleKind::Pcm16,
        WAVE_FORMAT_IEEE_FLOAT if bits == 32 => SampleKind::Float32,
        WAVE_FORMAT_EXTENSIBLE => {
            ensure!(extra >= 22, "truncated extensible format");
            let ext = std::ptr::read_unaligned(format.cast::<WAVEFORMATEXTENSIBLE>());
            let subtype = ext.SubFormat;
            if subtype == PCM_SUBTYPE && bits == 16 {
                SampleKind::Pcm16
            } else if subtype == FLOAT_SUBTYPE && bits == 32 {
                SampleKind::Float32
            } else {
                return Err(anyhow!("unsupported mix subtype"));
            }
        }
        _ => return Err(anyhow!("unsupported mix format tag {tag}")),
    };
    Ok(SourceFormat {
        kind,
        channels,
        rate,
        block,
    })
}

pub(super) fn now() -> Option<Duration> {
    let mut counter = 0i64;
    unsafe {
        if QueryPerformanceCounter(&mut counter).is_err() || counter <= 0 {
            return None;
        }
    }
    qpc_time(counter as u64)
}

fn qpc_time(counter: u64) -> Option<Duration> {
    if counter == 0 {
        return None;
    }
    let nanos = counter as u128 * 1_000_000_000 / frequency() as u128;
    Some(Duration::from_nanos(nanos.min(u128::from(u64::MAX)) as u64))
}

fn frequency() -> i64 {
    static FREQ: OnceLock<i64> = OnceLock::new();
    *FREQ.get_or_init(|| {
        let mut freq = 0i64;
        unsafe {
            if QueryPerformanceFrequency(&mut freq).is_err() || freq <= 0 {
                freq = 10_000_000;
            }
        }
        freq
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "opens the default Windows playback device"]
    fn loopback_open_survives_a_short_pull() -> Result<()> {
        let mut loopback = Loopback::open()?;
        ensure!(loopback.rate() == 44_100 || loopback.rate() == 48_000);
        let start = std::time::Instant::now();
        let mut samples = 0usize;
        while start.elapsed() < Duration::from_millis(250) {
            if let Some(packet) = loopback.pull()? {
                ensure!(packet.pcm.len() % 2 == 0, "loopback packet is not stereo");
                samples += packet.pcm.len();
            } else {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        ensure!(samples > 0, "loopback produced no samples");
        Ok(())
    }

    #[test]
    #[ignore = "opens the default Windows microphone"]
    fn microphone_open_survives_a_short_pull() -> Result<()> {
        let mut mic = Loopback::open_microphone(None)?;
        ensure!(mic.rate() == 44_100 || mic.rate() == 48_000);
        let start = std::time::Instant::now();
        let mut samples = 0usize;
        while start.elapsed() < Duration::from_millis(250) {
            if let Some(packet) = mic.pull()? {
                ensure!(packet.pcm.len() % 2 == 0, "microphone packet is not stereo");
                samples += packet.pcm.len();
            } else {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        ensure!(samples > 0, "microphone produced no samples");
        Ok(())
    }
}
