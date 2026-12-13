//! 上传链接的展示格式（纯函数）。
//!
//! 复制到剪贴板时只有两种形态：Markdown 图片语法或纯 URL。
//! 所有需要"上传后复制什么"的地方都走这里，避免第二份拼接逻辑。

/// `![image](url)`
pub fn markdown_link(url: &str) -> String {
    format!("![image]({url})")
}

/// 按设置选择 Markdown 或纯 URL。
pub fn format_link(url: &str, markdown: bool) -> String {
    if markdown {
        markdown_link(url)
    } else {
        url.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_wraps_url_once() {
        assert_eq!(
            markdown_link("https://img.example/a.png"),
            "![image](https://img.example/a.png)"
        );
    }

    #[test]
    fn plain_link_is_untouched() {
        assert_eq!(
            format_link("https://img.example/a.png?x=1&y=2", false),
            "https://img.example/a.png?x=1&y=2"
        );
    }

    #[test]
    fn markdown_toggle_uses_the_same_url() {
        let url = "https://cdn.example/2026/12/padada.png";
        assert_eq!(format_link(url, true), markdown_link(url));
        assert!(format_link(url, true).ends_with(")"));
        assert!(!format_link(url, false).contains("!["));
    }
}
