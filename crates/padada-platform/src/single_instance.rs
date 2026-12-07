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
    _file: File,
}

/// 尝试成为唯一实例。`Ok(Some(guard))` 表示可以继续启动；
/// `Ok(None)` 表示已经有实例在跑（调用方应当直接退出）。
pub fn acquire(lock_path: &Path) -> std::io::Result<Option<Guard>> {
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
    Ok(Some(Guard { _file: file }))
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
