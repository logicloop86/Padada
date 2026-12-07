//! Windows 音频设备枚举。
//!
//! 用 `waveInGetNumDevs` + `waveInGetDevCapsW`（winmm），不引入 COM：
//! 采集侧将来无论如何都要走 WASAPI，但**列设备名**用 winmm 足够，
//! 且不需要 CoInitialize、不会在设置页里卡住。
//!
//! 本机没有 Windows target，这段代码**无法编译验证**，语义按 MSDN 写：
//! `WAVE_MAPPER` 不是设备，`waveInGetNumDevs` 的返回值不含它，所以直接 0..n。

use std::ffi::c_void;

use super::super::api::AudioBackend;

const WAVE_MAPPER: u32 = u32::MAX;
const MAXPNAMELEN: usize = 32;

#[repr(C)]
struct WaveInCapsW {
    w_mid: u16,
    w_pid: u16,
    v_driver_version: u32,
    sz_pname: [u16; MAXPNAMELEN],
    dw_formats: u32,
    dw_channels: u16,
    dw_support: u32,
}

#[link(name = "winmm")]
extern "system" {
    fn waveInGetNumDevs() -> u32;
    fn waveInGetDevCapsW(device_id: usize, caps: *mut c_void, size: u32) -> u32;
}

pub struct WinAudio;

impl AudioBackend for WinAudio {
    fn input_devices(&self) -> Vec<String> {
        let n = unsafe { waveInGetNumDevs() };
        let _ = WAVE_MAPPER;
        let mut out = Vec::new();
        for i in 0..n as usize {
            let mut caps: WaveInCapsW = unsafe { std::mem::zeroed() };
            let st = unsafe {
                waveInGetDevCapsW(
                    i,
                    &mut caps as *mut WaveInCapsW as *mut c_void,
                    std::mem::size_of::<WaveInCapsW>() as u32,
                )
            };
            if st != 0 {
                continue;
            }
            let len = caps
                .sz_pname
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(MAXPNAMELEN);
            let name = String::from_utf16_lossy(&caps.sz_pname[..len]);
            if !name.trim().is_empty() {
                out.push(name);
            }
        }
        out
    }
}
