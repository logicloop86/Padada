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
    /// 文字历史的原文（可直接复制纯文本）。
    #[serde(default)]
    pub text: Option<String>,
    /// 最近一次上传成功后的公开链接；None = 还没上传过。
    ///
    /// 只记录链接，不复制图片；删除链接记录时本地历史与图片都保留。
    #[serde(default)]
    pub link: Option<String>,
}

impl HistoryEntry {
    /// 2026-12-04 15:04
    pub fn time_label(&self) -> String {
        format_time(self.created_at)
    }
}

/// 按本地时区偏移格式化。`offset_secs` 由平台层给出（东八区 = 28800）。
///
/// 注：当前实现用当前偏移（每次打开设置时计算）；历史条目跨 DST 切换（如欧美）可能差 1 小时，
/// 中国无夏令时不受影响。需要精确历史时区时再引入平台本地时间转换。
pub fn format_time_offset(unix: u64, offset_secs: i64) -> String {
    let t = unix as i64 + offset_secs;
    if t < 0 {
        return "1970-01-01 00:00".to_owned();
    }
    format_time(t as u64)
}

/// 由公历年月日时分秒反推 Unix 秒（定位时区偏移用，不处理时区本身）。
pub fn unix_from_civil(y: i64, m: u32, d: u32, h: u32, mi: u32, s: u32) -> i64 {
    days_from_civil(y, m, d) * 86_400 + h as i64 * 3600 + mi as i64 * 60 + s as i64
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// 历史批量导出格式（另存）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExportFormat {
    #[default]
    Png,
    Jpeg,
}

impl ExportFormat {
    pub const ALL: [Self; 2] = [Self::Png, Self::Jpeg];

    pub fn id(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
        }
    }

    /// 写文件用的扩展名（不含点）。
    pub fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id() == id)
    }
}

#[cfg(test)]
mod export_format_tests {
    use super::ExportFormat;

    #[test]
    fn ids_and_extensions_are_stable() {
        for f in ExportFormat::ALL {
            let json = serde_json::to_string(&f).unwrap();
            assert_eq!(json, format!("\"{}\"", f.id()));
            assert_eq!(ExportFormat::from_id(f.id()), Some(f));
        }
        assert_eq!(ExportFormat::Png.ext(), "png");
        assert_eq!(ExportFormat::Jpeg.ext(), "jpg");
        assert_eq!(ExportFormat::default(), ExportFormat::Png);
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
#[cfg(test)]
mod time_offset_tests {
    use super::*;

    #[test]
    fn local_offset_formatting_is_consistent() {
        assert_eq!(unix_from_civil(1970, 1, 1, 0, 0, 0), 0);
        assert_eq!(unix_from_civil(2024, 3, 1, 12, 34, 0), 1709296440);
        assert_eq!(format_time_offset(0, 8 * 3600), "1970-01-01 08:00");
    }
}
