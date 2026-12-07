//! macOS 音频设备枚举（CoreAudio）。
//!
//! 只用四个属性，不引入任何 crate：
//! - `kAudioHardwarePropertyDevices`：系统里所有设备对象
//! - `kAudioDevicePropertyStreamConfiguration`（scope=Input）：判断是不是**输入**设备
//! - `kAudioObjectPropertyName`：人类可读设备名（CFString）
//!
//! 为什么必须查 stream configuration：`kAudioHardwarePropertyDevices` 返回的是
//! **全部**设备（含扬声器、虚拟输出），只看名字会把「MacBook 扬声器」也列进
//! 麦克风下拉。判据是「输入 scope 下的声道数 > 0」。
//!
//! 任何一步失败都返回空列表而不是 panic：设置页宁可少一行选项，也不能崩。

use std::ffi::{c_void, CStr};

use super::super::api::AudioBackend;

const K_AUDIO_OBJECT_SYSTEM_OBJECT: u32 = 1;
const K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL: u32 = fourcc(b"glob");
const K_AUDIO_OBJECT_PROPERTY_SCOPE_INPUT: u32 = fourcc(b"inpt");
const K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN: u32 = 0;
const K_AUDIO_HARDWARE_PROPERTY_DEVICES: u32 = fourcc(b"dev#");
const K_AUDIO_DEVICE_PROPERTY_STREAM_CONFIGURATION: u32 = fourcc(b"slay");
const K_AUDIO_OBJECT_PROPERTY_NAME: u32 = fourcc(b"lnam");
const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

const fn fourcc(b: &[u8; 4]) -> u32 {
    ((b[0] as u32) << 24) | ((b[1] as u32) << 16) | ((b[2] as u32) << 8) | (b[3] as u32)
}

#[repr(C)]
struct AudioObjectPropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

/// CoreAudio 的 `AudioBufferList`：`mNumberBuffers` + 变长数组，这里只读声道数。
#[repr(C)]
struct AudioBufferList {
    number_buffers: u32,
    // 后面紧跟 AudioBuffer 数组（mNumberChannels, mDataByteSize, mData）。
    // 用固定容量 32 覆盖所有真实设备，避免手工 malloc 一块又忘记释放。
    buffers: [AudioBuffer; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AudioBuffer {
    number_channels: u32,
    data_byte_size: u32,
    data: *mut c_void,
}

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyData(
        object_id: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_data_size: u32,
        qualifier_data: *const c_void,
        io_data_size: *mut u32,
        out_data: *mut c_void,
    ) -> i32;
    fn AudioObjectGetPropertyDataSize(
        object_id: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_data_size: u32,
        qualifier_data: *const c_void,
        out_data_size: *mut u32,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringGetCString(
        s: *const c_void,
        buffer: *mut i8,
        buffer_size: isize,
        encoding: u32,
    ) -> bool;
    fn CFRelease(cf: *const c_void);
}

fn address(selector: u32, scope: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        selector,
        scope,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    }
}

/// 系统里所有音频设备的 object id。
fn all_devices() -> Vec<u32> {
    let addr = address(
        K_AUDIO_HARDWARE_PROPERTY_DEVICES,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
    );
    let mut size: u32 = 0;
    let st = unsafe {
        AudioObjectGetPropertyDataSize(
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
        )
    };
    if st != 0 || size == 0 {
        return Vec::new();
    }
    let n = size as usize / std::mem::size_of::<u32>();
    let mut ids = vec![0u32; n];
    let mut got = size;
    let st = unsafe {
        AudioObjectGetPropertyData(
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            &mut got,
            ids.as_mut_ptr() as *mut c_void,
        )
    };
    if st != 0 {
        return Vec::new();
    }
    ids.truncate(got as usize / std::mem::size_of::<u32>());
    ids
}

/// 该设备有没有输入声道。
fn has_input(device: u32) -> bool {
    let addr = address(
        K_AUDIO_DEVICE_PROPERTY_STREAM_CONFIGURATION,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_INPUT,
    );
    let mut size: u32 = 0;
    let st = unsafe {
        AudioObjectGetPropertyDataSize(device, &addr, 0, std::ptr::null(), &mut size)
    };
    if st != 0 || size == 0 || size as usize > std::mem::size_of::<AudioBufferList>() {
        return false;
    }
    let mut list: AudioBufferList = unsafe { std::mem::zeroed() };
    let mut got = size;
    let st = unsafe {
        AudioObjectGetPropertyData(
            device,
            &addr,
            0,
            std::ptr::null(),
            &mut got,
            &mut list as *mut AudioBufferList as *mut c_void,
        )
    };
    if st != 0 {
        return false;
    }
    let n = list.number_buffers.min(32) as usize;
    list.buffers[..n].iter().any(|b| b.number_channels > 0)
}

/// 设备名。`AudioObjectGetPropertyData` 对 `kAudioObjectPropertyName` 返回一个
/// **CFStringRef**（不是 C 字符串），必须自己转。
fn name_of(device: u32) -> Option<String> {
    let addr = address(
        K_AUDIO_OBJECT_PROPERTY_NAME,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
    );
    let mut cf: *const c_void = std::ptr::null();
    let mut size = std::mem::size_of::<*const c_void>() as u32;
    let st = unsafe {
        AudioObjectGetPropertyData(
            device,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            &mut cf as *mut *const c_void as *mut c_void,
        )
    };
    if st != 0 || cf.is_null() {
        return None;
    }
    // CFString 最多取 256 字节；超长设备名极少见，截断也不影响选择。
    let mut buf = [0i8; 256];
    let ok = unsafe {
        CFStringGetCString(cf, buf.as_mut_ptr(), buf.len() as isize, K_CF_STRING_ENCODING_UTF8)
    };
    unsafe { CFRelease(cf) };
    if !ok {
        return None;
    }
    let s = unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .trim()
        .to_owned();
    (!s.is_empty()).then_some(s)
}

pub struct MacAudio;

impl AudioBackend for MacAudio {
    fn input_devices(&self) -> Vec<String> {
        all_devices()
            .into_iter()
            .filter(|d| has_input(*d))
            .filter_map(name_of)
            .collect()
    }
}
