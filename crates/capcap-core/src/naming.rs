//! 文件名规则：模板变量、预设、展开。
//!
//! 纯逻辑，零 IO、零时间依赖 —— 时间由调用方传入（`ExpandCtx`），
//! 这样单测可以钉住具体时刻，UI 预览与实际保存共用同一份展开实现。

/// 日期变量（`yymmdd`）
pub const VAR_DATE: &str = "{date}";
/// 时间变量（`hhmmss`）
pub const VAR_TIME: &str = "{time}";
/// 每日编号（默认 3 位补零）
pub const VAR_DAILY: &str = "{daily:3}";
/// 随机码（默认 4 位）
pub const VAR_RAND: &str = "{rand:4}";
/// 尺寸（`宽x高`，真机的两个变量之间是一个字母 x，不是花括号包起来的整体）
pub const VAR_SIZE: &str = "{width}x{height}";

/// 「变量」行按钮顺序与文案 id（真机就是这五个，顺序固定）。
pub const VARIABLES: [(&str, &str); 5] = [
    (VAR_DATE, "日期"),
    (VAR_TIME, "时间"),
    (VAR_DAILY, "每日编号"),
    (VAR_RAND, "随机码"),
    (VAR_SIZE, "尺寸"),
];

/// 展开所需的时间与尺寸。
pub struct ExpandCtx {
    /// `yymmdd`
    pub date: String,
    /// `hhmmss`
    pub time: String,
    /// 当日第几张（1 起）
    pub daily: u32,
    /// 一个随机数的种子（同一个 ctx 内多次展开结果一致，便于"预览"稳定）
    pub seed: u64,
    pub width: u32,
    pub height: u32,
}

/// 把模板展开成文件名（不含扩展名）。
///
/// 支持的写法：`{date}` `{time}` `{daily:N}` `{rand:N}` `{width}x{height}`。
/// 未知的 `{...}` 原样保留 —— 用户一边打字一边看预览，不能把半截变量吃掉。
pub fn expand(template: &str, ctx: &ExpandCtx) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let bytes = template.as_bytes();
    let mut i = 0usize;
    while i < template.len() {
        let rest = &template[i..];
        if rest.starts_with(VAR_DATE) {
            out.push_str(&ctx.date);
            i += VAR_DATE.len();
        } else if rest.starts_with(VAR_TIME) {
            out.push_str(&ctx.time);
            i += VAR_TIME.len();
        } else if rest.starts_with("{width}x{height}") {
            out.push_str(&format!("{}x{}", ctx.width, ctx.height));
            i += "{width}x{height}".len();
        } else if let Some(consumed) = brace_with_prefix(rest, "daily") {
            out.push_str(&pad_number(ctx.daily, rest, "daily"));
            i += consumed;
        } else if let Some(consumed) = brace_with_prefix(rest, "rand") {
            out.push_str(&random_digits(ctx.seed, rest, "rand"));
            i += consumed;
        } else {
            // 按字符推进，避免切在 UTF-8 中间
            let ch = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            out.push_str(&rest[..ch]);
            i += ch;
            let _ = bytes;
        }
    }
    out
}

/// `{prefix:N}` 的长度（不含 `}` 后的部分）；不是这个形式则 None。
fn brace_with_prefix(rest: &str, prefix: &str) -> Option<usize> {
    let p = format!("{{{prefix}");
    if !rest.starts_with(&p) {
        return None;
    }
    let tail = &rest[p.len()..];
    if !tail.starts_with(':') {
        return None;
    }
    let digits: String = tail[1..].chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let end = 1 + digits.len();
    if !tail[end..].starts_with('}') {
        return None;
    }
    Some(p.len() + end + 1)
}

fn width_of(rest: &str, prefix: &str, default: usize) -> usize {
    let p = format!("{{{prefix}:");
    if !rest.starts_with(&p) {
        return default;
    }
    let digits: String = rest[p.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or(default)
}

fn pad_number(n: u32, rest: &str, prefix: &str) -> String {
    format!("{:0w$}", n, w = width_of(rest, prefix, 3))
}

/// 随机码：用种子做的确定性伪随机，只出小写十六进制（真机是 `b82` / `821` 这种）。
fn random_digits(seed: u64, rest: &str, prefix: &str) -> String {
    let w = width_of(rest, prefix, 4);
    let mut x = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut s = String::new();
    while s.len() < w {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let nib = ((x >> 33) & 0xF) as u32;
        s.push(std::char::from_digit(nib, 16).unwrap_or('0'));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> ExpandCtx {
        ExpandCtx {
            date: "261205".into(),
            time: "121641".into(),
            daily: 1,
            seed: 12345,
            width: 1920,
            height: 1080,
        }
    }

    #[test]
    fn short_preset() {
        assert_eq!(expand("capcap-{date}-{time}", &ctx()), "capcap-261205-121641");
    }

    #[test]
    fn daily_is_padded() {
        assert_eq!(expand("capcap-{date}-{daily:3}", &ctx()), "capcap-261205-001");
    }

    #[test]
    fn size_variable() {
        assert_eq!(expand("shot-{width}x{height}", &ctx()), "shot-1920x1080");
    }

    #[test]
    fn rand_has_requested_width() {
        let s = expand("a-{rand:3}", &ctx());
        assert_eq!(s.len(), 2 + 3);
    }

    #[test]
    fn unknown_brace_kept() {
        assert_eq!(expand("a-{foo}-{date}", &ctx()), "a-{foo}-261205");
    }

    #[test]
    fn cjk_is_not_split() {
        assert_eq!(expand("截图-{date}", &ctx()), "截图-261205");
    }
}
