//! Windows 滚轮模拟：SetCursorPos + SendInput(MOUSEEVENTF_WHEEL)。
//!
//! 用户点「自动滚动」时鼠标还停在控制面板上，滚轮会滚到面板；
//! 所以每一帧把指针临时移到选区中心发滚轮，再移回原位。

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

use crate::api::{InputBackend, PlatformError};

pub struct WinInput;

impl InputBackend for WinInput {
    fn supported(&self) -> bool {
        true
    }

    fn scroll_at(&self, x: f32, y: f32, notches: i32) -> Result<(), PlatformError> {
        unsafe {
            let mut old = POINT { x: 0, y: 0 };
            let had_old = GetCursorPos(&mut old) != 0;
            if SetCursorPos(x.round() as i32, y.round() as i32) == 0 {
                return Err(PlatformError::Failed(anyhow::anyhow!(
                    "SetCursorPos 失败"
                )));
            }
            // 正数 = 向下滚；Windows 的 wheel delta 正数是向上。
            let delta = (notches * 120) as u32;
            let mut input: INPUT = std::mem::zeroed();
            input.r#type = INPUT_MOUSE;
            input.Anonymous.mi = MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: delta.wrapping_neg(),
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            };
            let sent = SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
            // SendInput 只是把事件塞进输入队列；滚轮消息是在处理时才按“当时的
            // 光标位置”路由的。立刻把光标移回去会把滚轮送回原来的窗口，
            // 所以等它处理完再还原（40ms 足够，滚动截图每步本来就有几百毫秒）。
            if had_old {
                std::thread::sleep(std::time::Duration::from_millis(40));
                SetCursorPos(old.x, old.y);
            }
            if sent == 0 {
                Err(PlatformError::Failed(anyhow::anyhow!("SendInput 失败")))
            } else {
                Ok(())
            }
        }
    }
}
