//! 敏感信息识别：给「一键自动打码」用的纯文本规则。
//!
//! 只认常见凭证字段，不追求全量 PII：手机号、长订单号/流水号、身份证、
//! 邮箱、收货地址行。命中后由 app 层把对应 OCR 行框转成马赛克标注。

use crate::geometry::Rect;

/// 一条 OCR 识别行（文字 + 可选像素框）。
#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub text: String,
    /// 图片像素坐标；平台不提供词框时为 None（无法打码）。
    pub rect: Option<Rect>,
}

/// 命中类别（用于 Toast 计数说明，不参与匹配强弱）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SensitiveKind {
    Phone,
    OrderNumber,
    IdCard,
    Email,
    Address,
}

/// 单行是否命中敏感信息。
pub fn classify(text: &str) -> Option<SensitiveKind> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_lowercase();
    if id_card_run(t) {
        return Some(SensitiveKind::IdCard);
    }
    if lower.contains('@') && lower.contains('.') && looks_like_email(&lower) {
        return Some(SensitiveKind::Email);
    }
    if is_phone(t) {
        return Some(SensitiveKind::Phone);
    }
    if has_digit_run(t, 12) {
        return Some(SensitiveKind::OrderNumber);
    }
    if address_line(t) {
        return Some(SensitiveKind::Address);
    }
    None
}

/// 从一批 OCR 行里取出「需要打码」的框（只有带 bbox 的行才返回）。
pub fn mask_rects(lines: &[TextBox]) -> Vec<Rect> {
    lines
        .iter()
        .filter(|l| classify(&l.text).is_some())
        .filter_map(|l| l.rect)
        .filter(|r| r.w > 1.0 && r.h > 1.0)
        .collect()
}

fn has_digit_run(text: &str, n: usize) -> bool {
    let mut run = 0usize;
    for c in text.chars() {
        if c.is_ascii_digit() {
            run += 1;
            if run >= n {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

/// 手机号：连续 11 位且 1[3-9] 开头；或整行 11 位数字、用 - + 空格分组。
fn is_phone(text: &str) -> bool {
    let runs = digit_runs(text);
    if runs.iter().any(|r| r.len() == 11 && r[0] == '1' && ('3'..='9').contains(&r[1])) {
        return true;
    }
    let digits: Vec<char> = text.chars().filter(|c| c.is_ascii_digit()).collect();
    let local: &[char] = if digits.len() == 11 {
        &digits[..]
    } else if digits.len() == 13 && digits[0] == '8' && digits[1] == '6' {
        // +86 前缀。
        &digits[2..]
    } else {
        return false;
    };
    let only_separators = text
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | ' ' | '(' | ')'));
    only_separators && local[0] == '1' && ('3'..='9').contains(&local[1])
}

/// 连续的纯数字段。
fn digit_runs(text: &str) -> Vec<Vec<char>> {
    let mut runs = Vec::new();
    let mut cur = Vec::new();
    for c in text.chars() {
        if c.is_ascii_digit() {
            cur.push(c);
        } else if !cur.is_empty() {
            runs.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        runs.push(cur);
    }
    runs
}

fn looks_like_email(lower: &str) -> bool {
    let Some(at) = lower.find('@') else {
        return false;
    };
    let (local, domain) = lower.split_at(at);
    !local.trim().is_empty()
        && domain.contains('.')
        && !domain.ends_with('.')
        && domain.chars().any(|c| c.is_ascii_alphabetic())
}

/// 18 位身份证：恰好 17 位数字 + 数字/X 的连续字母数字段。
///
/// 只在**恰好 18 位**时认；更长的纯数字（订单/流水号）不会被误判成身份证。
fn id_card_run(text: &str) -> bool {
    let check = |run: &[char]| {
        run.len() == 18
            && run[..17].iter().all(|c| c.is_ascii_digit())
            && (run[17].is_ascii_digit() || run[17] == 'X' || run[17] == 'x')
    };
    let mut run = Vec::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            run.push(c);
        } else if !run.is_empty() {
            if check(&run) {
                return true;
            }
            run.clear();
        }
    }
    check(&run)
}

/// 地址行：含常见行政区/街道关键词。
fn address_line(text: &str) -> bool {
    const KEYS: [&str; 9] = [
        "省", "市", "区", "县", "镇", "街道", "路", "号", "收货地址",
    ];
    let hits = KEYS.iter().filter(|k| text.contains(*k)).count();
    hits >= 2 || text.contains("收货地址") || text.contains("详细地址")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_are_matched() {
        assert_eq!(classify("买家手机 13812345678"), Some(SensitiveKind::Phone));
        assert_eq!(classify("+86 139-1234-5678"), Some(SensitiveKind::Phone));
        // 18 位纯数字与身份证同形，按更强的类别（身份证）处理，同样会打码。
        assert_eq!(classify("订单 202612131234567890"), Some(SensitiveKind::IdCard));
        assert_eq!(classify("流水号 20261213123456789012"), Some(SensitiveKind::OrderNumber));
        assert_eq!(classify("没有敏感信息"), None);
    }

    #[test]
    fn emails_and_ids_are_matched() {
        assert_eq!(classify("联系 buyer@example.com"), Some(SensitiveKind::Email));
        assert_eq!(
            classify("身份证 11010519491231002X"),
            Some(SensitiveKind::IdCard)
        );
    }

    #[test]
    fn addresses_need_two_markers_or_a_label() {
        assert_eq!(
            classify("收货地址：广东省深圳市南山区科技园路 1 号"),
            Some(SensitiveKind::Address)
        );
        assert_eq!(classify("请在 3 号前发货"), None);
    }

    #[test]
    fn mask_rects_skip_lines_without_boxes() {
        let lines = vec![
            TextBox {
                text: "13812345678".to_owned(),
                rect: Some(Rect::new(1.0, 2.0, 30.0, 12.0)),
            },
            TextBox {
                text: "13812345678".to_owned(),
                rect: None,
            },
            TextBox {
                text: "普通文字".to_owned(),
                rect: Some(Rect::new(0.0, 0.0, 10.0, 10.0)),
            },
        ];
        assert_eq!(mask_rects(&lines).len(), 1);
    }
}
