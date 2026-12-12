//! 录制计时（与录制线程/窗口解耦，便于单测）。

use std::time::Duration;

/// 实际录制时长：墙钟减去已结束和正在进行的暂停段。
pub(super) fn effective_elapsed(
    wall: Duration,
    paused_total: Duration,
    paused_now: Option<Duration>,
) -> Duration {
    wall.saturating_sub(paused_total + paused_now.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::effective_elapsed;
    use std::time::Duration;

    #[test]
    fn pause_excludes_paused_span_from_timer() {
        let wall = Duration::from_secs(10);
        assert_eq!(effective_elapsed(wall, Duration::ZERO, None), wall);
        assert_eq!(
            effective_elapsed(wall, Duration::from_secs(3), None),
            Duration::from_secs(7)
        );
        // 正在暂停：墙钟继续走，显示仍停在暂停那一刻。
        assert_eq!(
            effective_elapsed(wall, Duration::from_secs(3), Some(Duration::from_secs(2))),
            Duration::from_secs(5)
        );
    }
}
