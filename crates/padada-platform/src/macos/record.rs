//! ScreenCaptureKit display capture and native MPEG-4 recording.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use anyhow::{anyhow, ensure, Context, Result};
use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::runtime::{AnyClass, ProtocolObject};
use objc2::{define_class, AnyThread, DefinedClass};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGMainDisplayID;
use objc2_core_media::CMTime;
use objc2_foundation::{NSArray, NSError, NSObject, NSObjectProtocol, NSString, NSURL};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCRecordingOutput, SCRecordingOutputConfiguration,
    SCRecordingOutputDelegate, SCShareableContent, SCStream, SCStreamConfiguration,
};

use super::permission::{request_microphone, request_screen_capture};
use crate::api::{
    Capability, PlatformError, RecordRegion, RecordRequest, Recorder, RecorderBackend,
};

const CALLBACK_TIMEOUT: Duration = Duration::from_secs(5);

pub struct MacRecorder;

impl RecorderBackend for MacRecorder {
    fn supported(&self) -> bool {
        AnyClass::get(c"SCRecordingOutput").is_some()
    }

    fn system_audio_supported(&self) -> bool {
        self.supported()
    }

    /// macOS 15 的 SCRecordingOutput 会把 stream 配置里的麦克风一起写进 MP4。
    fn microphone_supported(&self) -> bool {
        self.supported()
    }

    fn start(&self, request: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError> {
        if !self.supported() {
            return Err(PlatformError::Unsupported(Capability::Record));
        }
        if request.mic.is_some() && !request_microphone() {
            return Err(PlatformError::PermissionDenied {
                capability: Capability::Record,
                hint: "麦克风".into(),
            });
        }
        if !request_screen_capture() {
            return Err(PlatformError::PermissionDenied {
                capability: Capability::Record,
                hint: "ScreenCaptureKit".into(),
            });
        }

        let request = request.clone();
        let (command, commands) = mpsc::channel();
        let events = command.clone();
        let (ready, started) = mpsc::sync_channel(1);
        let task = thread::Builder::new()
            .name("padada-mac-record".into())
            .spawn(move || autoreleasepool(|_| run(request, events, &commands, &ready)))?;
        match started.recv() {
            Ok(()) => Ok(Box::new(Session {
                command,
                task: Some(task),
            })),
            Err(_) => {
                join(task)?;
                Err(anyhow!("recording ended before it started").into())
            }
        }
    }
}

struct Session {
    command: Sender<Event>,
    task: Option<JoinHandle<Result<PathBuf>>>,
}

impl Recorder for Session {
    fn stop(&mut self) -> Result<PathBuf, PlatformError> {
        let task = self.task.take().context("recording already stopped")?;
        let _ = self.command.send(Event::Stop);
        Ok(join(task)?)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.task.is_some() {
            let _ = self.stop();
        }
    }
}

fn join(task: JoinHandle<Result<PathBuf>>) -> Result<PathBuf> {
    task.join()
        .map_err(|_| anyhow!("recording worker panicked"))?
}

enum Event {
    Started,
    Stop,
    Finished,
    Failed(String),
}

define_class!(
    #[unsafe(super(NSObject))]
    #[ivars = Sender<Event>]
    struct RecordingDelegate;

    unsafe impl NSObjectProtocol for RecordingDelegate {}

    unsafe impl SCRecordingOutputDelegate for RecordingDelegate {
        #[unsafe(method(recordingOutputDidStartRecording:))]
        fn started(&self, _output: &SCRecordingOutput) {
            let _ = self.ivars().send(Event::Started);
        }

        #[unsafe(method(recordingOutputDidFinishRecording:))]
        fn finished(&self, _output: &SCRecordingOutput) {
            let _ = self.ivars().send(Event::Finished);
        }

        #[unsafe(method(recordingOutput:didFailWithError:))]
        fn failed(&self, _output: &SCRecordingOutput, error: &NSError) {
            let _ = self.ivars().send(Event::Failed(error.to_string()));
        }
    }
);

fn run(
    request: RecordRequest,
    events: Sender<Event>,
    commands: &Receiver<Event>,
    ready: &mpsc::SyncSender<()>,
) -> Result<PathBuf> {
    let (filter, config) = capture_configuration(&request)?;
    let directory = request
        .output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    let partial = tempfile::Builder::new()
        .prefix(".padada-record-")
        .tempdir_in(directory)?;
    let path = partial.path().join("recording.mp4");
    let url = NSURL::from_file_path(&path).context("invalid recording output path")?;

    let delegate = RecordingDelegate::alloc().set_ivars(events.clone());
    let delegate: objc2::rc::Retained<RecordingDelegate> =
        unsafe { objc2::msg_send![super(delegate), init] };
    let recording = unsafe {
        let config = SCRecordingOutputConfiguration::new();
        config.setOutputURL(&url);
        SCRecordingOutput::initWithConfiguration_delegate(
            SCRecordingOutput::alloc(),
            &config,
            ProtocolObject::from_ref(&*delegate),
        )
    };
    let stream = unsafe {
        let stream = SCStream::initWithFilter_configuration_delegate(
            SCStream::alloc(),
            &filter,
            &config,
            None,
        );
        stream
            .addRecordingOutput_error(&recording)
            .map_err(|error| anyhow!("{error}"))?;
        let completion = RcBlock::new(move |error: *mut NSError| {
            if let Some(error) = error_from_callback(error) {
                let _ = events.send(Event::Failed(error));
            }
        });
        stream.startCaptureWithCompletionHandler(Some(&completion));
        stream
    };

    let result = record_until_stopped(commands, ready, &stream);
    if result.is_err() {
        unsafe { stream.stopCaptureWithCompletionHandler(None) };
    }
    result?;
    ensure!(
        std::fs::metadata(&path)?.len() > 0,
        "recording output is empty"
    );
    if let Err(error) = publish(&path, &request.output) {
        let _ = partial.keep();
        return Err(error)
            .with_context(|| format!("finalized recording kept at {}", path.display()));
    }
    Ok(request.output)
}

fn publish(from: &Path, to: &Path) -> Result<()> {
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // The destination may have been created by another program during capture.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

fn record_until_stopped(
    commands: &Receiver<Event>,
    ready: &mpsc::SyncSender<()>,
    stream: &SCStream,
) -> Result<()> {
    match commands
        .recv_timeout(CALLBACK_TIMEOUT)
        .context("starting screen recording")?
    {
        Event::Started => ready.send(())?,
        Event::Failed(error) => return Err(anyhow!("{error}")),
        _ => return Err(anyhow!("recording ended before it started")),
    }
    match commands.recv().context("recording session disconnected")? {
        Event::Stop => {}
        Event::Finished => return Ok(()),
        Event::Failed(error) => return Err(anyhow!("{error}")),
        _ => return Err(anyhow!("recording ended before it was stopped")),
    }
    let (stopped, stop_result) = mpsc::sync_channel(1);
    let completion = RcBlock::new(move |error: *mut NSError| {
        let _ = stopped.try_send(error_from_callback(error));
    });
    unsafe { stream.stopCaptureWithCompletionHandler(Some(&completion)) };
    if let Some(error) = stop_result
        .recv_timeout(CALLBACK_TIMEOUT)
        .context("stopping screen capture")?
    {
        return Err(anyhow!("{error}"));
    }
    match commands
        .recv_timeout(CALLBACK_TIMEOUT)
        .context("finalizing the MP4 file")?
    {
        Event::Finished => Ok(()),
        Event::Failed(error) => Err(anyhow!("{error}")),
        _ => Err(anyhow!("recording did not finish")),
    }
}

fn capture_configuration(
    request: &RecordRequest,
) -> Result<(
    objc2::rc::Retained<SCContentFilter>,
    objc2::rc::Retained<SCStreamConfiguration>,
)> {
    let (content, result) = mpsc::sync_channel(1);
    let callback = RcBlock::new(move |value: *mut SCShareableContent, error: *mut NSError| {
        let result = match error_from_callback(error) {
            Some(error) => Err(error),
            None => unsafe { objc2::rc::Retained::retain(value) }
                .ok_or_else(|| "ScreenCaptureKit returned no displays".to_owned()),
        };
        let _ = content.try_send(result);
    });
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&callback) };
    let content = result
        .recv_timeout(CALLBACK_TIMEOUT)
        .context("listing capture displays")?
        .map_err(|error| anyhow!("{error}"))?;
    let displays = unsafe { content.displays() };
    let display = match request.region {
        Some(region) => {
            let scale = f64::from(region.pixels_per_point);
            ensure!(scale.is_finite() && scale > 0.0, "invalid recording scale");
            // Use the selection interior, which still identifies the display when rounding
            // places the top-left corner at a fractional display boundary.
            let x = (f64::from(region.x) + f64::from(region.width) / 2.0) / scale;
            let y = (f64::from(region.y) + f64::from(region.height) / 2.0) / scale;
            displays.iter().find(|display| {
                let frame = unsafe { display.frame() };
                x >= frame.origin.x
                    && x < frame.origin.x + frame.size.width
                    && y >= frame.origin.y
                    && y < frame.origin.y + frame.size.height
            })
        }
        None => {
            let main = CGMainDisplayID();
            displays
                .iter()
                .find(|display| unsafe { display.displayID() } == main)
        }
    }
    .context("recording display unavailable")?;
    let pid = std::process::id() as i32;
    let excluded = unsafe { content.applications() }
        .iter()
        .filter(|app| unsafe { app.processID() } == pid)
        .collect::<Vec<_>>();
    let filter = unsafe {
        SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::from_retained_slice(&excluded),
            &NSArray::new(),
        )
    };
    let config = unsafe { SCStreamConfiguration::new() };
    configure_region(&config, &display, &filter, request.region)?;
    unsafe {
        config.setMinimumFrameInterval(CMTime::new(1, request.fps.clamp(1, 60) as i32));
        config.setShowsCursor(true);
        config.setCapturesAudio(request.system_audio);
        config.setExcludesCurrentProcessAudio(true);
        // 麦克风单独开关；SCK 会把系统声与麦克风混进同一条音轨。
        config.setCaptureMicrophone(request.mic.is_some());
        // 设置里存的是设备显示名（CoreAudio 的名称），SCK 只认 AVCaptureDevice
        // 的 uniqueID，这里做一次映射；`Some("")` 表示系统默认，不设即可。
        if let Some(name) = request.mic.as_deref().filter(|name| !name.is_empty()) {
            if let Some(id) = mic_device_id(name) {
                let id = NSString::from_str(&id);
                config.setMicrophoneCaptureDeviceID(Some(&id));
            }
        }
    }
    Ok((filter, config))
}

/// 系统里的录音设备：`(uniqueID, 显示名)`。AVFoundation 的类可能不存在（老系统），
/// 拿不到就返回空表，调用方退回系统默认麦克风。
fn capture_devices() -> Vec<(String, String)> {
    let Some(class) = AnyClass::get(c"AVCaptureDevice") else {
        return Vec::new();
    };
    autoreleasepool(|_| {
        let media = NSString::from_str("soun");
        let devices: *mut NSArray<NSObject> =
            unsafe { objc2::msg_send![class, devicesWithMediaType: &*media] };
        let Some(devices) = (unsafe { devices.as_ref() }) else {
            return Vec::new();
        };
        devices
            .iter()
            .filter_map(|device| {
                let id: *mut NSString = unsafe { objc2::msg_send![&*device, uniqueID] };
                let name: *mut NSString = unsafe { objc2::msg_send![&*device, localizedName] };
                let id = unsafe { id.as_ref() }?.to_string();
                let name = unsafe { name.as_ref() }?.to_string();
                (!id.is_empty()).then_some((id, name))
            })
            .collect()
    })
}

/// 把设置里的设备名映射成 uniqueID。先精确匹配，再忽略大小写，最后按包含关系
/// 兜底 —— CoreAudio 与 AVFoundation 对同一支麦克风的叫法偶尔差一个后缀
/// （如 "MacBook Pro 麦克风" vs "MacBook Pro Microphone"）。
fn pick_device<'a>(devices: &'a [(String, String)], wanted: &str) -> Option<&'a str> {
    let wanted = wanted.trim();
    if wanted.is_empty() {
        return None;
    }
    let exact = devices.iter().find(|(_, name)| name == wanted);
    let lower = wanted.to_lowercase();
    let loose = exact.or_else(|| {
        devices
            .iter()
            .find(|(_, name)| name.to_lowercase() == lower)
            .or_else(|| {
                devices.iter().find(|(_, name)| {
                    let name = name.to_lowercase();
                    name.contains(&lower) || lower.contains(&name)
                })
            })
    });
    loose.map(|(id, _)| id.as_str())
}

fn mic_device_id(name: &str) -> Option<String> {
    pick_device(&capture_devices(), name).map(str::to_owned)
}

fn configure_region(
    config: &SCStreamConfiguration,
    display: &SCDisplay,
    filter: &SCContentFilter,
    region: Option<RecordRegion>,
) -> Result<()> {
    let frame = unsafe { display.frame() };
    let (rect, scale) = match region {
        Some(region) => {
            let scale = f64::from(region.pixels_per_point);
            let x = (f64::from(region.x) / scale - frame.origin.x).max(0.0);
            let y = (f64::from(region.y) / scale - frame.origin.y).max(0.0);
            let width = (f64::from(region.width) / scale).min(frame.size.width - x);
            let height = (f64::from(region.height) / scale).min(frame.size.height - y);
            (
                CGRect::new(CGPoint::new(x, y), CGSize::new(width, height)),
                scale,
            )
        }
        None => (
            CGRect::new(CGPoint::ZERO, frame.size),
            f64::from(unsafe { filter.pointPixelScale() }),
        ),
    };
    // H.264 requires even dimensions. Crop those same dimensions in the source to avoid scaling.
    let width = (rect.size.width * scale + 1e-6).floor() as usize & !1;
    let height = (rect.size.height * scale + 1e-6).floor() as usize & !1;
    ensure!(
        width >= 2 && height >= 2,
        "recording selection is outside the display"
    );
    unsafe {
        config.setSourceRect(CGRect::new(
            rect.origin,
            CGSize::new(width as f64 / scale, height as f64 / scale),
        ));
        config.setWidth(width);
        config.setHeight(height);
    }
    Ok(())
}

fn error_from_callback(error: *mut NSError) -> Option<String> {
    // ScreenCaptureKit supplies an NSError valid for the duration of each callback.
    unsafe { error.as_ref() }.map(ToString::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 设备名映射优先精确再模糊() {
        let devices = vec![
            ("A1".to_owned(), "MacBook Pro Microphone".to_owned()),
            ("B2".to_owned(), "外接 USB 麦克风".to_owned()),
        ];
        assert_eq!(pick_device(&devices, "外接 USB 麦克风"), Some("B2"));
        assert_eq!(
            pick_device(&devices, "macbook pro microphone"),
            Some("A1")
        );
        // CoreAudio 与 AVFoundation 的叫法可能不同，按包含关系兜底
        assert_eq!(pick_device(&devices, "USB 麦克风"), Some("B2"));
        assert_eq!(pick_device(&devices, "不存在的设备"), None);
        // 空串表示「系统默认」，不能误匹配到某一支具体设备
        assert_eq!(pick_device(&devices, ""), None);
    }

    #[test]
    fn finalized_recording_cannot_overwrite_an_existing_file() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let pending = dir.path().join("pending.mp4");
        let existing = dir.path().join("existing.mp4");
        std::fs::write(&pending, b"new")?;
        std::fs::write(&existing, b"old")?;

        assert!(publish(&pending, &existing).is_err());
        assert_eq!(std::fs::read(&existing)?, b"old");
        assert_eq!(std::fs::read(&pending)?, b"new");
        Ok(())
    }
}
