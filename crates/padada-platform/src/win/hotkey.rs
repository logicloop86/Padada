//! 全局快捷键（Windows）：`RegisterHotKey` + 修饰键的 Raw Input。
//!
//! 普通快捷键由系统投递 `WM_HOTKEY`。双击 Ctrl 没有对应的系统热键，
//! 以前用 `GetAsyncKeyState` 每 15ms 轮询，空闲时线程无法睡眠。
//! 现在键盘事件经 `WM_INPUT` 进来，线程阻塞在 `GetMessage` 上，没按键就不醒。
//!
//! 不用低层键盘钩子：Raw Input 带 `RIDEV_INPUTSINK`、不带 `NOLEGACY`，
//! 只旁路观察，按键照常送给前台程序。注册失败时退回 15ms 轮询，双击不会丢。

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
use windows_sys::Win32::UI::Input::{
    GetRegisteredRawInputDevices, RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK,
};

mod keys;
use keys::{alt_down, logical_mod, mod_down, vk_for, win_mods, ModBits};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PeekMessageW, PostMessageW,
    RegisterClassW, SetTimer, TranslateMessage, MSG, PM_REMOVE, WM_HOTKEY, WM_INPUT, WM_TIMER,
    WNDCLASSW,
};

use crate::api::{HotkeyBackend, HotkeyControl, HotkeyEvent, HotkeyService};

const DOUBLE_TAP_MS: u128 = 420;
const POLL_MS: u64 = 15;
/// 设置页改完绑定后，踢醒阻塞的消息循环。
const WM_RELOAD: u32 = 0x8002;
/// 键盘 Raw Input 的归属守卫（见 `reclaim_keyboard`）。
const GUARD_TIMER: usize = 0x8001;
/// 归属确认间隔。winit 可能在热键线程启动后再把键盘 Raw Input 注册到自己的窗口，
/// 而 Raw Input 是进程级、后注册覆盖先注册：确认间隔越长，「首击丢失」的窗口越大。
/// 500ms 下每秒只查 2 次注册表，开销可忽略；实测首帧后 70ms 内即拿到归属。
const GUARD_MS: u32 = 500;
const RI_KEY_BREAK: u16 = 1;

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
        let (events_tx, events) = channel::<HotkeyEvent>();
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
            .spawn(move || run(initial, updates, events_tx, wake, slot))
            .ok();
        HotkeyService {
            control: HotkeyControl::with_kick(updates_tx, kick),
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
    wake: Arc<dyn Fn() + Send + Sync>,
    slot: Arc<AtomicIsize>,
) {
    let hwnd = unsafe { create_window() };
    trace(&format!("create_window hwnd={hwnd:?}"));
    if hwnd.is_null() || !register_raw_input(hwnd) {
        trace("register_raw_input failed -> polling");
        run_polling(initial, updates, events, wake);
        return;
    }
    trace(&format!("registered, owns={}", owns_keyboard(hwnd)));
    // 键盘 Raw Input 是**进程级**注册，后注册的覆盖先注册的：winit 建事件循环时会
    // 把键盘注册到它自己的窗口上（它只处理鼠标/设备事件，键盘根本用不到），
    // 于是本窗口从此收不到 WM_INPUT，双击 Ctrl 静默失效。启动时校正一次，
    // 之后由 GUARD_TIMER 定期确认归属；被抢走就再抢回来。
    reclaim_keyboard(hwnd);
    unsafe { SetTimer(hwnd, GUARD_TIMER, GUARD_MS, None) };
    slot.store(hwnd as isize, Ordering::Release);
    let mut bound = parse_bindings(&initial);
    let mut registered = register(hwnd, &bound);
    let mut taps = [Tap::default(); 4];
    let mut mods = ModBits::default();
    // 窗口句柄公布之前到达的重绑定，在进入阻塞之前先消化掉。
    apply_updates(hwnd, &updates, &mut bound, &mut registered, &mut taps);

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let got = unsafe { GetMessageW(&mut msg, hwnd, 0, 0) };
        if got == 0 || got == -1 {
            break;
        }
        if msg.message == WM_RELOAD {
            apply_updates(hwnd, &updates, &mut bound, &mut registered, &mut taps);
            continue;
        }
        if msg.message == WM_TIMER && msg.wParam == GUARD_TIMER {
            trace(&format!("guard tick owns={}", owns_keyboard(hwnd)));
            reclaim_keyboard(hwnd);
            continue;
        }
        if msg.message == WM_HOTKEY {
            trace(&format!("wm_hotkey id={}", msg.wParam));
            dispatch_hotkey(msg.wParam as i32, &registered, mods.down(1), &events, &wake);
            continue;
        }
        if msg.message == WM_INPUT {
            if let Some(edge) = mods.on_input(msg.lParam) {
                trace(&format!("mod edge {edge}"));
                on_mod_edge(edge, &bound, &mut taps, mods.down(1), &events, &wake);
            }
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    unregister(hwnd, &registered);
}

fn apply_updates(
    hwnd: HWND,
    updates: &Receiver<BTreeMap<String, String>>,
    bound: &mut Vec<Bound>,
    registered: &mut Vec<(i32, Action)>,
    taps: &mut [Tap; 4],
) {
    let mut latest = None;
    while let Ok(next) = updates.try_recv() {
        latest = Some(next);
    }
    let Some(next) = latest else {
        return;
    };
    unregister(hwnd, registered);
    *bound = parse_bindings(&next);
    *registered = register(hwnd, bound);
    *taps = [Tap::default(); 4];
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

/// 系统当前把「键盘 Raw Input」投给哪个窗口。没有这一项时返回 None。
fn keyboard_target(devices: &[RAWINPUTDEVICE]) -> Option<HWND> {
    devices
        .iter()
        .find(|d| d.usUsagePage == 0x01 && d.usUsage == 0x06)
        .map(|d| d.hwndTarget)
}

/// 键盘 Raw Input 是否还挂在 hwnd 上。
fn owns_keyboard(hwnd: HWND) -> bool {
    let size = std::mem::size_of::<RAWINPUTDEVICE>() as u32;
    let mut count = 0u32;
    unsafe { GetRegisteredRawInputDevices(std::ptr::null_mut(), &mut count, size) };
    // 正常只有「鼠标 + 键盘」两条；数量离谱就当查询失败，宁可不抢也不要乱注册。
    if count == 0 || count > 64 {
        return false;
    }
    let blank = RAWINPUTDEVICE {
        usUsagePage: 0,
        usUsage: 0,
        dwFlags: 0,
        hwndTarget: std::ptr::null_mut(),
    };
    let mut buf = vec![blank; count as usize];
    let got = unsafe { GetRegisteredRawInputDevices(buf.as_mut_ptr(), &mut count, size) };
    if got == u32::MAX || got == 0 || got as usize > buf.len() {
        return false;
    }
    keyboard_target(&buf[..got as usize]) == Some(hwnd)
}

/// 把键盘 Raw Input 抢回本窗口；本来就在我们这儿就什么都不做。
fn reclaim_keyboard(hwnd: HWND) {
    if owns_keyboard(hwnd) {
        return;
    }
    if !register_raw_input(hwnd) {
        return;
    }
    trace(&format!("键盘 Raw Input 曾被别的窗口接管，已重新注册到 {hwnd:?}"));
}

fn register_raw_input(hwnd: HWND) -> bool {
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x06,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    unsafe { RegisterRawInputDevices(&device, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) != 0 }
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
        // 必须是**桌面上的顶层窗口**：RIDEV_INPUTSINK 不会把 WM_INPUT 投给
        // message-only 窗口（HWND_MESSAGE）——上一版就是这里让人以为"热键失效"。
        // 无父窗口 + 不 ShowWindow：不可见、不进任务栏、不抢焦点。
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        instance,
        std::ptr::null(),
    )
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Raw Input 不可用时的旧路径：15ms 轮询。功能保持，只是空闲 CPU 退回到改之前。
fn run_polling(
    initial: BTreeMap<String, String>,
    updates: Receiver<BTreeMap<String, String>>,
    events: Sender<HotkeyEvent>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let mut bound = parse_bindings(&initial);
    let mut registered = register(std::ptr::null_mut(), &bound);
    let mut taps = [Tap::default(); 4];
    loop {
        apply_updates(std::ptr::null_mut(), &updates, &mut bound, &mut registered, &mut taps);
        drain_hotkeys(&registered, &events, &wake);
        let downs = [mod_down(0), mod_down(1), mod_down(2), mod_down(3)];
        for i in 0..4 {
            if downs[i] && !taps[i].was_down {
                note_press(i, &bound, &mut taps, alt_down(), &events, &wake);
            }
            taps[i].was_down = downs[i];
        }
        thread::sleep(Duration::from_millis(POLL_MS));
    }
}

fn register(hwnd: HWND, bound: &[Bound]) -> Vec<(i32, Action)> {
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

fn on_mod_edge(
    index: usize,
    bound: &[Bound],
    taps: &mut [Tap; 4],
    alt_held: bool,
    events: &Sender<HotkeyEvent>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    note_press(index, bound, taps, alt_held, events, wake);
    taps[index].was_down = true;
}

fn note_press(
    index: usize,
    bound: &[Bound],
    taps: &mut [Tap; 4],
    alt_held: bool,
    events: &Sender<HotkeyEvent>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    let tap = &mut taps[index];
    let now = Instant::now();
    let fire = tap.last_press.is_some_and(|prev| now.duration_since(prev).as_millis() <= DOUBLE_TAP_MS);
    if fire {
        tap.last_press = None;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn device(page: u16, usage: u16, hwnd: isize) -> RAWINPUTDEVICE {
        RAWINPUTDEVICE {
            usUsagePage: page,
            usUsage: usage,
            dwFlags: 0,
            hwndTarget: hwnd as HWND,
        }
    }

    /// 注册表里同时有鼠标和键盘时，只认「通用桌面 / 键盘」那一条：
    /// 系统允许同一进程把鼠标和键盘分别投给不同窗口，认错就等于把热键挂到别人窗上。
    #[test]
    fn keyboard_target_picks_only_the_keyboard_entry() {
        let list = [device(0x01, 0x02, 0x1111), device(0x01, 0x06, 0x2222)];
        assert_eq!(keyboard_target(&list), Some(0x2222 as HWND));
    }

    #[test]
    fn keyboard_target_is_none_without_keyboard_entry() {
        let list = [device(0x01, 0x02, 0x1111)];
        assert_eq!(keyboard_target(&list), None);
        assert_eq!(keyboard_target(&[]), None);
    }
}