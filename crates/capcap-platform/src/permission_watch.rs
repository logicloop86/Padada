//! 权限状态的**异步**观察者。
//!
//! # 为什么必须异步
//!
//! macOS 上三项授权状态都是同步 XPC 到 `tccd` 的调用：
//! - `AXIsProcessTrusted()`
//! - `CGPreflightScreenCaptureAccess()`
//! - `-[AVCaptureDevice authorizationStatusForMediaType:]`
//!
//! 实测三者合计 **21.5ms**（见 `--bench` 探针：调用时 cpu p50=21.6ms / fps 37，
//! 换成常量后 cpu p50=0.10ms / fps 82，差 216 倍）。
//!
//! 也就是说：界面"卡"跟绘制一点关系都没有（绘制本身 0.1ms），
//! 全是主线程被 tccd 往返堵住。而且这个查询原来写在 `view_settings` 顶部，
//! **所有页面每帧都查**，所以「关于」这种几乎没有内容的页也一样卡。
//!
//! 结论定死两条：
//! 1. 权限查询永不进 UI 帧；只允许在这个后台线程里发生。
//! 2. 上层读的永远是缓存，`poll()` 是非阻塞的 channel 试探，成本可忽略。

use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use crate::{PermissionKind, PermissionState};

/// 三项权限的状态数组长度（顺序同 [`PermissionKind::ALL`]）。
pub const PERMISSION_COUNT: usize = PermissionKind::ALL.len();

/// 权限状态的缓存 + 后台刷新。
///
/// 用法：`request_if_stale(..)` 节流地发请求，`poll()` 每帧非阻塞收结果，
/// `latest()` 拿当前已知值。窗口被拖走、页面在滚动时都不会有任何阻塞。
pub struct PermissionWatch {
    /// 请求通道。线程死了就置 `None`，之后所有 `request` 自动变成无操作。
    req: Option<Sender<()>>,
    res: Receiver<[PermissionState; PERMISSION_COUNT]>,
    latest: [PermissionState; PERMISSION_COUNT],
    last_request: Option<Instant>,
}

impl PermissionWatch {
    /// 启动观察者并立刻查一次（首次的值在几十毫秒后到位，期间读到 `NotDetermined`）。
    pub fn spawn() -> Self {
        let (req, req_rx) = channel::<()>();
        let (res, res_rx) = channel::<[PermissionState; PERMISSION_COUNT]>();

        // 线程名带上前缀，`sample` / Instruments 里一眼能认出是谁在问 tccd。
        let spawned = std::thread::Builder::new()
            .name("padada-permission".into())
            .spawn(move || {
                while req_rx.recv().is_ok() {
                    let states = crate::permission::permission_states();
                    if res.send(states).is_err() {
                        break;
                    }
                }
            })
            .is_ok();

        let mut w = Self {
            req: spawned.then_some(req),
            res: res_rx,
            latest: [PermissionState::NotDetermined; PERMISSION_COUNT],
            last_request: None,
        };
        w.request();
        w
    }

    /// 立刻排一次查询（非阻塞，只是往通道塞一个消息）。
    pub fn request(&mut self) {
        if let Some(tx) = &self.req {
            if tx.send(()).is_err() {
                self.req = None;
            }
        }
        self.last_request = Some(Instant::now());
    }

    /// 距上次请求超过 `interval` 才排新的。
    ///
    /// 为什么还要节流：虽然不阻塞 UI，但无限速地刷会让后台线程一直占 tccd，
    /// 白耗电；权限状态本来就是"用户去系统设置改完才会变"的低频事件。
    pub fn request_if_stale(&mut self, interval: Duration) {
        if self.last_request.is_none_or(|t| t.elapsed() >= interval) {
            self.request();
        }
    }

    /// 收取后台结果。返回 `true` 表示这次读到了新值（可用它决定是否重绘）。
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        loop {
            match self.res.try_recv() {
                Ok(v) => {
                    changed |= v != self.latest;
                    self.latest = v;
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        changed
    }

    /// 当前已知状态（可能是上一次查询的结果）。
    pub fn latest(&self) -> [PermissionState; PERMISSION_COUNT] {
        self.latest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 未查询到结果前必须给出"未知"，不能假装"已授权"——那会让用户
    /// 以为权限没问题，抓屏失败时找不到原因。
    #[test]
    fn fresh_watch_reports_not_determined_before_first_result() {
        let w = PermissionWatch {
            req: None,
            res: channel().1,
            latest: [PermissionState::NotDetermined; PERMISSION_COUNT],
            last_request: None,
        };
        assert!(w.latest().iter().all(|s| *s == PermissionState::NotDetermined));
    }

    /// `request_if_stale` 必须真的节流：刚请求过就不再发。
    #[test]
    fn request_if_stale_throttles() {
        let (req, req_rx) = channel::<()>();
        let mut w = PermissionWatch {
            req: Some(req),
            res: channel().1,
            latest: [PermissionState::NotDetermined; PERMISSION_COUNT],
            last_request: None,
        };
        w.request_if_stale(Duration::from_secs(60));
        assert!(req_rx.try_recv().is_ok(), "首次应当发出请求");
        w.request_if_stale(Duration::from_secs(60));
        assert!(req_rx.try_recv().is_err(), "未过期不许再发");
    }
}
