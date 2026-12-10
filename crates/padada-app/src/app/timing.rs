//! 唤起延迟探针：从「热键按到」到「冻结画面这一帧构建完」的分段耗时。
//!
//! 只在 PADADA_TIMING=1 时往 %TEMP%\padada-timing.log 追加一行一个阶段，
//! 全部以热键触达那一刻为 0。行格式：seq 阶段 毫秒，阶段依次是
//! wake → frame → capture → upload → fill → first。
//!
//! 存在的理由：这个项目的尾延迟（偶尔"半天才出来"）只能靠分段数字定位，
//! 平均值会把 1 次 800ms 的抖动摊成看不出来的噪声。

use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

static BASE: OnceLock<Instant> = OnceLock::new();
/// 本次唤醒的起点（相对 BASE 的毫秒）。0 表示这次进程还没有热键唤醒。
static WAKE_MS: AtomicU64 = AtomicU64::new(0);
static SEQ: AtomicU64 = AtomicU64::new(0);
static FRAME_LOGGED: AtomicBool = AtomicBool::new(false);
static FIRST_LOGGED: AtomicBool = AtomicBool::new(false);

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PADADA_TIMING").is_some())
}

fn now_ms() -> u64 {
    BASE.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn write(line: &str) {
    if !enabled() {
        return;
    }
    let path = std::env::temp_dir().join("padada-timing.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

/// 热键线程叫醒界面之前打点。返回本次唤醒的序号（从 1 开始）。
pub fn mark_wake() -> u64 {
    // 一次手势会连着叫两次（截图 + 复制都绑着双击 Ctrl），300ms 内算同一次，
    // 否则第二次会把起点往后推，各阶段毫秒就对不上了。
    if since_wake_ms() > 0 && since_wake_ms() < 300 {
        return seq();
    }
    let seq = SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    FRAME_LOGGED.store(false, Ordering::SeqCst);
    FIRST_LOGGED.store(false, Ordering::SeqCst);
    let at = now_ms();
    WAKE_MS.store(at.max(1), Ordering::SeqCst);
    write(&format!("{seq} wake 0"));
    seq
}

/// 本次唤醒距现在多少毫秒。没有待处理的唤醒时返回 0。
pub fn since_wake_ms() -> u64 {
    let at = WAKE_MS.load(Ordering::SeqCst);
    if at == 0 {
        return 0;
    }
    now_ms().saturating_sub(at)
}

fn seq() -> u64 {
    SEQ.load(Ordering::SeqCst)
}

/// 唤醒后的第一帧进入 ui() 时调用；每次唤醒只记一次。
pub fn begin_frame() {
    if since_wake_ms() == 0 || FRAME_LOGGED.swap(true, Ordering::SeqCst) {
        return;
    }
    write(&format!("{} frame {}", seq(), since_wake_ms()));
}

/// 阶段打点（capture / upload / fill 等）。
pub fn phase(name: &str) {
    if since_wake_ms() == 0 {
        return;
    }
    write(&format!("{} {name} {}", seq(), since_wake_ms()));
}

/// 冻结画面这一帧构建完成；每次唤醒只记一次。
pub fn first_frame() {
    if since_wake_ms() == 0 || FIRST_LOGGED.swap(true, Ordering::SeqCst) {
        return;
    }
    write(&format!("{} first {}", seq(), since_wake_ms()));
}
