//! 文件管理器集成（Windows）：explorer。

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::api::{PlatformError, ShellBackend};

pub struct WinShell;

impl ShellBackend for WinShell {
    fn open_path(&self, path: &Path) -> Result<(), PlatformError> {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| PlatformError::Failed(anyhow::Error::new(e).context("打开目录失败")))
    }

    fn reveal_path(&self, path: &Path) -> Result<(), PlatformError> {
        // /select, 后不能带空格分隔，explorer 把它当成同一个参数。
        let arg = format!("/select,{}", path.display());
        Command::new("explorer")
            .arg(arg)
            .spawn()
            .map(|_| ())
            .map_err(|e| PlatformError::Failed(anyhow::Error::new(e).context("定位文件失败")))
    }

    fn open_url(&self, url: &str) -> Result<(), PlatformError> {
        // 不用 `cmd /C start`：GUI 进程拉起 cmd.exe 会闪一下控制台。
        // ShellExecuteW 走默认浏览器，也不受 explorer 只认路径的限制。
        let wide: Vec<u16> = OsStr::new(url)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                std::ptr::null(),
                wide.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        } as usize;
        if rc > 32 {
            Ok(())
        } else {
            Err(PlatformError::Failed(anyhow::Error::msg(format!(
                "打开链接失败（ShellExecute 代码 {rc}）"
            ))))
        }
    }
}
