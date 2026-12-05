//! Unix 本地时间（macOS 与 Linux 共用同一份）。
//!
//! 为什么在 `portable/` 而不是两个平台各写一遍：`localtime_r` 在 macOS 与
//! Linux 上签名、语义完全一致，写两份就是重复代码（铁律二）。

use crate::api::CivilTime;

/// 当前墙上时钟（含时区与夏令时处理）。
pub fn unix_local_now() -> CivilTime {
    unsafe {
        let mut now: libc::time_t = 0;
        libc::time(&mut now);
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        CivilTime {
            year: tm.tm_year + 1900,
            month: (tm.tm_mon + 1).max(1) as u32,
            day: tm.tm_mday.max(1) as u32,
            hour: tm.tm_hour.max(0) as u32,
            minute: tm.tm_min.max(0) as u32,
            second: tm.tm_sec.max(0) as u32,
        }
    }
}
