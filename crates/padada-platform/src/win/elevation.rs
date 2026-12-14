//! 管理员权限（Windows）：检测当前令牌是否提权，并以 `runas` 重新启动本程序。
//!
//! # 为什么需要提权（2026-12-11 实测）
//!
//! UIPI 会在「前台窗口属于更高完整性进程」时，掐掉低完整性进程的输入观察：
//! Raw Input 的 `WM_INPUT` 与 `GetAsyncKeyState` 都归零（本机探针：任务管理器
//! 前台时双击 Ctrl，探针一条都没收到；同样的注入在记事本前台时逐条可见）。
//! 因此任务管理器在用时双击 Ctrl 失效是权限边界，不是热键注册的 bug。
//!
//! 修复方式（2026-12-14 修订）：**主界面保持普通权限**，否则 Windows 的
//! TSF/IMM 输入法无法注入高完整性窗口，中文输入法会完全失效；只把全局热键
//! 监听交给单独的提权辅助进程（`win::hotkey_helper`，启动时由 `main` 在单实例
//! 锁之后拉起）。UAC 确认框无法静默绕过；用户取消时退回主界面进程内监听热键。

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::api::{Capability, ElevationBackend, PlatformError, RESTART_FLAG};

pub struct WinElevation;

impl ElevationBackend for WinElevation {
    fn supported(&self) -> bool {
        true
    }

    fn is_elevated(&self) -> bool {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut len = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                (&mut elevation as *mut TOKEN_ELEVATION).cast(),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut len,
            );
            let _ = CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    fn relaunch_elevated(&self) -> Result<(), PlatformError> {
        let exe = std::env::current_exe().map_err(|e| {
            PlatformError::Failed(anyhow::Error::new(e).context("取当前程序路径失败"))
        })?;
        // 沿用当前命令行（`--settings` / `--skin=…` 等调试参数不丢），并追加
        // 「等旧进程让出单实例锁」的标记。
        let mut args: Vec<OsString> = std::env::args_os().skip(1).collect();
        if !args.iter().any(|a| a.to_string_lossy() == RESTART_FLAG) {
            args.push(RESTART_FLAG.into());
        }
        let params = args
            .iter()
            .map(|a| quote_arg(a))
            .collect::<Vec<_>>()
            .join(" ");

        let verb = wide(OsStr::new("runas"));
        let file = wide(exe.as_os_str());
        let params_w = wide(OsStr::new(&params));
        // ShellExecuteW 的返回值 <= 32 才是错误码；> 32 表示新进程已创建。
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                params_w.as_ptr(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        } as usize;
        if rc > 32 {
            return Ok(());
        }
        if rc == 1223 {
            // ERROR_CANCELLED：用户在 UAC 上点了「否」，不是故障。
            return Err(PlatformError::PermissionDenied {
                capability: Capability::Elevation,
                hint: "用户取消了管理员授权".to_owned(),
            });
        }
        let err = std::io::Error::from_raw_os_error(rc as i32);
        Err(PlatformError::Failed(
            anyhow::Error::new(err).context("以管理员身份重启失败"),
        ))
    }
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

/// 按 Windows 命令行的解析规则给单个参数加引号。
///
/// 只有含空白/引号或为空的参数才需要引号；参数末尾的反斜杠在引号前要翻倍，
/// 参数内部的 `"` 用 `\"` 表示（反斜杠数量再翻倍）。
fn quote_arg(arg: &OsStr) -> String {
    let s = arg.to_string_lossy();
    if !s.is_empty() && !s.chars().any(|c| c == ' ' || c == '\t' || c == '"') {
        return s.into_owned();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    let mut slashes = 0usize;
    for ch in s.chars() {
        match ch {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2 + 1));
                out.push('"');
                slashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(slashes));
                out.push(ch);
                slashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(s: &str) -> String {
        quote_arg(OsStr::new(s))
    }

    #[test]
    fn plain_arguments_stay_unquoted() {
        assert_eq!(q("--elevated-restart"), "--elevated-restart");
        assert_eq!(q(r"C:\padada\padada.exe"), r"C:\padada\padada.exe");
    }

    #[test]
    fn arguments_with_spaces_are_quoted() {
        assert_eq!(
            q("C:\\Program Files\\padada.exe"),
            "\"C:\\Program Files\\padada.exe\""
        );
        assert_eq!(q(""), "\"\"");
    }

    #[test]
    fn quotes_and_trailing_backslashes_follow_crt_rules() {
        assert_eq!(q("a\"b"), "\"a\\\"b\"");
        // 末尾反斜杠在闭合引号前翻倍，避免把引号转义掉。
        assert_eq!(q("dir with space\\"), "\"dir with space\\\\\"");
    }
}
