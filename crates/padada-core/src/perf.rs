//! 唤起延迟轨迹：一次「双击 Ctrl → 首帧交给合成器」的分段记录。
//!
//! # 为什么要有它
//!
//! 用户反馈的卡顿是**偶发**的（"偶尔半天才出来"）。平均值会把 1 次 800ms 的
//! 抖动摊成看不出来的噪声，所以这里保留**每一次**的分段，并按
//! 「触发 → 交给合成器」排序取出最慢的几次。
//!
//! # 边界
//!
//! 本模块是纯数据 + 纯统计：不读时钟、不写文件、不认识任何平台 API。
//! 时间戳由调用方（padada-app::app::timing）用同一个单调时钟给出，
//! 因此「相对触发点的偏移」「相邻两段的差」只有这一份实现，报告与写入不会各算一套。
//!
//! 单位：结构里的时间戳一律**纳秒**（同一进程单调时钟），对外展示一律**毫秒**。

use serde::{Deserialize, Serialize};

/// 一条轨迹最多 9 个阶段。新增阶段只能往**末尾**加，否则旧轨迹文件会错位。
pub const STAGE_COUNT: usize = 9;

/// 轨迹阶段，顺序就是一次唤起的真实顺序。
///
/// Hotkey 是触发点（第二次 Ctrl 被热键线程认出来那一刻），其余都是
/// **距触发点的累计时刻**；报告里显示的是「与上一段之差」。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(usize)]
pub enum Stage {
    /// 热键线程认定这是一次双击手势。
    Hotkey = 0,
    /// 重绘请求已投递给事件循环（winit 的唤醒点）。
    Enqueued,
    /// 主线程开始跑这一帧（进入 App::ui）。
    Frame,
    /// 开始抓屏（调用平台后端之前）。
    CaptureStart,
    /// 抓屏返回（成功或失败）。
    CaptureEnd,
    /// 冻结帧纹理上传完成。
    Texture,
    /// 框选窗口已请求铺满目标屏（铺屏是异步的，这一笔只记「发出请求」）。
    WindowFill,
    /// 冻结画面这一帧的绘制内容构建完。
    FirstFrame,
    /// 这一帧已交给合成器（softbuffer present 返回）。
    Presented,
}

impl Stage {
    pub const ALL: [Stage; STAGE_COUNT] = [
        Stage::Hotkey,
        Stage::Enqueued,
        Stage::Frame,
        Stage::CaptureStart,
        Stage::CaptureEnd,
        Stage::Texture,
        Stage::WindowFill,
        Stage::FirstFrame,
        Stage::Presented,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// 机器可读名（写进轨迹文件，改名会破坏历史文件的可比性）。
    pub const fn name(self) -> &'static str {
        match self {
            Stage::Hotkey => "hotkey",
            Stage::Enqueued => "enqueued",
            Stage::Frame => "frame",
            Stage::CaptureStart => "capture_start",
            Stage::CaptureEnd => "capture_end",
            Stage::Texture => "texture",
            Stage::WindowFill => "window_fill",
            Stage::FirstFrame => "first_frame",
            Stage::Presented => "presented",
        }
    }

    /// 报告里给用户看的名字（「距上一段」的落点）。
    pub const fn label(self) -> &'static str {
        match self {
            Stage::Hotkey => "触发",
            Stage::Enqueued => "→ 事件入队",
            Stage::Frame => "→ 开始跑帧",
            Stage::CaptureStart => "→ 抓屏开始",
            Stage::CaptureEnd => "→ 抓屏返回",
            Stage::Texture => "→ 纹理就绪",
            Stage::WindowFill => "→ 请求铺屏",
            Stage::FirstFrame => "→ 首帧构建完",
            Stage::Presented => "→ 交给合成器",
        }
    }
}

/// 这条轨迹是怎么结束的。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// 已经在采样，但还没走到「交给合成器」（写盘时不会出现，防御用）。
    Pending,
    /// 完整走完：冻结画面交给合成器。
    Presented,
    /// 抓屏/显示器这一步失败，用户看到的是 toast，不是框选。
    CaptureFailed,
    /// 上一次还没走完，又被下一次手势取代（连按）。
    Superseded,
}

impl Outcome {
    pub const fn name(self) -> &'static str {
        match self {
            Outcome::Pending => "pending",
            Outcome::Presented => "presented",
            Outcome::CaptureFailed => "capture-failed",
            Outcome::Superseded => "superseded",
        }
    }
}

/// 一次唤起的完整轨迹。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trace {
    /// 本次截图的编号（进程内从 1 递增）。
    pub id: u64,
    /// 触发时刻，纳秒，同一进程单调时钟的绝对值。
    pub trigger_ns: u64,
    /// 各阶段的累计时刻（与 trigger_ns 同一时钟）；None = 没走到。
    pub stages: [Option<u64>; STAGE_COUNT],
    /// 这次像素走的抓屏后端（"dxgi" / "gdi" / "xcap" / "virtual"）。
    #[serde(default)]
    pub backend: Option<String>,
    /// 首选后端这次为什么回退（"stale" / "black-frame" / ...），没回退就是 None。
    #[serde(default)]
    pub fallback: Option<String>,
    /// 失败原因（CaptureFailed 时才有）。
    #[serde(default)]
    pub error: Option<String>,
    pub outcome: Outcome,
}

impl Trace {
    pub fn new(id: u64, trigger_ns: u64) -> Self {
        Self {
            id,
            trigger_ns,
            stages: [None; STAGE_COUNT],
            backend: None,
            fallback: None,
            error: None,
            outcome: Outcome::Pending,
        }
    }

    /// 打一个点。重复打同一个阶段、或时间戳早于触发点，都按「忽略」处理，
    /// 这样并发线程偶尔乱序也不会把报告算成负耗时。
    pub fn mark(&mut self, stage: Stage, at_ns: u64) {
        let slot = &mut self.stages[stage.index()];
        if slot.is_none() && at_ns >= self.trigger_ns {
            *slot = Some(at_ns);
        }
    }

    pub fn at(&self, stage: Stage) -> Option<u64> {
        self.stages[stage.index()]
    }

    /// 该阶段距触发点多少毫秒（没走到就返回 None）。
    pub fn since_trigger_ms(&self, stage: Stage) -> Option<f64> {
        self.at(stage)
            .map(|t| (t.saturating_sub(self.trigger_ns)) as f64 / 1e6)
    }

    /// 该阶段距**上一个已记录的阶段**多少毫秒。
    ///
    /// 报告里的每一行都是这个口径：写着「→ 抓屏返回 771.2」的那一段，
    /// 表示抓屏本身耗时 771.2ms，而不是「距触发 771.2ms」。
    /// 中间有阶段缺失（比如失败路径没有纹理上传）时，差值是跨过缺口算的，
    /// 缺口本身可以用 missing_stages 看出来。
    pub fn gap_ms(&self, stage: Stage) -> Option<f64> {
        let at = self.at(stage)?;
        let prev = Stage::ALL
            .iter()
            .take(stage.index())
            .rev()
            .find_map(|s| self.at(*s))?;
        Some((at.saturating_sub(prev)) as f64 / 1e6)
    }

    /// 整条轨迹：触发 → 最后一个已记录的阶段。
    pub fn total_ms(&self) -> Option<f64> {
        let last = Stage::ALL.iter().rev().find_map(|s| self.at(*s))?;
        Some((last.saturating_sub(self.trigger_ns)) as f64 / 1e6)
    }

    /// 这条轨迹没走到的阶段（报告/排查时一眼能看出断在哪）。
    pub fn missing_stages(&self) -> Vec<Stage> {
        Stage::ALL
            .iter()
            .copied()
            .filter(|s| self.at(*s).is_none())
            .collect()
    }

    /// 一行 JSON（轨迹文件的格式：一行一条，追加写，进程崩溃也不丢已完成的）。
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// 解析轨迹文件里的一行；坏行返回 None，由调用方计数跳过。
    pub fn from_json(line: &str) -> Option<Self> {
        serde_json::from_str(line.trim()).ok()
    }
}

/// 一列样本的统计量（毫秒）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub count: usize,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

/// 轨迹文件的汇总。
#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub total: usize,
    pub presented: usize,
    pub capture_failed: usize,
    pub superseded: usize,
    /// 每个「段」的耗时分布（Hotkey 不参与：它恒为 0）。
    pub stages: Vec<(Stage, Stats)>,
    /// 总耗时最慢的几条，**最慢在前**。
    pub slowest: Vec<Trace>,
}

/// 位置分位（sorted 必须已升序）。
///
/// 取 (n-1) * p **向下取整**的位置：样本只有 1 条时任何分位都等于那一条，
/// p 再大也不会落到不存在的下标上；两条样本时中位数取较小那条（不做插值），
/// 与"最慢的若干次里第 k 慢"这种读法一致。
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let pos = ((sorted.len() - 1) as f64 * p.clamp(0.0, 1.0)).floor() as usize;
    sorted[pos.min(sorted.len() - 1)]
}

fn stats_of(mut values: Vec<f64>) -> Stats {
    if values.is_empty() {
        return Stats::default();
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Stats {
        count: values.len(),
        p50: percentile(&values, 0.50),
        p95: percentile(&values, 0.95),
        p99: percentile(&values, 0.99),
        max: *values.last().unwrap_or(&0.0),
    }
}

/// 汇总一批轨迹：计数、每段分布、最慢 keep_slowest 条。
///
/// keep_slowest 传 0 表示不要慢例（只要分布时用）。
pub fn summarize(traces: &[Trace], keep_slowest: usize) -> Summary {
    let mut out = Summary {
        total: traces.len(),
        ..Summary::default()
    };
    for t in traces {
        match t.outcome {
            Outcome::Presented => out.presented += 1,
            Outcome::CaptureFailed => out.capture_failed += 1,
            Outcome::Superseded => out.superseded += 1,
            Outcome::Pending => {}
        }
    }
    for stage in Stage::ALL.iter().copied().filter(|s| *s != Stage::Hotkey) {
        let values: Vec<f64> = traces.iter().filter_map(|t| t.gap_ms(stage)).collect();
        if !values.is_empty() {
            out.stages.push((stage, stats_of(values)));
        }
    }
    let mut ranked: Vec<Trace> = traces
        .iter()
        .filter(|t| t.total_ms().is_some())
        .cloned()
        .collect();
    ranked.sort_by(|a, b| {
        b.total_ms()
            .partial_cmp(&a.total_ms())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    ranked.truncate(keep_slowest);
    out.slowest = ranked;
    out
}

/// 报告文本。列宽固定，方便直接贴进 issue/对话做 A/B 对比。
pub fn format_report(summary: &Summary) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "共 {} 次：presented {} / capture-failed {} / superseded {}\n",
        summary.total, summary.presented, summary.capture_failed, summary.superseded
    ));
    if summary.total == 0 {
        return s;
    }
    s.push_str(&format!(
        "{:<16}{:>6}{:>10}{:>10}{:>10}{:>10}\n",
        "阶段", "次数", "p50", "p95", "p99", "max"
    ));
    for (stage, st) in &summary.stages {
        s.push_str(&format!(
            "{:<16}{:>6}{:>10.2}{:>10.2}{:>10.2}{:>10.2}\n",
            stage.label(),
            st.count,
            st.p50,
            st.p95,
            st.p99,
            st.max
        ));
    }
    if !summary.slowest.is_empty() {
        s.push_str("最慢的几次（每条一行，单位 ms，均为「距上一段」）：\n");
        for t in &summary.slowest {
            let gaps: Vec<String> = Stage::ALL
                .iter()
                .copied()
                .filter(|s| *s != Stage::Hotkey)
                .filter_map(|s| {
                    t.gap_ms(s)
                        .map(|ms| format!("{} {ms:.1}", s.label().trim_start_matches("→ ")))
                })
                .collect();
            let mut tags = String::new();
            if let Some(b) = &t.backend {
                tags.push_str(&format!(" backend={b}"));
            }
            if let Some(f) = &t.fallback {
                tags.push_str(&format!(" fallback={f}"));
            }
            if let Some(e) = &t.error {
                tags.push_str(&format!(" error={e}"));
            }
            s.push_str(&format!(
                "#{:<4} {:>9.1}  {}{}\n",
                t.id,
                t.total_ms().unwrap_or(0.0),
                gaps.join(" | "),
                tags
            ));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: f64) -> u64 {
        (v * 1e6) as u64
    }

    /// 一条「典型」轨迹：触发 0ms、1.25ms 开始跑帧、3.30ms 抓屏返回、40ms 交给合成器。
    fn sample(id: u64) -> Trace {
        let base = 1_000_000_000u64;
        let mut t = Trace::new(id, base);
        t.mark(Stage::Hotkey, base);
        t.mark(Stage::Enqueued, base + ms(0.05));
        t.mark(Stage::Frame, base + ms(1.25));
        t.mark(Stage::CaptureStart, base + ms(1.30));
        t.mark(Stage::CaptureEnd, base + ms(3.30));
        t.mark(Stage::Texture, base + ms(18.0));
        t.mark(Stage::WindowFill, base + ms(18.5));
        t.mark(Stage::FirstFrame, base + ms(22.0));
        t.mark(Stage::Presented, base + ms(40.0));
        t.outcome = Outcome::Presented;
        t
    }

    #[test]
    fn gaps_are_measured_from_the_previous_recorded_stage() {
        let t = sample(1);
        assert!((t.gap_ms(Stage::Frame).unwrap() - 1.20).abs() < 1e-6);
        assert!((t.gap_ms(Stage::CaptureStart).unwrap() - 0.05).abs() < 1e-6);
        // 抓屏返回 − 抓屏开始 = 2.0ms（不是距触发点的 3.30ms）
        assert!((t.gap_ms(Stage::CaptureEnd).unwrap() - 2.0).abs() < 1e-6);
        assert!((t.total_ms().unwrap() - 40.0).abs() < 1e-6);
    }

    #[test]
    fn a_missing_stage_is_not_counted_as_zero() {
        let mut t = sample(1);
        for s in [
            Stage::Texture,
            Stage::WindowFill,
            Stage::FirstFrame,
            Stage::Presented,
        ] {
            t.stages[s.index()] = None;
        }
        assert_eq!(t.gap_ms(Stage::Texture), None);
        assert_eq!(t.missing_stages().len(), 4);
        // 总耗时退回到最后一个真正发生的阶段
        assert!((t.total_ms().unwrap() - 3.30).abs() < 1e-6);
    }

    #[test]
    fn marks_are_idempotent_and_never_go_back_in_time() {
        let mut t = Trace::new(7, 5_000);
        t.mark(Stage::Frame, 4_000); // 早于触发点：拒绝
        assert_eq!(t.at(Stage::Frame), None);
        t.mark(Stage::Frame, 6_000);
        t.mark(Stage::Frame, 9_999); // 重复：保留第一笔
        assert_eq!(t.at(Stage::Frame), Some(6_000));
    }

    #[test]
    fn percentile_is_defined_for_tiny_samples() {
        assert_eq!(percentile(&[], 0.99), 0.0);
        assert_eq!(percentile(&[7.0], 0.99), 7.0);
        assert_eq!(percentile(&[1.0, 2.0], 0.50), 1.0);
        assert_eq!(percentile(&[1.0, 2.0], 1.00), 2.0);
        let v: Vec<f64> = (1..=100).map(|i| i as f64).collect();
        assert!((percentile(&v, 0.95) - 95.0).abs() < 1e-9);
        assert!((percentile(&v, 0.99) - 99.0).abs() < 1e-9);
    }

    #[test]
    fn summarize_counts_outcomes_and_ranks_the_slowest_first() {
        let mut slow = sample(2);
        // mark 是幂等的：要把 sample 里已有的 Presented 先清掉，才能改写成 800ms。
        slow.stages[Stage::Presented.index()] = None;
        slow.mark(Stage::Presented, 1_000_000_000 + ms(800.0));
        let mut failed = Trace::new(3, 1_000_000_000);
        failed.mark(Stage::Hotkey, 1_000_000_000);
        failed.mark(Stage::CaptureEnd, 1_000_000_000 + ms(5.0));
        failed.outcome = Outcome::CaptureFailed;
        failed.error = Some("capture".into());
        let mut superseded = Trace::new(4, 1_000_000_000);
        superseded.outcome = Outcome::Superseded;

        let s = summarize(&[sample(1), slow, failed, superseded], 2);
        assert_eq!(s.total, 4);
        assert_eq!((s.presented, s.capture_failed, s.superseded), (2, 1, 1));
        assert_eq!(s.slowest.len(), 2);
        assert_eq!(s.slowest[0].id, 2);
        assert_eq!(s.slowest[1].id, 1);
        // 失败轨迹没有 Presented 段，不计入那一段的样本
        let presented = s
            .stages
            .iter()
            .find(|(stage, _)| *stage == Stage::Presented)
            .expect("presented 段");
        assert_eq!(presented.1.count, 2);
    }

    #[test]
    fn trace_roundtrips_through_json() {
        let mut t = sample(9);
        t.backend = Some("dxgi".into());
        t.fallback = Some("stale".into());
        let line = t.to_json();
        let back = Trace::from_json(&line).expect("能解析");
        assert_eq!(back.id, 9);
        assert_eq!(back.backend.as_deref(), Some("dxgi"));
        assert_eq!(back.outcome, Outcome::Presented);
        assert_eq!(back.stages, t.stages);
        assert!(Trace::from_json("not json").is_none());
    }

    #[test]
    fn report_lists_every_stage_and_the_slowest_with_tags() {
        let mut t = sample(5);
        t.backend = Some("gdi".into());
        t.fallback = Some("black-frame".into());
        let text = format_report(&summarize(&[t], 5));
        assert!(text.contains("presented 1"));
        assert!(text.contains("→ 抓屏返回"));
        assert!(text.contains("backend=gdi"));
        assert!(text.contains("fallback=black-frame"));
    }
}
