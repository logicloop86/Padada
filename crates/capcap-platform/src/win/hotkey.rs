//! 全局快捷键（Windows）：RegisterHotKey + 修饰键双击轮询。
//!
//! 为什么不是低层键盘钩子：RegisterHotKey 由系统分发 WM_HOTKEY，不进内核钩子链，
//! 杀软误报率低、进程退出即自动注销。双击修饰键（默认双击 Ctrl）没有对应的
//! 系统消息，只能用 GetAsyncKeyState 轮询 15ms，两者跑在同一个线程里。

use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use capcap_core::shortcut::{Action, Key, Trigger, MOD_ALT, MOD_CTRL, MOD_META, MOD_SHIFT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_ALT as W_MOD_ALT,
    MOD_CONTROL as W_MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT as W_MOD_SHIFT, VK_CONTROL, VK_LWIN,
    VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PeekMessageW, MSG, PM_REMOVE, WM_HOTKEY};

use crate::api::{HotkeyBackend, HotkeyControl, HotkeyEvent, HotkeyService};

const DOUBLE_TAP_MS: u128 = 420;
const POLL_MS: u64 = 15;

/// Windows 全局按键后端。
pub struct WinHotkey;

impl HotkeyBackend for WinHotkey {
    fn supported(&self) -> bool {
        true
    }

    fn spawn(
        &self,
        bindings: &BTreeMap<String, String>,
        wake: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> HotkeyService {
        let (events_tx, events) = channel::<HotkeyEvent>();
        let (updates_tx, updates) = channel::<BTreeMap<String, String>>();
        let initial = bindings.clone();
        thread::spawn(move || run(initial, updates, events_tx, wake));
        HotkeyService {
            control: HotkeyControl::new(updates_tx),
            events,
        }
    }
}

#[derive(Clone, Copy)]
struct Bound {
    action: Action,
    trigger: Trigger,
}

fn parse_bindings(map: &BTreeMap<String, String>) -> Vec<Bound> {
    map.iter()
        .filter_map(|(id, text)| {
            let action = Action::ALL.iter().copied().find(|a| a.id() == id)?;
            let trigger = Trigger::parse(text)?;
            Some(Bound { action, trigger })
        })
        .collect()
}

fn run(
    initial: BTreeMap<String, String>,
    updates: Receiver<BTreeMap<String, String>>,
    events: Sender<HotkeyEvent>,
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    let mut bound = parse_bindings(&initial);
    let mut registered = register(&bound);
    let mut taps = [Tap::default(); 4];

    loop {
        while let Ok(next) = updates.try_recv() {
            unregister(&registered);
            bound = parse_bindings(&next);
            registered = register(&bound);
            taps = [Tap::default(); 4];
        }

        drain_messages(&registered, &events, &wake);
        poll_double_taps(&bound, &mut taps, &events, &wake);

        thread::sleep(Duration::from_millis(POLL_MS));
    }
}

fn register(bound: &[Bound]) -> Vec<(i32, Action)> {
    let mut out = Vec::new();
    for (i, b) in bound.iter().enumerate() {
        if !b.action.is_global() {
            continue;
        }
        let Trigger::Key { mods, key } = b.trigger else {
            continue;
        };
        let Some(vk) = vk_for(key) else {
            continue;
        };
        // id 必须非零且进程内唯一；用 1 起的序号。
        let id = (i + 1) as i32;
        let ok = unsafe { RegisterHotKey(std::ptr::null_mut(), id, win_mods(mods), vk) };
        if ok != 0 {
            out.push((id, b.action));
        }
    }
    out
}

fn unregister(registered: &[(i32, Action)]) {
    for (id, _) in registered {
        unsafe {
            UnregisterHotKey(std::ptr::null_mut(), *id);
        }
    }
}

fn drain_messages(
    registered: &[(i32, Action)],
    events: &Sender<HotkeyEvent>,
    wake: &std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let has = unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) };
        if has == 0 {
            break;
        }
        if msg.message != WM_HOTKEY {
            continue;
        }
        let id = msg.wParam as i32;
        if let Some((_, action)) = registered.iter().find(|(i, _)| *i == id) {
            if events
                .send(HotkeyEvent {
                    action: *action,
                    countdown: *action == Action::Capture && alt_down(),
                })
                .is_ok()
            {
                wake();
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Tap {
    was_down: bool,
    last_press: Option<Instant>,
}

/// 四个逻辑修饰键：Ctrl / Alt / Shift / Win。Windows 上把 ⌘ 当作 Ctrl，
/// 因为 core 的 MOD_META 在 macOS 是 ⌘、在本项目所有平台语义里都指"主修饰键"。
fn poll_double_taps(
    bound: &[Bound],
    taps: &mut [Tap; 4],
    events: &Sender<HotkeyEvent>,
    wake: &std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    let downs = [mod_down(0), mod_down(1), mod_down(2), mod_down(3)];
    let now = Instant::now();
    for (i, tap) in taps.iter_mut().enumerate() {
        let down = downs[i];
        if down && !tap.was_down {
            if let Some(prev) = tap.last_press {
                if now.duration_since(prev).as_millis() <= DOUBLE_TAP_MS {
                    tap.last_press = None;
                    for b in bound {
                        if let Trigger::DoubleMod(m) = b.trigger {
                            if logical_mod(m) == i {
                                if events
                                    .send(HotkeyEvent {
                                        action: b.action,
                                        countdown: b.action == Action::Capture && alt_down(),
                                    })
                                    .is_ok()
                                {
                                    wake();
                                }
                            }
                        }
                    }
                } else {
                    tap.last_press = Some(now);
                }
            } else {
                tap.last_press = Some(now);
            }
        }
        tap.was_down = down;
    }
}

fn logical_mod(m: u8) -> usize {
    if m & MOD_META != 0 {
        0
    } else if m & MOD_ALT != 0 {
        1
    } else if m & MOD_SHIFT != 0 {
        2
    } else {
        0
    }
}

fn mod_down(i: usize) -> bool {
    let vk = match i {
        0 => VK_CONTROL,
        1 => VK_MENU,
        2 => VK_SHIFT,
        _ => VK_LWIN,
    };
    if unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 } {
        return true;
    }
    i == 3 && unsafe { (GetAsyncKeyState(VK_RWIN as i32) as u16 & 0x8000) != 0 }
}

fn alt_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0 }
}

fn win_mods(mods: u8) -> u32 {
    let mut out = MOD_NOREPEAT;
    if mods & MOD_ALT != 0 {
        out |= W_MOD_ALT;
    }
    if mods & MOD_CTRL != 0 {
        out |= W_MOD_CONTROL;
    }
    if mods & MOD_SHIFT != 0 {
        out |= W_MOD_SHIFT;
    }
    // MOD_META 在 macOS 是 ⌘；Windows 没有 ⌘，映射成 Ctrl，
    // 否则默认的「⌘S」会被注册成 Win+S，与系统搜索冲突。
    if mods & MOD_META != 0 {
        out |= W_MOD_CONTROL;
    }
    out
}

fn vk_for(key: Key) -> Option<u32> {
    Some(match key {
        Key::Char(c) => match c.to_ascii_uppercase() {
            'A'..='Z' | '0'..='9' => c.to_ascii_uppercase() as u32,
            ',' => 0xBC,
            '.' => 0xBE,
            '/' => 0xBF,
            ';' => 0xBA,
            '\'' => 0xDE,
            '[' => 0xDB,
            ']' => 0xDD,
            '\\' => 0xDC,
            '-' => 0xBD,
            '=' => 0xBB,
            '`' => 0xC0,
            _ => return None,
        },
        Key::F(n) if (1..=12).contains(&n) => 0x70 + (n as u32 - 1),
        Key::Left => 0x25,
        Key::Up => 0x26,
        Key::Right => 0x27,
        Key::Down => 0x28,
        Key::Space => 0x20,
        Key::Enter => 0x0D,
        Key::Escape => 0x1B,
        Key::Tab => 0x09,
        Key::Backspace => 0x08,
        Key::Delete => 0x2E,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        _ => return None,
    })
}
