//! 全局触发：双击 Ctrl（Windows 实现）。
//!
//! 采用「轮询按键状态」而不是低层键盘钩子：
//! - 不进内核钩子链，杀软误报率显著低于 `SetWindowsHookEx`；
//! - 只需要判断「两次按下 Ctrl 的间隔」，轮询 15ms 完全够用；
//! - 进程退出即失效，不留系统垃圾。

use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LCONTROL, VK_RCONTROL};

use crate::api::HotkeyBackend;

/// 两次按下的最大间隔（毫秒）
const DOUBLE_TAP_MS: u128 = 420;
const POLL_INTERVAL_MS: u64 = 15;

/// Windows 全局按键后端。
pub struct WinHotkey;

impl HotkeyBackend for WinHotkey {
    fn double_ctrl_supported(&self) -> bool {
        true
    }

    fn spawn_double_ctrl(&self) -> Receiver<()> {
        let (tx, rx) = channel();
        thread::spawn(move || {
            let mut was_down = false;
            let mut last_press: Option<Instant> = None;
            loop {
                let down = ctrl_down();
                if down && !was_down {
                    // 上升沿
                    let now = Instant::now();
                    if let Some(prev) = last_press {
                        if now.duration_since(prev).as_millis() <= DOUBLE_TAP_MS {
                            let _ = tx.send(());
                            last_press = None;
                            was_down = true;
                            // 防抖：等按键松开再继续判断
                            thread::sleep(Duration::from_millis(POLL_INTERVAL_MS * 3));
                            continue;
                        }
                    }
                    last_press = Some(now);
                }
                was_down = down;
                thread::sleep(Duration::from_millis(POLL_INTERVAL_MS));
            }
        });
        rx
    }
}

fn ctrl_down() -> bool {
    unsafe {
        let l = GetAsyncKeyState(VK_LCONTROL as i32);
        let r = GetAsyncKeyState(VK_RCONTROL as i32);
        (l as u16 & 0x8000) != 0 || (r as u16 & 0x8000) != 0
    }
}
