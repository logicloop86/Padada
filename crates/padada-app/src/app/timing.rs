//! 唤起延迟轨迹探针（PADADA_PERF=1）。
//!
//! 一次「双击 Ctrl → 冻结画面交给合成器」切成 9 段（见 [padada_core::perf]），
//! 全部取自同一个单调时钟；一条完整轨迹写一行 JSON 到
//! %TEMP%\padada-perf.jsonl（可用 PADADA_PERF_FILE 指定别的文件）。
//! 汇总用 `padada --perf-report`：打印每段的 p50/p95/p99/max 和最慢 5 次。
//!
//! # 为什么不用日志行
//!
//! 以前的 padada-timing.log 是「一行一个阶段」，要人肉把同一次唤起的几行拼起来。
//! 一旦混进别的线程的日志、或者某次没走完，就再也拼不回去了。现在一次唤起 = 一条记录，
//! 编号、后端、回退原因、失败原因都在同一条里，`--perf-report` 直接给出分布。
//!
//! # 开销
//!
//! 关闭时（默认）每个钩子只读一个静态 bool / 原子变量就返回，**不加锁、不取时间**。
//! 每帧都会调用的只有 [on_frame_start] 与 [on_present]，两者都是「先看原子量」。
//! 打开后一次唤起写一行 JSON（~400 字节），与 30ms 级的抓屏相比可忽略。
//!
//! 采样开关刻意留在环境变量里：原版 padada 没有这一项，加进设置页会破坏
//! 「设置页与原版逐像素一致」。

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use padada_core::perf::{self, Outcome, Stage, Trace};

/// 同一次手势可能连着叫两次（截图 + 复制都绑着双击 Ctrl）：300ms 内算同一次。
const GESTURE_WINDOW_NS: u64 = 300 * 1_000_000;

/// 报告里保留几次慢例。
const KEEP_SLOWEST: usize = 5;

static ENABLED: OnceLock<bool> = OnceLock::new();
/// 进程级单调时钟原点：所有轨迹的时间戳都换算成「相对它」的纳秒。
static ORIGIN: OnceLock<Instant> = OnceLock::new();
/// 有一条轨迹还没走完。每帧钩子先看它，避免每帧加锁。
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// 「首帧已构建完、等这一帧交给合成器」。
static PRESENT_PENDING: AtomicBool = AtomicBool::new(false);
static STATE: OnceLock<Mutex<State>> = OnceLock::new();

#[derive(Default)]
struct State {
    next_id: u64,
    trace: Option<Trace>,
}

/// 采样开关：`PADADA_PERF` 或旧的 `PADADA_TIMING` 存在即打开，
/// 但显式写成 0 / false / off 时关闭——「关闭采样复跑」用的就是这一档。
pub fn enabled() -> bool {
    *ENABLED.get_or_init(|| {
        let value = std::env::var_os("PADADA_PERF")
            .or_else(|| std::env::var_os("PADADA_TIMING"));
        match value {
            Some(v) => {
                let text = v.to_string_lossy().trim().to_ascii_lowercase();
                !matches!(text.as_str(), "0" | "false" | "off" | "no")
            }
            None => false,
        }
    })
}

fn now_ns() -> u64 {
    ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let state = STATE.get_or_init(|| Mutex::new(State::default()));
    // 探针不该让程序因为一次中毒的锁崩掉：中毒就接着用里面的数据。
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

fn mark(stage: Stage, at_ns: u64) {
    with(|st| {
        if let Some(trace) = st.trace.as_mut() {
            trace.mark(stage, at_ns);
        }
    });
}

/// 轨迹文件位置（`PADADA_PERF_FILE` 可覆盖）。
pub fn default_trace_path() -> PathBuf {
    std::env::var_os("PADADA_PERF_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("padada-perf.jsonl"))
}

/// 热键线程判定「这是一次双击手势」时调用。
///
/// 300ms 内的第二声算同一次手势（截图与复制绑的是同一个双击 Ctrl），
/// 只把「事件入队」补上，不新开轨迹。
pub fn on_hotkey() -> u64 {
    if !enabled() {
        return 0;
    }
    let at = now_ns();
    let (abandoned, id) = with(|st| {
        if let Some(trace) = st.trace.as_ref() {
            if at.saturating_sub(trace.trigger_ns) < GESTURE_WINDOW_NS {
                return (None, trace.id);
            }
        }
        st.next_id += 1;
        let mut trace = Trace::new(st.next_id, at);
        trace.mark(Stage::Hotkey, at);
        (st.trace.replace(trace), st.next_id)
    });
    if let Some(mut trace) = abandoned {
        // 上一次还没走到「交给合成器」就被新一次取代：也要落盘，
        // 否则报告里的次数会比用户实际按的次数少。
        if trace.outcome == Outcome::Pending {
            trace.outcome = Outcome::Superseded;
        }
        flush(&trace);
    }
    ACTIVE.store(true, Ordering::Relaxed);
    id
}

/// 重绘请求已投递给事件循环（热键线程刚调用完 request_repaint）。
pub fn on_enqueued() {
    if !enabled() {
        return;
    }
    mark(Stage::Enqueued, now_ns());
}

/// 主线程开始跑这一帧。
pub fn on_frame_start() {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    mark(Stage::Frame, now_ns());
}

/// 即将调用平台抓屏。
pub fn on_capture_start() {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    mark(Stage::CaptureStart, now_ns());
}

/// 抓屏成功返回：记下这段耗时**和**这次走的后端/回退原因。
pub fn on_capture_end(backend: Option<&str>, fallback: Option<&str>) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let at = now_ns();
    with(|st| {
        if let Some(trace) = st.trace.as_mut() {
            trace.backend = backend.map(str::to_owned);
            trace.fallback = fallback.map(str::to_owned);
            trace.mark(Stage::CaptureEnd, at);
        }
    });
}

/// 抓屏失败（显示器失效 / 后端全挂）：记下原因，这条轨迹到此为止。
pub fn on_capture_failed(reason: &str) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let at = now_ns();
    let done = with(|st| {
        let trace = st.trace.as_mut()?;
        trace.error = Some(reason.to_owned());
        trace.mark(Stage::CaptureEnd, at);
        trace.outcome = Outcome::CaptureFailed;
        st.trace.take()
    });
    ACTIVE.store(false, Ordering::Relaxed);
    if let Some(trace) = done {
        flush(&trace);
    }
}

/// 冻结帧纹理上传完成。
pub fn on_texture_ready() {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    mark(Stage::Texture, now_ns());
}

/// 已请求把框选窗口铺满目标屏（铺屏本身是异步的）。
pub fn on_window_fill() {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    mark(Stage::WindowFill, now_ns());
}

/// 冻结画面这一帧的绘制内容构建完；下一次 present 就是「交给合成器」。
pub fn on_first_frame() {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    mark(Stage::FirstFrame, now_ns());
    PRESENT_PENDING.store(true, Ordering::Relaxed);
}

/// 一帧已交给合成器（softbuffer present 返回）。由外壳在每帧末尾调用。
pub fn on_present() {
    if !PRESENT_PENDING.swap(false, Ordering::Relaxed) {
        return;
    }
    let at = now_ns();
    let done = with(|st| {
        let trace = st.trace.as_mut()?;
        trace.mark(Stage::Presented, at);
        trace.outcome = Outcome::Presented;
        st.trace.take()
    });
    ACTIVE.store(false, Ordering::Relaxed);
    if let Some(trace) = done {
        flush(&trace);
    }
}

fn flush(trace: &Trace) {
    let line = trace.to_json();
    if line.is_empty() {
        return;
    }
    let path = default_trace_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(file, "{line}");
    }
}

/// 读轨迹文件并汇总；返回 (报告, 坏行数)。
pub fn read_report(path: &std::path::Path, keep_slowest: usize) -> std::io::Result<(String, usize)> {
    let text = std::fs::read_to_string(path)?;
    let mut traces = Vec::new();
    let mut bad = 0;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        match Trace::from_json(line) {
            Some(trace) => traces.push(trace),
            None => bad += 1,
        }
    }
    Ok((perf::format_report(&perf::summarize(&traces, keep_slowest)), bad))
}

/// `--perf-report` 的实现：打印到 stdout，并写一份到轨迹文件旁边的 .report.txt。
///
/// 发行版是 GUI 子系统、没有控制台，所以报告必须同时落盘，否则用户什么都拿不到。
pub fn print_report(path: &std::path::Path) -> bool {
    let (text, bad) = match read_report(path, KEEP_SLOWEST) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[perf] 读不到轨迹文件 {}：{e}", path.display());
            return false;
        }
    };
    let full = format!(
        "[perf] 轨迹文件 {}\n[perf] 坏行 {bad} 条\n{}",
        path.display(),
        text
    );
    print!("{full}");
    let _ = std::io::stdout().flush();
    let out = path.with_extension("report.txt");
    // 带 BOM 的 UTF-8：Windows 的记事本 / PowerShell 5.1 都按 UTF-8 读，
    // 不带 BOM 会被当成 ANSI，中文全变乱码（实测）。
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(full.as_bytes());
    if std::fs::write(&out, bytes).is_ok() {
        eprintln!("[perf] 报告已写入 {}", out.display());
    }
    true
}
