//! 产品标识：**全项目唯一的名称来源**。
//!
//! 改名只需要动这里，界面、窗口标题、托盘、开机自启项全部跟着变。
//! 任何地方都不许再硬编码 "padada" / "拍嗒"（铁律：文案只有一份实现）。

/// 英文标识符（进程名、数据目录、锁文件、日志前缀用它，全部小写）。
pub const NAME: &str = "padada";

/// 英文展示名（界面里给人看的写法，品牌图上是首字母大写）。
pub const NAME_DISPLAY: &str = "Padada";

/// 中文名。
pub const NAME_ZH: &str = "拍嗒";

/// 按语言给出展示名：「拍嗒」/「Padada」。
pub fn display(lang: crate::Lang) -> &'static str {
    match lang {
        crate::Lang::Zh => NAME_ZH,
        crate::Lang::En => NAME_DISPLAY,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_are_not_empty_and_distinct() {
        assert!(!super::NAME.is_empty());
        assert!(!super::NAME_ZH.is_empty());
        assert!(!super::NAME_DISPLAY.is_empty());
        assert_ne!(super::NAME, super::NAME_ZH);
        assert_eq!(super::display(crate::Lang::Zh), super::NAME_ZH);
        assert_eq!(super::display(crate::Lang::En), super::NAME_DISPLAY);
    }
}
