//! Windows 本地时间：`GetLocalTime` 直接给墙上时钟。

use crate::api::{CivilTime, ClockBackend};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

pub struct WinClock;

impl ClockBackend for WinClock {
    fn local_now(&self) -> CivilTime {
        let mut st = unsafe { std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>() };
        unsafe { GetLocalTime(&mut st) };
        CivilTime {
            year: st.wYear as i32,
            month: st.wMonth as u32,
            day: st.wDay as u32,
            hour: st.wHour as u32,
            minute: st.wMinute as u32,
            second: st.wSecond as u32,
        }
    }
}
