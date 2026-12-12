//! Windows Graphics Capture session and Media Foundation writer lifetime.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::audio;
use super::capture::Capture;
use super::mix::Mix;
use anyhow::{anyhow, Context, Result};

use super::video::{MediaFoundation, VideoWriter};
use crate::api::{Capability, PlatformError, RecordRequest, Recorder};

pub(super) struct NativeRecorder {
    stop: Option<Sender<()>>,
    task: Option<JoinHandle<Result<PathBuf>>>,
    paused: Arc<AtomicBool>,
}

impl NativeRecorder {
    pub(super) fn start(request: RecordRequest) -> Result<Self, PlatformError> {
        let (stop, stop_rx) = mpsc::channel();
        let (ready, started) = mpsc::sync_channel(0);
        let paused = Arc::new(AtomicBool::new(false));
        let paused_worker = paused.clone();
        let task = thread::Builder::new()
            .name("padada-native-record".into())
            .spawn(move || {
                let result = run(request, &stop_rx, &ready, &paused_worker);
                if let Err(error) = &result {
                    let _ = ready.send(Err(start_error(error)));
                }
                result
            })
            .map_err(|error| PlatformError::Failed(error.into()))?;
        match started.recv() {
            Ok(Ok(())) => Ok(Self {
                stop: Some(stop),
                task: Some(task),
                paused,
            }),
            Ok(Err(error)) => {
                let _ = task.join();
                Err(error)
            }
            Err(error) => Err(PlatformError::Failed(error.into())),
        }
    }
}

impl Recorder for NativeRecorder {
    fn pause(&mut self) -> Result<(), PlatformError> {
        self.paused.store(true, Ordering::Release);
        Ok(())
    }

    fn resume(&mut self) -> Result<(), PlatformError> {
        self.paused.store(false, Ordering::Release);
        Ok(())
    }

    fn pause_supported(&self) -> bool {
        true
    }

    fn stop(&mut self) -> Result<PathBuf, PlatformError> {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        let task = self
            .task
            .take()
            .ok_or_else(|| PlatformError::Failed(anyhow!("recording already stopped")))?;
        task.join()
            .map_err(|_| PlatformError::Failed(anyhow!("recording worker panicked")))?
            .map_err(PlatformError::Failed)
    }
}

impl Drop for NativeRecorder {
    fn drop(&mut self) {
        if self.task.is_some() {
            let _ = self.stop();
        }
    }
}

fn start_error(error: &anyhow::Error) -> PlatformError {
    use windows::Win32::Foundation::E_ACCESSDENIED;
    let denied = error.chain().any(|source| {
        matches!(
            source.downcast_ref::<windows::core::Error>(),
            Some(error) if error.code() == E_ACCESSDENIED
        )
    });
    if denied {
        PlatformError::PermissionDenied {
            capability: Capability::Record,
            hint: "Windows Graphics Capture (E_ACCESSDENIED)".into(),
        }
    } else {
        PlatformError::Failed(anyhow!("{error:#}"))
    }
}

fn run(
    request: RecordRequest,
    stop: &mpsc::Receiver<()>,
    ready: &mpsc::SyncSender<Result<(), PlatformError>>,
    paused: &AtomicBool,
) -> Result<PathBuf> {
    let _media = MediaFoundation::startup().context("Media Foundation initialization")?;
    let fps = request.fps.clamp(1, 60);
    let interval = Duration::from_secs_f64(1.0 / f64::from(fps));
    let capture = Capture::open(request.region).context("start Windows Graphics Capture")?;
    let (width, height) = capture.size();
    let mut audio = if request.system_audio || request.mic.is_some() {
        Some(Mix::open(request.system_audio, request.mic.as_deref())?)
    } else {
        None
    };
    let output = PartialOutput::create(&request.output)?;
    let writer = VideoWriter::open(&output.0, width, height, fps, audio.as_ref().map(|a| a.rate()))?;
    ready.send(Ok(()))?;
    let mut previous = capture
        .wait_frame(Duration::from_secs(3))?
        .context("first capture frame unavailable")?;
    let mut origin = previous.timestamp;
    // 音频用「拿到第一帧时」的性能计数器做零点，不和采集帧的绝对时戳直接相减。
    let mut audio_zero = audio::now();
    if let Some(audio) = audio.as_mut() {
        audio.drain(&writer, audio_zero)?;
    }
    let mut time = Duration::ZERO;
    // 暂停期间只消费采集帧、不写样本；恢复后用绝对时间戳重新定基准。
    let mut resync = false;
    let mut pause_started: Option<Duration> = None;
    // 恢复后先丢弃约 5 个采集周期的音频，滤掉跨暂停边界的残留包。
    let mut audio_mute_frames = 0u32;
    while matches!(stop.try_recv(), Err(mpsc::TryRecvError::Empty)) {
        if paused.load(Ordering::Acquire) {
            if let Some(frame) = capture.wait_frame(interval)? {
                if pause_started.is_none() {
                    pause_started = Some(frame.timestamp);
                }
                previous = frame;
                resync = true;
            }
            continue;
        }
        // 刚恢复：重开音频端点（丢掉暂停期间设备里堆积的包），并把音频零点后移到恢复点。
        if let Some(start) = pause_started.take() {
            if let Some(audio) = audio.as_mut() {
                audio.restart()?;
                audio_mute_frames = 5;
            }
            if let Some(frame) = capture.wait_frame(interval)? {
                if let Some(zero) = audio_zero.as_mut() {
                    *zero += frame.timestamp.saturating_sub(start);
                }
                previous = frame;
                resync = true;
            }
        }
        if let Some(audio) = audio.as_mut() {
            if audio_mute_frames > 0 {
                audio.drop_pending()?;
                audio_mute_frames -= 1;
            } else {
                audio.drain(&writer, audio_zero)?;
            }
        }
        if let Some(frame) = capture.wait_frame(interval)? {
            let mut next = frame.timestamp.saturating_sub(origin);
            if resync {
                // origin 前移，使 next 落在 time + 一个帧间隔，不把暂停时长写进成片。
                origin = frame.timestamp.saturating_sub(time + interval);
                next = time + interval;
                resync = false;
            }
            if next.saturating_sub(time) >= interval.saturating_sub(Duration::from_millis(1)) {
                writer.write(&previous.bgra, time, next - time)?;
                time = next;
                previous = frame;
            }
        }
    }
    drop(capture);
    if let Some(audio) = audio.as_mut() {
        audio.drain(&writer, audio_zero)?;
    }
    // 用固定一帧收尾：不能再用墙钟，否则暂停时长会被补成冻结帧。
    let tail = interval;
    writer.write(&previous.bgra, time, tail)?;
    if let Some(audio) = audio.as_mut() {
        audio.pad_to(&writer, time + tail)?;
    }
    writer.finish()?;
    std::fs::rename(&output.0, &request.output)?;
    Ok(request.output)
}

struct PartialOutput(PathBuf);

impl PartialOutput {
    fn create(destination: &Path) -> Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        loop {
            let index = NEXT.fetch_add(1, Ordering::Relaxed);
            let filename = format!(".padada-record-{}-{index}.mp4", std::process::id());
            let path = destination.with_file_name(filename);
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(_) => return Ok(Self(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }
    }
}

impl Drop for PartialOutput {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
