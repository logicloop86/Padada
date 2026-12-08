//! Windows Graphics Capture session and Media Foundation writer lifetime.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::audio::{self, Loopback};
use super::capture::Capture;
use anyhow::{anyhow, Context, Result};

use super::video::{pcm_duration, MediaFoundation, VideoWriter};
use crate::api::{Capability, PlatformError, RecordRequest, Recorder};

pub(super) struct NativeRecorder {
    stop: Option<Sender<()>>,
    task: Option<JoinHandle<Result<PathBuf>>>,
}

impl NativeRecorder {
    pub(super) fn start(request: RecordRequest) -> Result<Self, PlatformError> {
        let (stop, stop_rx) = mpsc::channel();
        let (ready, started) = mpsc::sync_channel(0);
        let task = thread::Builder::new()
            .name("padada-native-record".into())
            .spawn(move || {
                let result = run(request, &stop_rx, &ready);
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
) -> Result<PathBuf> {
    let _media = MediaFoundation::startup().context("Media Foundation initialization")?;
    let fps = request.fps.clamp(1, 60);
    let interval = Duration::from_secs_f64(1.0 / f64::from(fps));
    let capture = Capture::open(request.region).context("start Windows Graphics Capture")?;
    let (width, height) = capture.size();
    let mut audio = if request.system_audio {
        Some(AudioOut::open()?)
    } else {
        None
    };
    let output = PartialOutput::create(&request.output)?;
    let writer = VideoWriter::open(&output.0, width, height, fps, audio.as_ref().map(|a| a.rate))?;
    ready.send(Ok(()))?;
    let started = Instant::now();
    let mut previous = capture
        .wait_frame(Duration::from_secs(3))?
        .context("first capture frame unavailable")?;
    let origin = previous.timestamp;
    // 音频用「拿到第一帧时」的性能计数器做零点，不和采集帧的绝对时戳直接相减。
    let audio_zero = audio::now();
    drain_audio(&mut audio, &writer, audio_zero)?;
    let mut time = Duration::ZERO;
    while matches!(stop.try_recv(), Err(mpsc::TryRecvError::Empty)) {
        drain_audio(&mut audio, &writer, audio_zero)?;
        if let Some(frame) = capture.wait_frame(interval)? {
            let next = frame.timestamp.saturating_sub(origin);
            if next.saturating_sub(time) >= interval.saturating_sub(Duration::from_millis(1)) {
                writer.write(&previous.bgra, time, next - time)?;
                time = next;
                previous = frame;
            }
        }
    }
    drop(capture);
    drain_audio(&mut audio, &writer, audio_zero)?;
    let tail = started.elapsed().saturating_sub(time).max(interval);
    writer.write(&previous.bgra, time, tail)?;
    pad_audio(&mut audio, &writer, time + tail)?;
    writer.finish()?;
    std::fs::rename(&output.0, &request.output)?;
    Ok(request.output)
}

struct AudioOut {
    loopback: Loopback,
    cursor: Duration,
    rate: u32,
}

impl AudioOut {
    fn open() -> Result<Self> {
        let loopback = Loopback::open().context("start system audio loopback")?;
        let rate = loopback.rate();
        Ok(Self {
            loopback,
            cursor: Duration::ZERO,
            rate,
        })
    }
}

fn drain_audio(
    audio: &mut Option<AudioOut>,
    writer: &VideoWriter,
    audio_zero: Option<Duration>,
) -> Result<()> {
    let Some(audio) = audio else {
        return Ok(());
    };
    while let Some(packet) = audio.loopback.pull()? {
        let stamped = match (audio_zero, packet.time) {
            (Some(zero), Some(absolute)) if absolute >= zero => absolute - zero,
            (Some(_), Some(_)) => continue,
            _ => audio.cursor,
        };
        write_pcm(audio, writer, stamped, &packet.pcm)?;
    }
    Ok(())
}

fn pad_audio(audio: &mut Option<AudioOut>, writer: &VideoWriter, end: Duration) -> Result<()> {
    let Some(audio) = audio else {
        return Ok(());
    };
    let chunk = (audio.rate / 50).max(1) as usize;
    let step = pcm_duration(chunk, audio.rate);
    while audio.cursor + step <= end {
        let silence = vec![0i16; chunk * 2];
        write_pcm(audio, writer, audio.cursor, &silence)?;
    }
    Ok(())
}

fn write_pcm(audio: &mut AudioOut, writer: &VideoWriter, time: Duration, pcm: &[i16]) -> Result<()> {
    if pcm.is_empty() {
        return Ok(());
    }
    let mut time = time.max(audio.cursor);
    let step = pcm_duration((audio.rate / 50).max(1) as usize, audio.rate);
    while time > audio.cursor + step {
        let silence = vec![0i16; (audio.rate / 50).max(1) as usize * 2];
        writer.write_audio(&silence, audio.cursor)?;
        audio.cursor += pcm_duration(silence.len() / 2, audio.rate);
        time = time.max(audio.cursor);
    }
    writer.write_audio(pcm, audio.cursor)?;
    audio.cursor += pcm_duration(pcm.len() / 2, audio.rate);
    Ok(())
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
