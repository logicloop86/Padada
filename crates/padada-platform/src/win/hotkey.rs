//! 全局快捷键（Windows）：RegisterHotKey + WH_KEYBOARD_LL。
//!
//! 普通快捷键由系统投递 WM_HOTKEY。双击 Ctrl 没有对应的系统热键，
//! 这里用 WH_KEYBOARD_LL 低层键盘钩子看修饰键的按下边沿：
//! 钩子只在按键时被调用、不轮询，也不依赖窗口是否在前台。
//!
//! 为什么不用 Raw Input：键盘 Raw Input 是进程级、后注册覆盖先注册，
//! winit 建事件循环时会把键盘注册到自己的窗口上，本进程要不停抢回来；
//! 抢的间隙里第一次 Ctrl 会丢，表现就是「切到别的应用后双击 Ctrl 时灵时不灵」。
//! 低层钩子没有归属问题，且 CallNextHookEx 会把按键照常送给前台程序。
//!
//! 钩子安装失败时退回 15ms 轮询，双击仍然可用。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use padada_core::shortcut::{Action, Trigger};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW,
    PeekMessageW, PostMessageW, RegisterClassW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, PM_REMOVE, WH_KEYBOARD_LL, WM_HOTKEY,
    WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WNDCLASSW,
};

mod keys;
use keys::{alt_down, logical_mod, mod_down, vk_for, win_mods, ModBits};

use crate::api::{HotkeyBackend, HotkeyControl, HotkeyError, HotkeyEvent, HotkeyService};

const DOUBLE_TAP_MS: u128 = 420;
const POLL_MS: u64 = 15;
/// 设置页改完绑定后，踢醒阻塞的消息循环。
const WM_RELOAD: u32 = 0x8002;

static CLASS_NAME: [u16; 13] = utf16(b"PadadaHotkey");

const fn utf16(bytes: &[u8]) -> [u16; 13] {
    let mut out = [0u16; 13];
    let mut i = 0;
    while i < bytes.len() {
        out[i] = bytes[i] as u16;
        i += 1;
    }
    out
}

/// Windows 全局按键后端。
pub struct WinHotkey;

impl HotkeyBackend for WinHotkey {
    fn supported(&self) -> bool {
        true
    }

    fn spawn(
        &self,
        bindings: &BTreeMap<String, String>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> HotkeyService {
        // 主进程未提权且已拉起辅助进程时，热键在辅助进程里监听；
        // 否则在本进程起线程（--no-elevate、托盘自启、用户取消 UAC 等）。
        if let Some(service) =
            crate::win::hotkey_helper::take_service(bindings, wake.clone())
        {
            return service;
        }
        spawn_local(bindings, wake)
    }
}

/// 在当前进程里启动热键监听线程（本进程路径与提权辅助进程共用）。
pub(super) fn spawn_local(
    bindings: &BTreeMap<String, String>,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> HotkeyService {
    let (events_tx, events) = channel::<HotkeyEvent>();
    let (mod_taps_tx, mod_taps) = channel::<u8>();
    let (errors_tx, errors) = channel::<HotkeyError>();
    let (updates_tx, updates) = channel::<BTreeMap<String, String>>();
    let slot = Arc::new(AtomicIsize::new(0));
    let posted = slot.clone();
    let kick = Arc::new(move || {
        let h = posted.load(Ordering::Acquire);
        if h != 0 {
            unsafe { PostMessageW(h as HWND, WM_RELOAD, 0, 0) };
        }
    });
    let initial = bindings.clone();
    thread::Builder::new()
        .name("padada-hotkey".into())
        .spawn(move || run(initial, updates, events_tx, mod_taps_tx, errors_tx, wake, slot))
        .ok();
    HotkeyService {
        control: HotkeyControl::with_kick(updates_tx, kick),
        events,
        mod_taps,
        errors,
    }
}

#[derive(Clone, Copy)]
struct Bound {
    action: Action,
    trigger: Trigger,
}

/// 钩子回调需要的状态。钩子和消息循环在同一根线程上，用 thread_local 传递，
/// 避免给回调塞一个只能靠全局指针访问的闭包。
struct HookState {
    mods: ModBits,
    bound: Vec<Bound>,
    taps: [Tap; 4],
    events: Sender<HotkeyEvent>,
    mod_taps: Sender<u8>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl HookState {
    fn on_key(&mut self, vk: u16, down: bool) {
        let Some(index) = self.mods.press_edge(vk, down) else {
            return;
        };
        trace(&format!("mod edge {index}"));
        let alt = self.mods.down(1);
        note_press(
            index,
            &self.bound,
            &mut self.taps,
            alt,
            &self.events,
            &self.mod_taps,
            &self.wake,
        );
    }
}

thread_local! {
    static HOOK_STATE: RefCell<Option<HookState>> = RefCell::new(None);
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
    mod_taps: Sender<u8>,
    errors: Sender<HotkeyError>,
    wake: Arc<dyn Fn() + Send + Sync>,
    slot: Arc<AtomicIsize>,
) {
    let hwnd = unsafe { create_window() };
    trace(&format!("create_window hwnd={hwnd:?}"));
    if hwnd.is_null() {
        trace("create_window failed -> polling");
        run_polling(initial, updates, events, mod_taps, errors, wake);
        return;
    }
    slot.store(hwnd as isize, Ordering::Release);
    let mut bound = parse_bindings(&initial);
    let mut registered = register(hwnd, &bound, Some(&errors));
    let mut taps = [Tap::default(); 4];
    // 窗口句柄公布之前到达的重绑定，在进入阻塞之前先消化掉。
    apply_updates(hwnd, &updates, &mut bound, &mut registered, &mut taps, Some(&errors));
    // 让 app 跑一帧，把初始注册失败的事件读出来弹 Toast。
    wake();

    let hook = unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_hook),
            GetModuleHandleW(std::ptr::null()),
            0,
        )
    };
    if hook.is_null() {
        trace("keyboard hook failed -> polling");
        unregister(hwnd, &registered);
        run_polling(initial, updates, events, mod_taps, errors, wake);
        return;
    }
    trace("keyboard hook installed");
    install_hook_state(&bound, &taps, &events, &mod_taps, &wake);

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        // hwnd 传空：低层钩子的回调消息是线程消息，按窗口过滤会收不到。
        // WM_RELOAD / WM_HOTKEY 仍然会被下面按 msg.message 处理。
        let got = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
        if got == 0 || got == -1 {
            break;
        }
        if msg.message == WM_RELOAD {
            apply_updates(hwnd, &updates, &mut bound, &mut registered, &mut taps, Some(&errors));
            wake();
            continue;
        }
        if msg.message == WM_HOTKEY {
            trace(&format!("wm_hotkey id={}", msg.wParam));
            dispatch_hotkey(msg.wParam as i32, &registered, alt_down(), &events, &wake);
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    HOOK_STATE.with(|slot| *slot.borrow_mut() = None);
    unsafe { UnhookWindowsHookEx(hook) };
    unregister(hwnd, &registered);
}

/// 低层键盘钩子：只看修饰键，其余按键原样放行。
unsafe extern "system" fn keyboard_hook(code: i32, wparam: usize, lparam: isize) -> isize {
    if code >= 0 {
        let msg = wparam as u32;
        let down = match msg {
            WM_KEYDOWN | WM_SYSKEYDOWN => Some(true),
            WM_KEYUP | WM_SYSKEYUP => Some(false),
            _ => None,
        };
        if let Some(down) = down {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            let vk = info.vkCode as u16;
            trace(&format!("hook vk={vk:#06x} down={down}"));
            HOOK_STATE.with(|slot| {
                if let Some(state) = slot.borrow_mut().as_mut() {
                    state.on_key(vk, down);
                }
            });
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

fn install_hook_state(
    bound: &[Bound],
    taps: &[Tap; 4],
    events: &Sender<HotkeyEvent>,
    mod_taps: &Sender<u8>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    HOOK_STATE.with(|slot| {
        *slot.borrow_mut() = Some(HookState {
            mods: ModBits::default(),
            bound: bound.to_vec(),
            taps: *taps,
            events: events.clone(),
            mod_taps: mod_taps.clone(),
            wake: wake.clone(),
        });
    });
}

fn sync_hook_state(bound: &[Bound], taps: &[Tap; 4]) {
    HOOK_STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.bound = bound.to_vec();
            state.taps = *taps;
        }
    });
}

fn apply_updates(
    hwnd: HWND,
    updates: &Receiver<BTreeMap<String, String>>,
    bound: &mut Vec<Bound>,
    registered: &mut Vec<(i32, Action)>,
    taps: &mut [Tap; 4],
    errors: Option<&Sender<HotkeyError>>,
) -> bool {
    let mut latest = None;
    while let Ok(next) = updates.try_recv() {
        latest = Some(next);
    }
    let Some(next) = latest else {
        return false;
    };
    unregister(hwnd, registered);
    *bound = parse_bindings(&next);
    *registered = register(hwnd, bound, errors);
    *taps = [Tap::default(); 4];
    sync_hook_state(bound, taps);
    true
}

/// 排障日志：PADADA_DEBUG_HOTKEY=1 时把热键线程收到的每一个原始按键追加到
/// %TEMP%\padada-hotkey.log。GUI 进程没有 stderr，而热键线程在平台层、
/// 拿不到 app 的 debug.log，所以单独开一个文件；默认关闭，一个字节都不写。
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

unsafe fn create_window() -> HWND {
    let instance = GetModuleHandleW(std::ptr::null());
    let class = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME.as_ptr(),
        ..std::mem::zeroed()
    };
    RegisterClassW(&class);
    CreateWindowExW(
        0,
        CLASS_NAME.as_ptr(),
        std::ptr::null(),
        0,
        0,
        0,
        0,
        0,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        instance,
        std::ptr::null(),
    )
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// 钩子不可用时的旧路径：15ms 轮询。功能保持，只是空闲 CPU 退回到改之前。
fn run_polling(
    initial: BTreeMap<String, String>,
    updates: Receiver<BTreeMap<String, String>>,
    events: Sender<HotkeyEvent>,
    mod_taps: Sender<u8>,
    errors: Sender<HotkeyError>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let mut bound = parse_bindings(&initial);
    let mut registered = register(std::ptr::null_mut(), &bound, Some(&errors));
    wake();
    let mut taps = [Tap::default(); 4];
    loop {
        if apply_updates(std::ptr::null_mut(), &updates, &mut bound, &mut registered, &mut taps, Some(&errors)) {
            wake();
        }
        drain_hotkeys(&registered, &events, &wake);
        let downs = [mod_down(0), mod_down(1), mod_down(2), mod_down(3)];
        for i in 0..4 {
            if downs[i] && !taps[i].was_down {
                note_press(i, &bound, &mut taps, alt_down(), &events, &mod_taps, &wake);
            }
            taps[i].was_down = downs[i];
        }
        thread::sleep(Duration::from_millis(POLL_MS));
    }
}

fn register(hwnd: HWND, bound: &[Bound], errors: Option<&Sender<HotkeyError>>) -> Vec<(i32, Action)> {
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
        let id = (i + 1) as i32;
        let ok = unsafe { RegisterHotKey(hwnd, id, win_mods(mods), vk) };
        if ok != 0 {
            trace(&format!("reg ok id={id} vk={vk:#04x} mods={mods:#04x} action={}", b.action.id()));
            out.push((id, b.action));
        } else {
            let err = std::io::Error::last_os_error();
            trace(&format!("reg FAIL id={id} vk={vk:#04x} mods={mods:#04x} action={} err={err}", b.action.id()));
            if let Some(tx) = errors {
                let _ = tx.send(HotkeyError {
                    action_id: b.action.id().to_owned(),
                    trigger: b.trigger.to_id(),
                });
            }
        }
    }
    out
}

fn unregister(hwnd: HWND, registered: &[(i32, Action)]) {
    for (id, _) in registered {
        unsafe {
            UnregisterHotKey(hwnd, *id);
        }
    }
}

fn drain_hotkeys(
    registered: &[(i32, Action)],
    events: &Sender<HotkeyEvent>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let has = unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) };
        if has == 0 {
            break;
        }
        if msg.message == WM_HOTKEY {
            dispatch_hotkey(msg.wParam as i32, registered, alt_down(), events, wake);
        }
    }
}

fn dispatch_hotkey(
    id: i32,
    registered: &[(i32, Action)],
    countdown: bool,
    events: &Sender<HotkeyEvent>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    let Some((_, action)) = registered.iter().find(|(i, _)| *i == id) else {
        return;
    };
    emit(*action, countdown && *action == Action::Capture, events, wake);
}

fn emit(action: Action, countdown: bool, events: &Sender<HotkeyEvent>, wake: &Arc<dyn Fn() + Send + Sync>) {
    trace(&format!("emit {action:?} countdown={countdown}"));
    if events.send(HotkeyEvent { action, countdown }).is_ok() {
        wake();
    }
}

#[derive(Clone, Copy, Default)]
struct Tap {
    was_down: bool,
    last_press: Option<Instant>,
}

fn note_press(
    index: usize,
    bound: &[Bound],
    taps: &mut [Tap; 4],
    alt_held: bool,
    events: &Sender<HotkeyEvent>,
    mod_taps: &Sender<u8>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    let tap = &mut taps[index];
    let now = Instant::now();
    let fire = tap.last_press.is_some_and(|prev| now.duration_since(prev).as_millis() <= DOUBLE_TAP_MS);
    if fire {
        tap.last_press = None;
        // 设置页录制需要原始双击修饰键，不管当前有没有绑定。
        emit_mod_tap(index, mod_taps);
        for b in bound {
            if let Trigger::DoubleMod(m) = b.trigger {
                if logical_mod(m) == index {
                    emit(
                        b.action,
                        b.action == Action::Capture && alt_held,
                        events,
                        wake,
                    );
                }
            }
        }
    } else {
        tap.last_press = Some(now);
    }
}

/// 逻辑修饰键下标 → 可落盘的修饰位。Windows 上 Ctrl 存 META（与默认双击 ⌘/Ctrl 一致）。
fn emit_mod_tap(index: usize, tx: &Sender<u8>) {
    let bits = match index {
        0 => padada_core::shortcut::MOD_META,
        1 => padada_core::shortcut::MOD_ALT,
        2 => padada_core::shortcut::MOD_SHIFT,
        _ => padada_core::shortcut::MOD_WIN,
    };
    let _ = tx.send(bits);
}

#[cfg(test)]
mod tap_tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn repeated_ctrl_capture_never_dispatches_clipboard_edit() {
        let mut settings = padada_core::settings::Settings::default();
        settings.shortcuts.insert(Action::EditClipboardImage.id().into(), "double:meta".into());
        settings.clamp();
        let (tx, rx) = channel();
        let (mod_taps, _taps) = channel();
        let mut hook = HookState {
            mods: ModBits::default(),
            bound: parse_bindings(&settings.shortcuts),
            taps: [Tap::default(); 4],
            events: tx,
            mod_taps,
            wake: Arc::new(|| {}),
        };
        for _ in 0..2 {
            for _ in 0..2 {
                hook.on_key(0xA2, true);
                hook.on_key(0xA2, false);
            }
            let actions: Vec<_> = rx.try_iter().map(|e| e.action).collect();
            assert_eq!(actions, vec![Action::Capture]);
        }
    }

    #[test]
    fn double_tap_reports_action_and_modifier_bits() {
        let (events_tx, events) = channel();
        let (taps_tx, taps) = channel();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let bound = vec![Bound {
            action: Action::Capture,
            trigger: Trigger::DoubleMod(padada_core::shortcut::MOD_META),
        }];
        let mut tap_state = [Tap::default(); 4];
        note_press(0, &bound, &mut tap_state, false, &events_tx, &taps_tx, &wake);
        note_press(0, &bound, &mut tap_state, false, &events_tx, &taps_tx, &wake);
        assert_eq!(
            taps.try_recv().ok(),
            Some(padada_core::shortcut::MOD_META),
            "双击修饰键应上报可录制位"
        );
        assert_eq!(events.try_recv().ok().map(|e| e.action), Some(Action::Capture));
    }

    #[test]
    fn double_win_reports_win_bit_even_without_binding() {
        let (events_tx, _events) = channel();
        let (taps_tx, taps) = channel();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let mut tap_state = [Tap::default(); 4];
        note_press(3, &[], &mut tap_state, false, &events_tx, &taps_tx, &wake);
        note_press(3, &[], &mut tap_state, false, &events_tx, &taps_tx, &wake);
        assert_eq!(taps.try_recv().ok(), Some(padada_core::shortcut::MOD_WIN));
    }

    #[test]
    fn rebound_capture_does_not_fire_on_double_ctrl() {
        let (events_tx, events) = channel();
        let (taps_tx, taps) = channel();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        // Capture 改成 F1 后，绑定里不再有 DoubleMod(Ctrl)。
        let bound = vec![Bound {
            action: Action::Capture,
            trigger: Trigger::parse("f1").unwrap(),
        }];
        let mut tap_state = [Tap::default(); 4];
        note_press(0, &bound, &mut tap_state, false, &events_tx, &taps_tx, &wake);
        note_press(0, &bound, &mut tap_state, false, &events_tx, &taps_tx, &wake);
        assert_eq!(taps.try_recv().ok(), Some(padada_core::shortcut::MOD_META));
        assert!(events.try_recv().is_err(), "改绑 F1 后双击 Ctrl 不应触发截图");
    }
}
