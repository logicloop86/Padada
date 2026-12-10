//! 开发期唤起延迟探针（`--perf-probe=<n>`）：自动触发 n 次截图。
//!
//! # 为什么需要它
//!
//! P0 基线的验收要求「100 次触发都能关联到完整轨迹」。双击 Ctrl 走的是
//! **Raw Input**，而 `SendInput` / `keybd_event` 注入的按键只进系统消息队列、
//! 不产生 HID 报文，因此 **Raw Input 收不到注入的按键**（本机实测：一个刚注册
//! `RIDEV_INPUTSINK` 的探针窗口对注入的 Ctrl 收到 0 条 WM_INPUT）。
//! 换句话说，双击 Ctrl 无法用脚本按出来。
//!
//! 这个探针补上中间那一段：它在主线程里**按真实时序**依次做三件事——
//! ①记触发点并请求重绘（热键线程做的正是这两步）；
//! ②下一帧把 `HotkeyEvent::Capture` 交给 `handle_hotkey`（与热键事件到达后一样）；
//! ③HOLD 之后自动 Esc 退回托盘，再等下一个周期。
//!
//! 被跳过的只有「Raw Input 边沿 → 热键线程叫醒界面」这一段线程跳转（亚毫秒级）；
//! 抓屏、纹理上传、铺屏、首帧构建、present 全都走正式路径，也会被正式记录。
//!
//! 只在显式传参时生效，正常启动一个字节都不走。
//!
//! # 为什么要自己"续帧"
//!
//! 探针活在隐藏态，而这个应用是事件驱动的：没有输入就没有下一帧。
//! `request_repaint_after` 是**一次性**的，只排下一次；每次进 `run_perf_probe`
//! 都必须重新排一次，否则整个状态机会停在框选态再也不动（实测：只出 1 条轨迹）。

use std::time::{Duration, Instant};

use egui::Context;
use padada_core::shortcut::Action;
use padada_platform::hotkey::HotkeyEvent;

use super::{App, Mode};

/// 两次触发之间的间隔：框选画面就停留这么久再自动 Esc，
/// 足够走完「首帧呈现」，不必真等人看。
const INTERVAL_MS: u64 = 1000;
/// 状态机的续帧粒度：只在探针活着的时候有效。
const TICK_MS: u64 = 50;

pub(crate) struct PerfProbe {
    remaining: usize,
    /// 下一帧把热键事件交给 handle_hotkey（模拟"热键线程刚把事件塞进通道"）。
    deliver: bool,
    next_at: Instant,
}

impl PerfProbe {
    pub(crate) fn new(count: usize) -> Self {
        Self {
            remaining: count,
            deliver: false,
            next_at: Instant::now(),
        }
    }
}

impl App {
    /// 开发期入口：`--perf-probe=<n>`（n 次自动截图）。
    pub fn set_perf_probe(&mut self, count: usize) {
        self.perf_probe = (count > 0).then(|| PerfProbe::new(count));
    }

    /// 每个主线程帧开头调用一次；探针跑完后自身变成 None。
    pub(crate) fn run_perf_probe(&mut self, ctx: &Context) {
        let Some(mut probe) = self.perf_probe.take() else {
            return;
        };
        let now = Instant::now();

        // 探针还活着就永远排好下一次唤醒：事件驱动 + 隐藏态不会自己产生帧。
        ctx.request_repaint_after(Duration::from_millis(TICK_MS));

        // ① 上一帧已经记过触发点；这一帧把事件交给正式的热键处理路径。
        if probe.deliver {
            probe.deliver = false;
            self.perf_probe = Some(probe);
            self.handle_hotkey(
                ctx,
                HotkeyEvent {
                    action: Action::Capture,
                    countdown: false,
                },
            );
            return;
        }

        // ② 框选还开着：到点就 Esc 回托盘，等下一个周期。
        if matches!(self.mode, Mode::Capture | Mode::Countdown | Mode::Edit)
            && now >= probe.next_at
        {
            self.go_hidden(ctx);
            // 收起后立刻排下一次触发：节奏由"停留 INTERVAL_MS"决定，
            // 不能在这里再加一个间隔（那样一个周期会变成 2 秒）。
            probe.next_at = now;
            self.perf_probe = Some(probe);
            return;
        }

        // ③ 托盘态：到点就触发下一次。
        if self.mode == Mode::Hidden && now >= probe.next_at && probe.remaining > 0 {
            // 与热键线程一样：先记触发点，再请求重绘，最后记"事件已入队"。
            super::timing::on_hotkey();
            ctx.request_repaint();
            super::timing::on_enqueued();
            probe.remaining -= 1;
            probe.deliver = true;
            probe.next_at = now + Duration::from_millis(INTERVAL_MS);
            self.perf_probe = Some(probe);
            return;
        }

        // ④ 次数用完且已经收起：探针退场（最后的轨迹在 present 时已落盘）。
        if probe.remaining == 0 && self.mode == Mode::Hidden {
            return;
        }
        self.perf_probe = Some(probe);
    }
}
