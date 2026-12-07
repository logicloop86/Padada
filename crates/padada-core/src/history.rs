//! 历史记录条目的数据结构（纯数据，不含文件路径策略）。

use serde::{Deserialize, Serialize};

/// 历史来源类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryKind {
    #[default]
    Screenshot,
    Text,
    Recording,
    File,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    /// unix 秒
    pub created_at: u64,
    pub width: u32,
    pub height: u32,
    /// 文件名（不含目录）
    pub image: String,
    pub thumb: String,
    /// 收藏：达到数量上限时优先保留。
    #[serde(default)]
    pub starred: bool,
    /// 最近一次使用时间（复制/提序）；旧数据为 0 时回退到 created_at。
    #[serde(default)]
    pub used_at: u64,
    /// 来源类型；旧索引默认截图。
    #[serde(default)]
    pub kind: HistoryKind,
    /// 文件历史的原始路径（仅 HistoryKind::File）。
    #[serde(default)]
    pub path: Option<String>,
}

impl HistoryEntry {
    /// 2026-12-04 15:04
    pub fn time_label(&self) -> String {
        format_time(self.created_at)
    }
}

pub fn format_time(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        y,
        m,
        d,
        secs / 3600,
        (secs % 3600) / 60
    )
}

/// Howard Hinnant 的 civil_from_days 算法。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}