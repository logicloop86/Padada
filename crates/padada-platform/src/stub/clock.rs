//! Linux 预留位：与 macOS 同一份 Unix 实现，接入 Linux 时无需改上层。

use crate::api::{CivilTime, ClockBackend};

pub struct StubClock;

impl ClockBackend for StubClock {
    fn local_now(&self) -> CivilTime {
        crate::portable::unix_local_now()
    }
}
