//! 日志时间前缀与缺字段文案。

use crate::i18n::Lang;

/// 日志一行的时间前缀，形如 `[02:45:28]`。传入当天已过的秒数即可。
pub fn log_stamp(secs_of_day: u32) -> String {
    format!(
        "[{:02}:{:02}:{:02}]",
        secs_of_day / 3600,
        (secs_of_day / 60) % 60,
        secs_of_day % 60
    )
}

/// 把 app 层注入的 `HH:MM:SS` 包成日志前缀 `[HH:MM:SS]`。
///
/// 时钟由平台层查（UI 层不许碰系统时间），这里只做括号包装，
/// 免得 UI 里出现字符串拼接的第二种写法。
pub fn log_stamp_of(hms: &str) -> String {
    format!("[{hms}]")
}

/// 「缺少必填字段: a, b, c」——真机日志原文。
pub fn missing_line(lang: Lang, missing: &[&str]) -> String {
    let joined = missing.join(", ");
    match lang {
        Lang::Zh => format!("缺少必填字段: {joined}"),
        Lang::En => format!("Missing required fields: {joined}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_missing_line_is_utf8_not_mojibake() {
        let s = missing_line(Lang::Zh, &["SecretKey"]);
        assert_eq!(s, "缺少必填字段: SecretKey");
        assert!(s.as_bytes().windows(3).any(|w| w == "缺".as_bytes()));
    }
}
