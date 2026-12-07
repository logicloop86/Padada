//! 极简 i18n：只需覆盖界面用到的短句，不做资源文件系统。
//! 用法：`i18n::tr(lang, "设置", "Settings")`

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    Zh,
    En,
}

impl Default for Lang {
    fn default() -> Self {
        Lang::Zh
    }
}

impl Lang {
    pub fn label(self) -> &'static str {
        match self {
            Lang::Zh => "简体中文",
            Lang::En => "English",
        }
    }

    pub fn all() -> [Lang; 2] {
        [Lang::Zh, Lang::En]
    }
}

/// 取当前语言下的文案。
pub fn tr(lang: Lang, zh: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Zh => zh,
        Lang::En => en,
    }
}

/// 便捷宏：`tr!(lang, "复制", "Copy")`
#[macro_export]
macro_rules! tr {
    ($lang:expr, $zh:expr, $en:expr) => {
        $crate::i18n::tr($lang, $zh, $en)
    };
}