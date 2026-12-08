//! Encodes captured BGRA frames to H.264 MP4 through Media Foundation.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use windows::core::PCWSTR;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

pub(super) struct MediaFoundation;

impl MediaFoundation {
    pub(super) fn startup() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(error.into());
            }
        }
        Ok(Self)
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

pub(super) struct VideoWriter {
    sink: IMFSinkWriter,
    stream: u32,
    audio_stream: Option<u32>,
    width: u32,
    height: u32,
    audio_rate: u32,
}

impl VideoWriter {
    /// `audio_rate` adds an AAC track. `None` keeps the file silent.
    pub(super) fn open(
        path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        audio_rate: Option<u32>,
    ) -> Result<Self> {
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let sink = MFCreateSinkWriterFromURL(PCWSTR(path.as_ptr()), None, None)?;
            let output = video_type(width, height, fps)?;
            output.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            output.SetUINT32(
                &MF_MT_AVG_BITRATE,
                width
                    .saturating_mul(height)
                    .saturating_mul(fps)
                    .clamp(500_000, 45_000_000)
                    / 2,
            )?;
            let stream = sink.AddStream(&output)?;
            let input = video_type(width, height, fps)?;
            input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            input.SetUINT32(&MF_MT_DEFAULT_STRIDE, width)?;
            sink.SetInputMediaType(stream, &input, None)?;
            let audio_stream = match audio_rate {
                Some(rate) => {
                    let output = audio_output(rate)?;
                    let audio = sink.AddStream(&output)?;
                    let input = audio_input(rate)?;
                    sink.SetInputMediaType(audio, &input, None)?;
                    Some(audio)
                }
                None => None,
            };
            sink.BeginWriting()?;
            Ok(Self {
                sink,
                stream,
                audio_stream,
                width,
                height,
                audio_rate: audio_rate.unwrap_or(0),
            })
        }
    }

    pub(super) fn write(&self, bgra: &[u8], time: Duration, duration: Duration) -> Result<()> {
        let width = self.width as usize;
        let height = self.height as usize;
        ensure!(bgra.len() == width * height * 4, "invalid capture buffer");
        let size = u32::try_from(width * height * 3 / 2)?;
        unsafe {
            let buffer = MFCreateMemoryBuffer(size)?;
            let mut data = std::ptr::null_mut();
            buffer.Lock(&mut data, None, None)?;
            bgra_to_nv12(
                bgra,
                width,
                height,
                std::slice::from_raw_parts_mut(data, size as usize),
            );
            buffer.Unlock()?;
            buffer.SetCurrentLength(size)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(i64::try_from(time.as_nanos() / 100)?)?;
            sample.SetSampleDuration(i64::try_from(duration.as_nanos() / 100)?.max(1))?;
            self.sink.WriteSample(self.stream, &sample)?;
        }
        Ok(())
    }

    /// Interleaved stereo PCM. `time` is the first sample, on the same clock as video.
    pub(super) fn write_audio(&self, pcm: &[i16], time: Duration) -> Result<()> {
        let stream = self
            .audio_stream
            .context("audio was not requested")?;
        ensure!(pcm.len() % 2 == 0 && !pcm.is_empty(), "invalid stereo buffer");
        let frames = pcm.len() / 2;
        let duration = pcm_duration(frames, self.audio_rate);
        let bytes = pcm.len() * 2;
        unsafe {
            let buffer = MFCreateMemoryBuffer(u32::try_from(bytes)?)?;
            let mut data = std::ptr::null_mut();
            buffer.Lock(&mut data, None, None)?;
            std::ptr::copy_nonoverlapping(pcm.as_ptr().cast::<u8>(), data, bytes);
            buffer.Unlock()?;
            buffer.SetCurrentLength(u32::try_from(bytes)?)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(i64::try_from(time.as_nanos() / 100)?)?;
            sample.SetSampleDuration(i64::try_from(duration.as_nanos() / 100)?.max(1))?;
            self.sink.WriteSample(stream, &sample)?;
        }
        Ok(())
    }

    pub(super) fn finish(self) -> Result<()> {
        unsafe { self.sink.Finalize()? };
        Ok(())
    }
}

pub(super) fn pcm_duration(frames: usize, rate: u32) -> Duration {
    let rate = u64::from(rate.max(1));
    Duration::from_nanos(frames as u64 * 1_000_000_000 / rate)
}

unsafe fn video_type(width: u32, height: u32, fps: u32) -> Result<IMFMediaType> {
    let ty = MFCreateMediaType()?;
    ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    ty.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
    ty.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
    ty.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
    ty.SetUINT64(
        &MF_MT_FRAME_SIZE,
        (u64::from(width) << 32) | u64::from(height),
    )?;
    ty.SetUINT64(&MF_MT_FRAME_RATE, (u64::from(fps) << 32) | 1)?;
    ty.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)?;
    Ok(ty)
}

unsafe fn audio_output(rate: u32) -> Result<IMFMediaType> {
    let ty = MFCreateMediaType()?;
    ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
    ty.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
    ty.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
    ty.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
    ty.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
    ty.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 16_000)?;
    ty.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 1)?;
    ty.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
    ty.SetUINT32(&MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION, 0x29)?;
    ty.SetUINT32(&MF_MT_AUDIO_PREFER_WAVEFORMATEX, 1)?;
    Ok(ty)
}

unsafe fn audio_input(rate: u32) -> Result<IMFMediaType> {
    let ty = MFCreateMediaType()?;
    ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
    ty.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
    ty.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
    ty.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
    ty.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
    ty.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
    ty.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate.saturating_mul(4))?;
    ty.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
    ty.SetUINT32(&MF_MT_AUDIO_PREFER_WAVEFORMATEX, 1)?;
    Ok(ty)
}

fn bgra_to_nv12(source: &[u8], width: usize, height: usize, target: &mut [u8]) {
    let (luma, chroma) = target.split_at_mut(width * height);
    for y in (0..height).step_by(2) {
        for x in (0..width).step_by(2) {
            let mut red = 0;
            let mut green = 0;
            let mut blue = 0;
            for row in y..y + 2 {
                for col in x..x + 2 {
                    let i = (row * width + col) * 4;
                    let r = i32::from(source[i + 2]);
                    let g = i32::from(source[i + 1]);
                    let b = i32::from(source[i]);
                    luma[row * width + col] = ((47 * r + 157 * g + 16 * b + 128) / 256 + 16) as u8;
                    red += r;
                    green += g;
                    blue += b;
                }
            }
            let i = y / 2 * width + x;
            chroma[i] = ((-26 * red - 87 * green + 112 * blue + 131_584) / 1024) as u8;
            chroma[i + 1] = ((112 * red - 102 * green - 10 * blue + 131_584) / 1024) as u8;
        }
    }
}

#[test]
#[ignore = "requires the Windows Media Foundation H.264 encoder"]
fn native_writer_produces_h264_mp4() -> Result<()> {
    let path = std::env::temp_dir().join(format!("padada-encode-probe-{}.mp4", std::process::id()));
    let _media = MediaFoundation::startup()?;
    let writer = VideoWriter::open(&path, 320, 240, 25, None)?;
    let frame = [185, 56, 17, 255].repeat(320 * 240);
    for index in 0..25 {
        writer.write(
            &frame,
            Duration::from_millis(index * 40),
            Duration::from_millis(40),
        )?;
    }
    writer.finish()?;
    let bytes = std::fs::read(&path)?;
    std::fs::remove_file(path)?;
    ensure!(
        bytes.windows(4).any(|chunk| chunk == b"avc1")
            && bytes.windows(4).any(|chunk| chunk == b"moov")
            && bytes.windows(4).any(|chunk| chunk == b"mdat"),
        "invalid H.264 MP4"
    );
    Ok(())
}

#[test]
#[ignore = "requires the Windows Media Foundation AAC encoder"]
fn native_writer_produces_aac_audio() -> Result<()> {
    let path = std::env::temp_dir().join(format!("padada-audio-probe-{}.mp4", std::process::id()));
    let _media = MediaFoundation::startup()?;
    let writer = VideoWriter::open(&path, 320, 240, 25, Some(48_000))?;
    let frame = [185, 56, 17, 255].repeat(320 * 240);
    for index in 0..25 {
        writer.write(
            &frame,
            Duration::from_millis(index * 40),
            Duration::from_millis(40),
        )?;
    }
    let mut tone = Vec::with_capacity(48_000 * 2);
    for index in 0..48_000 {
        let sample = ((index as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 12000.0)
            .round() as i16;
        tone.push(sample);
        tone.push(sample);
    }
    for (index, chunk) in tone.chunks(960 * 2).enumerate() {
        writer.write_audio(chunk, Duration::from_millis(index as u64 * 20))?;
    }
    writer.finish()?;
    let bytes = std::fs::read(&path)?;
    std::fs::remove_file(path)?;
    ensure!(
        bytes.windows(4).any(|chunk| chunk == b"avc1")
            && bytes.windows(4).any(|chunk| chunk == b"mp4a")
            && bytes.windows(4).any(|chunk| chunk == b"moov"),
        "invalid H.264/AAC MP4"
    );
    Ok(())
}
