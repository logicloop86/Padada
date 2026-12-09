//! Windows 滚轮模拟：SetCursorPos + SendInput(MOUSEEVENTF_WHEEL)。
//!
//! 用户点「自动滚动」时鼠标还停在控制面板上，滚轮会滚到面板；
//! 所以每一帧把指针临时移到选区中心发滚轮，再移回原位。

use std::sync::Mutex;

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

use crate::api::{InputBackend, PlatformError};

/// 自动滚动期间用户原来的鼠标位置；第一次发滚轮时记住，结束时还原。
/// 中间每帧都把指针“停”在选区中心，避免来回跳（就是用户看到的闪动）。
static SAVED: Mutex<Option<(i32, i32)>> = Mutex::new(None);

pub struct WinInput;

impl InputBackend for WinInput {
    fn supported(&self) -> bool {
        true
    }

    fn scroll_at(&self, x: f32, y: f32, notches: i32) -> Result<(), PlatformError> {
        unsafe {
            // 第一次调用时记住用户原来的指针位置，整个自动滚动期间不动它。
            if let Ok(mut saved) = SAVED.lock() {
                if saved.is_none() {
                    let mut old = POINT { x: 0, y: 0 };
                    if GetCursorPos(&mut old) != 0 {
                        *saved = Some((old.x, old.y));
                    }
                }
            }
            if SetCursorPos(x.round() as i32, y.round() as i32) == 0 {
                return Err(PlatformError::Failed(anyhow::anyhow!(
                    "SetCursorPos 失败"
                )));
            }
            // 正数 = 向下滚；Windows 的 wheel delta 正数是向上。
            let delta = (-notches * 120) as u32;
            let mut input: INPUT = std::mem::zeroed();
            input.r#type = INPUT_MOUSE;
            input.Anonymous.mi = MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: delta,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            };
            let sent = SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
            if sent == 0 {
                Err(PlatformError::Failed(anyhow::anyhow!("SendInput 失败")))
            } else {
                Ok(())
            }
        }
    }

    fn restore_cursor(&self) {
        if let Ok(mut saved) = SAVED.lock() {
            if let Some((x, y)) = saved.take() {
                unsafe {
                    SetCursorPos(x, y);
                }
            }
        }
    }
}
