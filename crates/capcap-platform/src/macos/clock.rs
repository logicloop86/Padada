//! macOS 本地时间：直接复用 `portable::clock` 的 Unix 实现。

use crate::api::{CivilTime, ClockBackend};

pub struct MacClock;

impl ClockBackend for MacClock {
    fn local_now(&self) -> CivilTime {
        crate::portable::unix_local_now()
    }
}
