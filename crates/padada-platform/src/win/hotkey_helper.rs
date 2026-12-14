//! 提权热键辅助进程（Windows）。
//!
//! # 为什么拆出独立进程
//!
//! - 双击 Ctrl 依赖 `WH_KEYBOARD_LL` / `RegisterHotKey`，只有提权进程才能在前台
//!   是任务管理器等提权窗口时收到按键（UIPI 会掐掉低完整性进程的输入观察）。
//! - 但主界面**不能**提权：Windows 的 TSF/IMM 输入法无法注入高完整性窗口，
//!   结果是中文输入法完全失效，只能输入英文和数字。
//!
//! 所以启动时用 `runas` 拉起同 exe 的隐藏辅助进程（参数 `--padada-hotkey-helper=...`），
//! 它只做热键监听，通过命名管道与主进程通信；主界面保持普通权限 → 中文输入法正常。
//! 主进程退出 / 崩溃后管道断开，辅助进程随管道 EOF 自动退出。

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use padada_core::shortcut::Action;
use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PeekNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_WAIT,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::api::{HotkeyControl, HotkeyError, HotkeyEvent, HotkeyService};

/// 辅助进程识别参数：`--padada-hotkey-helper=\\.\pipe\padada-hotkey-helper-<pid>`。
pub const HELPER_ARG_PREFIX: &str = "--padada-hotkey-helper=";

/// 单帧长度上限，避免管道数据损坏时分配过大内存。
const MAX_FRAME: usize = 1 << 20;

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum ToHelper {
    Update { bindings: BTreeMap<String, String> },
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum FromHelper {
    Hotkey { action: String, countdown: bool },
    ModTap { bits: u8 },
    Error { action_id: String, trigger: String },
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn invalid_handle(h: HANDLE) -> bool {
    h.is_null() || h == INVALID_HANDLE_VALUE
}

fn write_frame(writer: &mut impl Write, value: &impl Serialize) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    if bytes.is_empty() || bytes.len() > MAX_FRAME {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    writer.write_all(&(bytes.len() as u32).to_le_bytes())?;
    writer.write_all(&bytes)
}

/// 管道上还要等多少字节才够本次读取。
///
/// Windows 上同一管道句柄的同步 `ReadFile` 一旦挂起，就会连同句柄的写入一起卡住；
/// 所以运行时读取一律先 `PeekNamedPipe` 等够字节再读，绝不留下挂起的同步读。
fn wait_readable(handle: HANDLE, need: usize) -> std::io::Result<()> {
    loop {
        let mut available = 0u32;
        let ok = unsafe {
            PeekNamedPipe(
                handle,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut available,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        if available as usize >= need {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

fn read_exact_pipe(handle: HANDLE, buf: &mut [u8]) -> std::io::Result<()> {
    let mut filled = 0;
    while filled < buf.len() {
        wait_readable(handle, buf.len() - filled)?;
        let mut got = 0u32;
        let ok = unsafe {
            ReadFile(
                handle,
                buf[filled..].as_mut_ptr() as *mut _,
                (buf.len() - filled) as u32,
                &mut got,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        if got == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        filled += got as usize;
    }
    Ok(())
}

fn read_frame_pipe<T: for<'de> Deserialize<'de>>(handle: HANDLE) -> std::io::Result<T> {
    let mut len = [0u8; 4];
    read_exact_pipe(handle, &mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len == 0 || len > MAX_FRAME {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid frame length",
        ));
    }
    let mut buf = vec![0u8; len];
    read_exact_pipe(handle, &mut buf)?;
    serde_json::from_slice(&buf)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
fn read_frame<T: for<'de> Deserialize<'de>>(reader: &mut impl std::io::Read) -> std::io::Result<T> {
    let mut len = [0u8; 4];
    reader.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len == 0 || len > MAX_FRAME {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid frame length",
        ));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    serde_json::from_slice(&buf)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// 启动阶段创建好的服务端管道，等事件循环首帧再交给热键服务。
struct Prepared {
    handle: usize,
}

static PREPARED: Mutex<Option<Prepared>> = Mutex::new(None);

fn create_server_pipe(pipe_name: &str) -> Option<HANDLE> {
    let pipe_w = wide(pipe_name);
    let handle = unsafe {
        CreateNamedPipeW(
            pipe_w.as_ptr(),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            1,
            4096,
            4096,
            0,
            std::ptr::null(),
        )
    };
    (!invalid_handle(handle)).then_some(handle)
}

/// 启动提权热键辅助进程。返回 true 表示辅助进程已拉起（后续 spawn 走管道）。
pub fn prepare(allow_elevate: bool) -> bool {
    if !allow_elevate || !crate::assembly::elevation_supported() || crate::assembly::is_elevated() {
        return false;
    }
    let pipe_name = format!(r"\\.\pipe\padada-hotkey-helper-{}", std::process::id());
    let Some(handle) = create_server_pipe(&pipe_name) else {
        return false;
    };

    let Ok(exe) = std::env::current_exe() else {
        unsafe { CloseHandle(handle) };
        return false;
    };
    let exe_w: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
    let verb_w = wide("runas");
    let params_w = wide(&format!("{HELPER_ARG_PREFIX}{pipe_name}"));
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb_w.as_ptr(),
            exe_w.as_ptr(),
            params_w.as_ptr(),
            std::ptr::null(),
            SW_HIDE,
        )
    } as usize;
    if rc <= 32 {
        // 用户取消 UAC 或启动失败：退回主进程内热键。
        unsafe { CloseHandle(handle) };
        return false;
    }

    *PREPARED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Prepared {
        handle: handle as usize,
    });
    true
}

/// 若辅助进程已拉起，返回走命名管道的热键服务；否则返回 None（走本进程监听）。
pub(super) fn take_service(
    bindings: &BTreeMap<String, String>,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> Option<HotkeyService> {
    let prepared = PREPARED.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    // 句柄所有权转交给 OwnedHandle（File），失败路径自动关闭，不会泄漏。
    let file = File::from(unsafe { OwnedHandle::from_raw_handle(prepared.handle as RawHandle) });
    let mut write_file = file.try_clone().ok()?;

    let (events_tx, events) = channel::<HotkeyEvent>();
    let (mod_taps_tx, mod_taps) = channel::<u8>();
    let (errors_tx, errors) = channel::<HotkeyError>();
    let (updates_tx, updates) = channel::<BTreeMap<String, String>>();
    let (connected_tx, connected_rx) = channel::<()>();

    std::thread::Builder::new()
        .name("padada-hotkey-pipe".into())
        .spawn(move || {
            let raw = file.as_raw_handle() as HANDLE;
            let connected = unsafe { ConnectNamedPipe(raw, std::ptr::null_mut()) };
            if connected == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
                return;
            }
            if connected_tx.send(()).is_err() {
                return;
            }
            loop {
                match read_frame_pipe::<FromHelper>(raw) {
                    Ok(FromHelper::Hotkey { action, countdown }) => {
                        if let Some(action) = Action::ALL.iter().copied().find(|a| a.id() == action)
                        {
                            let _ = events_tx.send(HotkeyEvent { action, countdown });
                            wake();
                        }
                    }
                    Ok(FromHelper::ModTap { bits }) => {
                        let _ = mod_taps_tx.send(bits);
                        wake();
                    }
                    Ok(FromHelper::Error { action_id, trigger }) => {
                        let _ = errors_tx.send(HotkeyError { action_id, trigger });
                        wake();
                    }
                    Err(_) => break,
                }
            }
        })
        .ok()?;

    std::thread::Builder::new()
        .name("padada-hotkey-send".into())
        .spawn(move || {
            if connected_rx.recv().is_err() {
                return;
            }
            for bindings in updates {
                if write_frame(&mut write_file, &ToHelper::Update { bindings }).is_err() {
                    break;
                }
            }
        })
        .ok()?;

    let control = HotkeyControl::new(updates_tx);
    control.update(bindings);
    Some(HotkeyService {
        control,
        events,
        mod_taps,
        errors,
    })
}

/// 当前进程是辅助进程时运行热键监听并返回 true；普通主进程返回 false。
pub fn run_if_requested() -> bool {
    let Some(pipe_name) = std::env::args_os().skip(1).find_map(|arg| {
        arg.to_str()
            .and_then(|s| s.strip_prefix(HELPER_ARG_PREFIX))
            .map(str::to_owned)
    }) else {
        return false;
    };
    run_helper(&pipe_name);
    true
}

fn connect_client(pipe_name: &str) -> Option<File> {
    let name_w = wide(pipe_name);
    for _ in 0..600 {
        let handle = unsafe {
            CreateFileW(
                name_w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if !invalid_handle(handle) {
            return Some(File::from(unsafe {
                OwnedHandle::from_raw_handle(handle as RawHandle)
            }));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

fn run_helper(pipe_name: &str) {
    // 主进程在启动辅助进程前已建好管道；给足 UAC 确认与调度时间。
    let Some(reader) = connect_client(pipe_name) else {
        return;
    };
    let reader_raw = reader.as_raw_handle() as HANDLE;
    let Ok(writer) = reader.try_clone() else {
        return;
    };
    let writer = Arc::new(Mutex::new(writer));

    // 第一条消息必须是绑定表：拿到之后才开始监听。
    let bindings = match read_frame_pipe::<ToHelper>(reader_raw) {
        Ok(ToHelper::Update { bindings }) => bindings,
        Err(_) => return,
    };
    let HotkeyService {
        control,
        events,
        mod_taps,
        errors,
    } = super::hotkey::spawn_local(&bindings, Arc::new(|| {}));

    forward(events, writer.clone(), |ev| {
        Some(FromHelper::Hotkey {
            action: ev.action.id().to_owned(),
            countdown: ev.countdown,
        })
    });
    forward(mod_taps, writer.clone(), |bits| {
        Some(FromHelper::ModTap { bits })
    });
    forward(errors, writer, |err| {
        Some(FromHelper::Error {
            action_id: err.action_id,
            trigger: err.trigger,
        })
    });

    // 继续接收主进程的绑定更新；管道断开（主进程退出）时结束，进程随之退出。
    loop {
        match read_frame_pipe::<ToHelper>(reader_raw) {
            Ok(ToHelper::Update { bindings }) => control.update(&bindings),
            Err(_) => break,
        }
    }
}

fn forward<T, F>(rx: Receiver<T>, writer: Arc<Mutex<File>>, map: F)
where
    T: Send + 'static,
    F: Fn(T) -> Option<FromHelper> + Send + 'static,
{
    std::thread::spawn(move || {
        while let Ok(item) = rx.recv() {
            let Some(msg) = map(item) else {
                continue;
            };
            let Ok(mut w) = writer.lock() else {
                break;
            };
            let res = write_frame(&mut *w, &msg);
            if let Err(e) = res {
                if std::env::var_os("PADADA_DEBUG_HOTKEY").is_some() {
                    eprintln!("hotkey helper pipe write failed: {e}");
                }
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn update_frame_round_trips() {
        let mut bindings = BTreeMap::new();
        bindings.insert("capture".to_owned(), "double:meta".to_owned());
        let mut buf = Vec::new();
        write_frame(
            &mut buf,
            &ToHelper::Update {
                bindings: bindings.clone(),
            },
        )
        .unwrap();
        let decoded: ToHelper = read_frame(&mut Cursor::new(buf)).unwrap();
        assert_eq!(decoded, ToHelper::Update { bindings });
    }

    #[test]
    fn helper_event_frames_round_trip() {
        let mut buf = Vec::new();
        write_frame(
            &mut buf,
            &FromHelper::Hotkey {
                action: "capture".to_owned(),
                countdown: true,
            },
        )
        .unwrap();
        write_frame(&mut buf, &FromHelper::ModTap { bits: 4 }).unwrap();
        write_frame(
            &mut buf,
            &FromHelper::Error {
                action_id: "ocr".to_owned(),
                trigger: "ctrl+shift+1".to_owned(),
            },
        )
        .unwrap();
        let mut cursor = Cursor::new(buf);
        assert_eq!(
            read_frame::<FromHelper>(&mut cursor).unwrap(),
            FromHelper::Hotkey {
                action: "capture".to_owned(),
                countdown: true,
            }
        );
        assert_eq!(
            read_frame::<FromHelper>(&mut cursor).unwrap(),
            FromHelper::ModTap { bits: 4 }
        );
        assert_eq!(
            read_frame::<FromHelper>(&mut cursor).unwrap(),
            FromHelper::Error {
                action_id: "ocr".to_owned(),
                trigger: "ctrl+shift+1".to_owned(),
            }
        );
    }

    #[test]
    fn service_round_trips_over_named_pipe() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let pipe_name = format!(
            r"\\.\pipe\padada-hotkey-helper-test-{}-{nanos}",
            std::process::id()
        );
        let handle = create_server_pipe(&pipe_name).expect("create named pipe");
        *PREPARED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Prepared {
            handle: handle as usize,
        });
        let mut bindings = BTreeMap::new();
        bindings.insert("capture".to_owned(), "double:meta".to_owned());
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let service = take_service(&bindings, wake).expect("prepared pipe service");

        let expected = bindings.clone();
        let name = pipe_name.clone();
        let client = std::thread::spawn(move || {
            let reader = connect_client(&name).expect("connect client");
            let raw = reader.as_raw_handle() as HANDLE;
            let update = read_frame_pipe::<ToHelper>(raw).expect("initial update");
            let mut writer = reader.try_clone().expect("clone client handle");
            write_frame(
                &mut writer,
                &FromHelper::Hotkey {
                    action: "capture".to_owned(),
                    countdown: true,
                },
            )
            .expect("write hotkey frame");
            (update, reader)
        });
        let (update, _client_guard) = client.join().expect("client thread");
        assert_eq!(update, ToHelper::Update { bindings: expected });
        let event = service
            .events
            .recv_timeout(Duration::from_secs(3))
            .expect("hotkey event forwarded through pipe");
        assert_eq!(event.action, Action::Capture);
        assert!(event.countdown);
    }

    #[test]
    fn oversize_frame_is_rejected() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&((MAX_FRAME + 1) as u32).to_le_bytes());
        assert!(read_frame::<FromHelper>(&mut Cursor::new(buf)).is_err());
    }
}
