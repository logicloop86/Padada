//! 单实例守卫：同一台机器上只允许一个 padada 在跑。
//!
//! 为什么需要：padada 是「隐藏窗口常驻 + 全局热键 + 剪贴板监听」的形态，
//! 多开会出现两份热键监听抢同一个按键、两份剪贴板轮询重复写历史、
//! 托盘出现两个图标；而且用户点一次图标就该出现**同一扇**设置窗，
//! 而不是每点一次多出一扇。
//!
//! 实现：数据目录里放一个 `.lock` 文件并加**排他锁**。
//! - 锁由操作系统持有，进程崩了会自动释放（不会像 pid 文件那样留死锁）；
//! - 第二个实例拿不到锁 → 立即安静退出（返回 `false`），
//!   并把已有实例的设置窗叫到前台。
//!
//! 平台差异只体现在「怎么把已有窗口叫到前台」，锁本身两个平台同一份代码。

use std::fs::{File, OpenOptions};

/// 锁文件名：跟着产品名走（padada.lock）。
pub fn lock_file_name() -> String {
    format!("{}.lock", padada_core::brand::NAME)
}

/// 「叫主实例露脸」的请求文件名。
pub fn show_request_file_name() -> String {
    format!("{}.show.req", padada_core::brand::NAME)
}
use std::io::Write;
use std::path::Path;

/// 拿到锁 = 本进程是唯一实例。
pub struct Guard {
    /// 持有不放：文件一关锁就没了，所以必须跟着进程活到结束。
    /// Windows 上文件锁只是排障注记，主守卫是下面那个命名互斥体。
    _file: Option<File>,
    /// Windows 命名互斥体：内核对象，不受文件 ACL / 杀软占用影响。
    #[cfg(windows)]
    _mutex: Option<std::os::windows::io::OwnedHandle>,
}

/// 尝试成为唯一实例。`Ok(Some(guard))` 表示可以继续启动；
/// `Ok(None)` 表示已经有实例在跑（调用方应当直接退出）。
pub fn acquire(lock_path: &Path) -> std::io::Result<Option<Guard>> {
    #[cfg(windows)]
    {
        // 互斥体优先：文件锁可能因为 ACL、只读目录、杀软扫描拿不到（实测在受限
        // 令牌下 `OpenOptions::write` 直接报 Access Denied），而互斥体是内核对象。
        // 只靠文件锁会让“第二个实例拿不到锁 → 当成第一个 → 双开”，
        // 表现就是双击图标多开一扇设置窗、两份热键监听互相抢按键。
        match try_named_mutex(lock_path) {
            MutexState::Acquired(mutex) => {
                let file = acquire_file(lock_path).ok().flatten();
                // 文件锁在受限令牌/ACL 下可能拿不到，但命名互斥体已经证明
                // 本进程是唯一实例。pid 注记仍然要写：第二个实例靠它找到主窗口，
                // 写不进去就变成「双击没反应、窗口也不出来」。
                if file.is_none() {
                    write_pid(lock_path);
                }
                return Ok(Some(Guard {
                    _file: file,
                    _mutex: Some(mutex),
                }));
            }
            MutexState::Exists => return Ok(None),
            MutexState::Failed => {} // 极少见：退回到文件锁
        }
    }
    Ok(acquire_file(lock_path)?.map(|file| Guard {
        _file: Some(file),
        #[cfg(windows)]
        _mutex: None,
    }))
}

/// 文件锁：成功返回真实文件句柄（同时把 pid 写进文件，便于排障）。
fn acquire_file(lock_path: &Path) -> std::io::Result<Option<File>> {
    if let Some(dir) = lock_path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path)?;
    if !try_lock_exclusive(&file)? {
        return Ok(None);
    }
    // 记下 pid，便于人工排查「是谁占着」。
    // 注意：拿到锁之后**绝不**再把锁放掉——pid 注记写失败也只是注记失败，
    // 若在这里 `?` 返回，Guard 被丢、锁被释放，本进程会被当成第二个实例继续启动，
    // 表现为「再点一次应用又起了一个」。
    let _ = file.set_len(0);
    let _ = write!(file, "{}", std::process::id());
    let _ = file.flush();
    Ok(Some(file))
}

/// 只写 pid、不加锁。命名互斥体已经拿到时才调用。
#[cfg(windows)]
fn write_pid(lock_path: &Path) {
    if let Some(dir) = lock_path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(lock_path, std::process::id().to_string());
}

#[cfg(windows)]
enum MutexState {
    Acquired(std::os::windows::io::OwnedHandle),
    Exists,
    Failed,
}

/// 按锁文件路径派生互斥体名：生产用的是数据目录里的固定路径，
/// 单测用的是临时目录，两者互不干扰（测试时不会因为本机正开着 padada 而失败）。
#[cfg(windows)]
fn try_named_mutex(lock_path: &Path) -> MutexState {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = format!("Local\\padada-single-{:016x}\0", path_hash(lock_path))
        .encode_utf16()
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return MutexState::Failed;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(handle) };
        return MutexState::Exists;
    }
    MutexState::Acquired(unsafe { OwnedHandle::from_raw_handle(handle as _) })
}

/// FNV-1a：只要路径稳定，名字就稳定；不引第三方哈希。
fn path_hash(path: &Path) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in path.to_string_lossy().to_lowercase().bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// 叫醒已有实例。
///
/// 文件请求（`padada.show.req`）是主路径；再补一个命名事件：
/// 数据目录写不进去（只读、ACL、受限令牌）时，事件仍能把窗口叫出来。
/// 事件版「显示设置」请求：事件线程收到后置位，主线程消费。
/// 与文件请求并行存在——文件写不进去时，事件仍然有效。
static SHOW_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 取走一次「显示设置」事件请求。
pub fn take_show_pending() -> bool {
    SHOW_PENDING.swap(false, std::sync::atomic::Ordering::AcqRel)
}

pub fn notify_show() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent};
        // 第二个实例是用户刚双击起来的，它有「把窗口拉到前台」的权利。
        // 把这份权利交给已经在跑的实例，否则 SetForegroundWindow 会被系统拒绝，
        // 窗口只在原来的位置冒出来，仍然压在别的窗口下面。
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(0xFFFF_FFFF);
        }
        let name = show_event_name();
        // EVENT_MODIFY_STATE = 0x0002
        let h = unsafe { OpenEventW(0x0002, 0, name.as_ptr()) };
        if !h.is_null() {
            unsafe {
                SetEvent(h);
                CloseHandle(h);
            }
        }
        // 主实例要先把窗口从屏幕外挪回来，这一下是异步的。
        // 等它落地后，由「用户刚双击起来」的这个进程来抢前台：
        // 它有系统给的前台权，后台里那个实例自己抢经常被拒绝。
        std::thread::sleep(std::time::Duration::from_millis(160));
        raise_running_window();
    }
}

#[cfg(windows)]
struct MainWindowPick {
    pid: u32,
    best: windows_sys::Win32::Foundation::HWND,
    area: i64,
}

/// 按锁文件里的 pid 找到已经在跑的主窗口，把它拉到前台。
#[cfg(windows)]
fn raise_running_window() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowLongPtrW,
        GetWindowThreadProcessId, SetForegroundWindow, SetWindowPos, ShowWindow, SW_RESTORE,
    };

    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOPMOST: isize = 0x0000_0008;

    let path = crate::storage::data_dir().join(lock_file_name());
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(pid) = text.trim().parse::<u32>() else {
        return;
    };
    if pid == 0 || pid == std::process::id() {
        return;
    }
    let mut pick = MainWindowPick {
        pid,
        best: std::ptr::null_mut(),
        area: 0,
    };
    unsafe {
        EnumWindows(
            Some(pick_main_window),
            &mut pick as *mut MainWindowPick as LPARAM,
        );
        if pick.best.is_null() {
            return;
        }
        ShowWindow(pick.best, SW_RESTORE);
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, std::ptr::null_mut());
        let ours = GetCurrentThreadId();
        let attached =
            fg_thread != 0 && fg_thread != ours && AttachThreadInput(fg_thread, ours, 1) != 0;
        SetForegroundWindow(pick.best);
        BringWindowToTop(pick.best);
        const FLAGS: u32 = 0x0001 | 0x0002 | 0x0040;
        // 与 shell::raise_to_foreground 同一口径：本来就是置顶的窗口只重新钉一次，
        // 不能再按普通层放回，否则会把框选态（always-on-top）降下来。
        let topmost = GetWindowLongPtrW(pick.best, GWL_EXSTYLE) & WS_EX_TOPMOST != 0;
        SetWindowPos(pick.best, (-1isize) as HWND, 0, 0, 0, 0, FLAGS);
        if !topmost {
            SetWindowPos(pick.best, (-2isize) as HWND, 0, 0, 0, 0, FLAGS);
        }
        if attached {
            AttachThreadInput(fg_thread, ours, 0);
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn pick_main_window(
    hwnd: windows_sys::Win32::Foundation::HWND,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> i32 {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    let pick = &mut *(lparam as *mut MainWindowPick);
    let mut owner = 0u32;
    GetWindowThreadProcessId(hwnd, &mut owner);
    if owner != pick.pid || IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    let mut class = [0u16; 64];
    let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
    if n > 0 {
        let name = String::from_utf16_lossy(&class[..n as usize]);
        if name == "PadadaTray" {
            return 1;
        }
    }
    let mut title = [0u16; 64];
    let nt = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
    if nt > 0 {
        let title = String::from_utf16_lossy(&title[..nt as usize]);
        if title == padada_core::brand::NAME {
            pick.best = hwnd;
            pick.area = i64::MAX;
            return 1;
        }
    }
    if pick.area == i64::MAX {
        return 1;
    }
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if GetWindowRect(hwnd, &mut rect) == 0 {
        return 1;
    }
    let area = (rect.right - rect.left) as i64 * (rect.bottom - rect.top) as i64;
    if area > pick.area {
        pick.area = area;
        pick.best = hwnd;
    }
    1
}

/// 等「显示设置」事件的后台线程；事件到了就 `wake()`。
///
/// 非 Windows 平台没有事件，沿用文件轮询（调用方仍会起 `spawn_show_request_watch`）。
pub fn spawn_show_wake(wake: std::sync::Arc<dyn Fn() + Send + Sync>) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
        std::thread::Builder::new()
            .name("padada-show-event".into())
            .spawn(move || {
                let name = show_event_name();
                let h = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
                if h.is_null() {
                    return;
                }
                loop {
                    // INFINITE = 0xFFFFFFFF；自动复位事件，SetEvent 一次醒一次。
                    unsafe { WaitForSingleObject(h, 0xFFFF_FFFF) };
                    SHOW_PENDING.store(true, std::sync::atomic::Ordering::Release);
                    wake();
                }
            })
            .ok();
    }
    #[cfg(not(windows))]
    let _ = wake;
}

#[cfg(windows)]
fn show_event_name() -> Vec<u16> {
    let path = crate::storage::data_dir().join(lock_file_name());
    format!("Local\\padada-show-{:016x}\0", path_hash(&path))
        .encode_utf16()
        .collect()
}

#[cfg(unix)]
fn try_lock_exclusive(file: &File) -> std::io::Result<bool> {
    use std::os::unix::io::AsRawFd;
    // LOCK_NB：拿不到立即返回错误，不阻塞（第二个实例要马上退出）。
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        return Ok(true);
    }
    let err = std::io::Error::last_os_error();
    match err.raw_os_error() {
        Some(code) if code == libc::EWOULDBLOCK => Ok(false),
        _ => Err(err),
    }
}

#[cfg(windows)]
fn try_lock_exclusive(file: &File) -> std::io::Result<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{ERROR_LOCK_VIOLATION, HANDLE};
    use windows_sys::Win32::Storage::FileSystem::{
        LockFileEx, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY,
    };
    // 锁 1 字节足够表达「有人在用」。
    let mut overlapped: windows_sys::Win32::System::IO::OVERLAPPED = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        LockFileEx(
            file.as_raw_handle() as HANDLE,
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            1,
            0,
            &mut overlapped,
        )
    };
    if ok != 0 {
        return Ok(true);
    }
    let err = std::io::Error::last_os_error();
    match err.raw_os_error() {
        Some(code) if code == ERROR_LOCK_VIOLATION as i32 => Ok(false),
        _ => Err(err),
    }
}

#[cfg(not(any(unix, windows)))]
fn try_lock_exclusive(_file: &File) -> std::io::Result<bool> {
    // Linux/未知平台：预留位，不做限制（宁可多开也不要起不来）。
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 不同锁文件（生产数据目录 vs 单测临时目录）必须各用各的互斥体；
    /// 否则本机开着 padada 时，单测会被当成第二个实例而失败。
    #[test]
    fn different_lock_paths_do_not_block_each_other() {
        let base = std::env::temp_dir().join(format!("padada-lock-split-{}", std::process::id()));
        let a = acquire(&base.join("a").join(lock_file_name())).expect("a 不应报错");
        let b = acquire(&base.join("b").join(lock_file_name())).expect("b 不应报错");
        assert!(a.is_some(), "路径 a 应能拿到锁");
        assert!(b.is_some(), "路径 b 不应被 a 的互斥体挡住");
        drop(a);
        drop(b);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 同一路径第二次 acquire 必须拿不到锁。
    ///
    /// 这条测试是这次"多开"事故的护栏：单实例一旦失效，
    /// 两份热键监听会互相抢按键、两份剪贴板轮询会重复写历史。
    #[test]
    fn second_acquire_is_refused() {
        let dir = std::env::temp_dir().join(format!("padada-lock-test-{}", std::process::id()));
        let path = dir.join(lock_file_name());
        let first = acquire(&path).expect("第一次加锁不应报错");
        assert!(first.is_some(), "第一次应当拿到锁");
        let second = acquire(&path).expect("第二次加锁不应报错");
        assert!(second.is_none(), "第二次必须被拒（不允许双开）");
        drop(first);
        let third = acquire(&path).expect("释放后应能重新加锁");
        assert!(third.is_some(), "前一个实例退出后要能重新启动");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
