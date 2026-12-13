//! 全局快捷键（macOS）：CGEventTap 键盘事件源。
//!
//! # 为什么用 CGEventTap
//!
//! macOS 没有 `GetAsyncKeyState` 这类无权限轮询接口。要拿到「别的应用在前台时」
//! 的按键，只有两条路：`NSEvent` 全局监视，或 `CGEventTap`。两者都需要
//! 「辅助功能」授权，但 tap 能一次性拿到 keyDown 与 flagsChanged，且可以
//! listen-only（不改写事件），不会影响系统输入。
//!
//! # 事件线程
//!
//! tap 必须挂在一个有 run loop 的线程上。这里起独立线程，用
//! `CFRunLoopRunInMode(默认模式, 50ms, true)` 循环，每轮顺便做两件事：
//! 1. 把设置页刚录好的绑定收进来（下一键生效，不重装 tap）；
//! 2. 检查 tap 是否被系统因超时/用户输入禁用，禁用了就重新启用。
//!
//! # 双击修饰键
//!
//! `flagsChanged` 里按「这一次新增了哪个修饰键位」判边沿：同一个逻辑修饰键
//! 在 420ms 内按下两次就是双击。左右两个 ⌘ 在 flags 上共用同一位，与 Windows
//! 的逻辑修饰键口径一致。

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use objc2_core_foundation::{kCFRunLoopDefaultMode, CFMachPort, CFRunLoop, CFRetained};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventTapProxy, CGEventType,
};
use padada_core::shortcut::{Action, Key, Trigger, MOD_ALT, MOD_CTRL, MOD_META, MOD_SHIFT};

use crate::api::{HotkeyBackend, HotkeyControl, HotkeyError, HotkeyEvent, HotkeyService};

const DOUBLE_TAP_MS: u128 = 420;
/// tap 被系统禁用后，最多 50ms 就会重新启用一次。
const RUN_LOOP_SLICE_S: f64 = 0.05;
/// 没有辅助功能授权时，tap 建不起来。隔 1s 再试，用户去系统设置里打开后
/// 不用重启本进程也能接上（TCC 对部分系统版本要求重启，重试不会更差）。
const RETRY_S: Duration = Duration::from_secs(1);

pub struct MacHotkey;

impl HotkeyBackend for MacHotkey {
    fn supported(&self) -> bool {
        true
    }

    fn spawn(
        &self,
        bindings: &BTreeMap<String, String>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> HotkeyService {
        let (events_tx, events) = channel::<HotkeyEvent>();
        let (updates_tx, updates) = channel::<BTreeMap<String, String>>();
        let initial = bindings.clone();
        thread::Builder::new()
            .name("padada-hotkey".into())
            .spawn(move || run(initial, updates, events_tx, wake))
            .ok();
        let (_mod_taps_tx, mod_taps) = channel::<u8>();
        let (_errors_tx, errors) = channel::<HotkeyError>();
        HotkeyService {
            control: HotkeyControl::new(updates_tx),
            events,
            mod_taps,
            errors,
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
            if !action.is_global() {
                return None;
            }
            let trigger = Trigger::parse(text)?;
            Some(Bound { action, trigger })
        })
        .collect()
}

/// tap 线程的全部可变状态。地址交给 C 回调，进程活着就一直有效。
struct State {
    bound: Vec<Bound>,
    updates: Receiver<BTreeMap<String, String>>,
    events: Sender<HotkeyEvent>,
    wake: Arc<dyn Fn() + Send + Sync>,
    /// 上一次 flagsChanged 的修饰键位，用来算「这次新按下了哪个」。
    prev_flags: CGEventFlags,
    /// 每个逻辑修饰键上一次按下的时刻。
    last_press: [Option<Instant>; 4],
    /// C 回调里拿到的事件端口，被系统禁用时用它重新启用。
    port: Option<CFRetained<CFMachPort>>,
}

impl State {
    fn drain_updates(&mut self) {
        let mut latest = None;
        while let Ok(next) = self.updates.try_recv() {
            latest = Some(next);
        }
        if let Some(next) = latest {
            self.bound = parse_bindings(&next);
            self.last_press = [None; 4];
            trace(&format!("bindings updated: {}", self.bound.len()));
        }
    }

    fn handle(&mut self, etype: CGEventType, event: &CGEvent) {
        let flags = CGEvent::flags(Some(event));
        match etype {
            CGEventType::FlagsChanged => self.on_flags(flags),
            CGEventType::KeyDown => self.on_key(event, flags),
            _ => {}
        }
    }

    fn on_flags(&mut self, flags: CGEventFlags) {
        let pressed = flags.bits() & !self.prev_flags.bits();
        self.prev_flags = flags;
        for (index, mask) in MOD_FLAGS.iter().enumerate() {
            if pressed & mask.0.bits() != 0 {
                self.note_press(index, flags);
            }
        }
    }

    fn note_press(&mut self, index: usize, flags: CGEventFlags) {
        let now = Instant::now();
        let fire = self.last_press[index]
            .is_some_and(|prev| now.duration_since(prev).as_millis() <= DOUBLE_TAP_MS);
        if !fire {
            self.last_press[index] = Some(now);
            return;
        }
        self.last_press[index] = None;
        // 双击判定只在「这个修饰键是唯一按住的修饰键」时成立：
        // 按住 ⌘ 再按 ⇧ 不应该被当成第二次 ⌘。
        if mods_of(flags) != MOD_FLAGS[index].1 {
            return;
        }
        let hits: Vec<Action> = self
            .bound
            .iter()
            .filter_map(|b| match b.trigger {
                Trigger::DoubleMod(m) if m == MOD_FLAGS[index].1 => Some(b.action),
                _ => None,
            })
            .collect();
        for action in hits {
            emit(
                action,
                action == Action::Capture && alt_held(flags),
                &self.events,
                &self.wake,
            );
        }
    }

    fn on_key(&mut self, event: &CGEvent, flags: CGEventFlags) {
        let repeat =
            CGEvent::integer_value_field(Some(event), CGEventField::KeyboardEventAutorepeat);
        if repeat != 0 {
            return;
        }
        let code =
            CGEvent::integer_value_field(Some(event), CGEventField::KeyboardEventKeycode);
        let Some(key) = key_from_code(code) else {
            return;
        };
        let mods = mods_of(flags);
        let action = self.bound.iter().find_map(|b| match b.trigger {
            Trigger::Key {
                mods: want,
                key: want_key,
            } if want == mods && want_key == key => Some(b.action),
            _ => None,
        });
        if let Some(action) = action {
            emit(
                action,
                action == Action::Capture && alt_held(flags),
                &self.events,
                &self.wake,
            );
        }
    }
}

/// 四个逻辑修饰键与 CGEventFlags 的对应关系，顺序即 `last_press` 的下标。
/// 第二项是 `padada_core::shortcut` 的修饰位。
const MOD_FLAGS: [(CGEventFlags, u8); 4] = [
    (CGEventFlags::MaskControl, MOD_CTRL),
    (CGEventFlags::MaskAlternate, MOD_ALT),
    (CGEventFlags::MaskShift, MOD_SHIFT),
    (CGEventFlags::MaskCommand, MOD_META),
];

fn mods_of(flags: CGEventFlags) -> u8 {
    let mut mods = 0u8;
    for (flag, bit) in &MOD_FLAGS {
        if flags.contains(*flag) {
            mods |= *bit;
        }
    }
    mods
}

fn alt_held(flags: CGEventFlags) -> bool {
    flags.contains(CGEventFlags::MaskAlternate)
}

fn emit(
    action: Action,
    countdown: bool,
    events: &Sender<HotkeyEvent>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    trace(&format!("emit {} countdown={countdown}", action.id()));
    let _ = events.send(HotkeyEvent { action, countdown });
    wake();
}

fn run(
    initial: BTreeMap<String, String>,
    updates: Receiver<BTreeMap<String, String>>,
    events: Sender<HotkeyEvent>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let initial_bound = parse_bindings(&initial);
    let state = Box::into_raw(Box::new(State {
        bound: initial_bound,
        updates,
        events,
        wake,
        prev_flags: CGEventFlags::empty(),
        last_press: [None; 4],
        port: None,
    }));
    trace("tap thread start");

    loop {
        let mask = event_mask();
        let tap = unsafe {
            CGEvent::tap_create(
                CGEventTapLocation::HIDEventTap,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                mask,
                Some(tap_callback),
                state as *mut c_void,
            )
        };
        let Some(port) = tap else {
            // 没有辅助功能授权（或系统拒绝），等授权后重试。
            trace("tap create failed (no accessibility?)");
            thread::sleep(RETRY_S);
            continue;
        };
        unsafe { (*state).port = Some(port.clone()) };
        let Some(source) = CFMachPort::new_run_loop_source(None, Some(&port), 0) else {
            trace("run loop source create failed");
            thread::sleep(RETRY_S);
            continue;
        };
        let Some(rl) = CFRunLoop::current() else {
            trace("no run loop on hotkey thread");
            thread::sleep(RETRY_S);
            continue;
        };
        rl.add_source(Some(&source), unsafe { kCFRunLoopDefaultMode });
        CGEvent::tap_enable(&port, true);
        trace("tap enabled");

        loop {
            CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, RUN_LOOP_SLICE_S, true);
            unsafe {
                (*state).drain_updates();
                if !CGEvent::tap_is_enabled(&port) {
                    trace("tap disabled, re-enable");
                    CGEvent::tap_enable(&port, true);
                }
            }
        }
    }
}

fn event_mask() -> u64 {
    let bit = |t: CGEventType| 1u64 << (t.0 as u64);
    bit(CGEventType::KeyDown)
        | bit(CGEventType::FlagsChanged)
        | bit(CGEventType::TapDisabledByTimeout)
        | bit(CGEventType::TapDisabledByUserInput)
}

unsafe extern "C-unwind" fn tap_callback(
    _proxy: CGEventTapProxy,
    etype: CGEventType,
    event: NonNull<CGEvent>,
    user_info: *mut c_void,
) -> *mut CGEvent {
    let state = user_info as *mut State;
    if !state.is_null() {
        let state_ref = unsafe { &mut *state };
        if etype == CGEventType::TapDisabledByTimeout
            || etype == CGEventType::TapDisabledByUserInput
        {
            if let Some(port) = state_ref.port.as_ref() {
                CGEvent::tap_enable(port, true);
            }
        } else {
            state_ref.handle(etype, unsafe { event.as_ref() });
        }
    }
    event.as_ptr()
}

/// macOS 虚拟键码 → 快捷键模型里的键位（ANSI 布局，与系统截图工具的键位口径一致）。
fn key_from_code(code: i64) -> Option<Key> {
    Some(match code {
        0x00 => Key::Char('A'),
        0x01 => Key::Char('S'),
        0x02 => Key::Char('D'),
        0x03 => Key::Char('F'),
        0x04 => Key::Char('H'),
        0x05 => Key::Char('G'),
        0x06 => Key::Char('Z'),
        0x07 => Key::Char('X'),
        0x08 => Key::Char('C'),
        0x09 => Key::Char('V'),
        0x0B => Key::Char('B'),
        0x0C => Key::Char('Q'),
        0x0D => Key::Char('W'),
        0x0E => Key::Char('E'),
        0x0F => Key::Char('R'),
        0x10 => Key::Char('Y'),
        0x11 => Key::Char('T'),
        0x12 => Key::Char('1'),
        0x13 => Key::Char('2'),
        0x14 => Key::Char('3'),
        0x15 => Key::Char('4'),
        0x16 => Key::Char('6'),
        0x17 => Key::Char('5'),
        0x18 => Key::Char('='),
        0x19 => Key::Char('9'),
        0x1A => Key::Char('7'),
        0x1B => Key::Char('-'),
        0x1C => Key::Char('8'),
        0x1D => Key::Char('0'),
        0x1E => Key::Char(']'),
        0x1F => Key::Char('O'),
        0x20 => Key::Char('U'),
        0x21 => Key::Char('['),
        0x22 => Key::Char('I'),
        0x23 => Key::Char('P'),
        0x24 => Key::Enter,
        0x25 => Key::Char('L'),
        0x26 => Key::Char('J'),
        0x27 => Key::Char('\''),
        0x28 => Key::Char('K'),
        0x29 => Key::Char(';'),
        0x2A => Key::Char('\\'),
        0x2B => Key::Char(','),
        0x2C => Key::Char('/'),
        0x2D => Key::Char('N'),
        0x2E => Key::Char('M'),
        0x2F => Key::Char('.'),
        0x30 => Key::Tab,
        0x31 => Key::Space,
        0x32 => Key::Char('`'),
        0x33 => Key::Backspace,
        0x35 => Key::Escape,
        0x60 => Key::F(5),
        0x61 => Key::F(6),
        0x62 => Key::F(7),
        0x63 => Key::F(3),
        0x64 => Key::F(8),
        0x65 => Key::F(9),
        0x67 => Key::F(11),
        0x6D => Key::F(10),
        0x6F => Key::F(12),
        0x73 => Key::Home,
        0x74 => Key::PageUp,
        0x75 => Key::Delete,
        0x76 => Key::F(4),
        0x77 => Key::End,
        0x78 => Key::F(2),
        0x79 => Key::PageDown,
        0x7A => Key::F(1),
        0x7B => Key::Left,
        0x7C => Key::Right,
        0x7D => Key::Down,
        0x7E => Key::Up,
        _ => return None,
    })
}

/// 排障日志：`PADADA_DEBUG_HOTKEY=1` 时追加到 `$TMPDIR/padada-hotkey.log`。
/// GUI 进程没有 stderr，默认一个字节都不写。
fn trace(msg: &str) {
    use std::io::Write;
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !ON.get_or_init(|| std::env::var_os("PADADA_DEBUG_HOTKEY").is_some()) {
        return;
    }
    let p = std::env::temp_dir().join("padada-hotkey.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{msg}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_keycodes_map_to_the_same_chars_as_bindings() {
        assert_eq!(key_from_code(0x01), Some(Key::Char('S')));
        assert_eq!(key_from_code(0x14), Some(Key::Char('3')));
        assert_eq!(key_from_code(0x24), Some(Key::Enter));
        assert_eq!(key_from_code(0x7A), Some(Key::F(1)));
        assert_eq!(key_from_code(0xFFFF), None);
    }

    #[test]
    fn modifiers_are_compared_as_a_set() {
        let flags = CGEventFlags::MaskCommand | CGEventFlags::MaskShift;
        assert_eq!(mods_of(flags), MOD_META | MOD_SHIFT);
        assert_eq!(mods_of(CGEventFlags::empty()), 0);
    }

    #[test]
    fn editor_only_actions_are_not_bound_globally() {
        let mut map = BTreeMap::new();
        map.insert("capture".to_string(), "double:meta".to_string());
        map.insert("copy_to_clipboard".to_string(), "double:meta".to_string());
        let bound = parse_bindings(&map);
        assert_eq!(bound.len(), 1);
        assert_eq!(bound[0].action, Action::Capture);
    }
}