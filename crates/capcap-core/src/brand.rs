//! 产品标识：**全项目唯一的名称来源**。
//!
//! 改名只需要动这里，界面、窗口标题、托盘、开机自启项全部跟着变。
//! 任何地方都不许再硬编码 "padada" / "拍嗒"（铁律：文案只有一份实现）。

/// 英文名（窗口标题、开机自启项、日志前缀用它）。
pub const NAME: &str = "padada";

/// 中文名。
pub const NAME_ZH: &str = "拍嗒";

/// 按语言给出展示名：「拍嗒」/ 「padada」。
pub fn display(lang: crate::Lang) -> &'static str {
    match lang {
        crate::Lang::Zh => NAME_ZH,
        crate::Lang::En => NAME,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_are_not_empty_and_distinct() {
        assert!(!super::NAME.is_empty());
        assert!(!super::NAME_ZH.is_empty());
        assert_ne!(super::NAME, super::NAME_ZH);
    }
}
