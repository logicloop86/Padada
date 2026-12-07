//! 系统授权项与其状态。
//!
//! 为什么放在 core：这是「纯数据」，UI 要按它决定显示什么徽章，
//! 平台层要按它去查系统，两边都得认识它。放进 `capcap-platform`
//! 会让 `capcap-ui` 反向依赖平台层（UI 一旦能拿到平台层，
//! 迟早有人在那里直接抓屏/读盘，铁律三就破了）。

/// 需要用户授权的系统能力（设置界面「权限」页逐项展示）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionKind {
    /// 辅助功能：全局按键监听（双击 Ctrl 触发截图）依赖它。
    Assistive,
    /// 屏幕录制：抓屏依赖它，未授权只能拿到壁纸。
    ScreenCapture,
    /// 麦克风：可选，仅录屏配音时使用。
    Microphone,
}

impl PermissionKind {
    /// 设置页的固定展示顺序（辅助功能 → 屏幕录制 → 麦克风）。
    pub const ALL: [PermissionKind; 3] = [
        PermissionKind::Assistive,
        PermissionKind::ScreenCapture,
        PermissionKind::Microphone,
    ];

    /// 标题（走 i18n）。
    pub fn title(self, lang: crate::i18n::Lang) -> &'static str {
        use crate::i18n::tr;
        match self {
            Self::Assistive => tr(lang, "辅助功能", "Accessibility"),
            Self::ScreenCapture => tr(lang, "屏幕录制", "Screen Recording"),
            Self::Microphone => tr(lang, "麦克风", "Microphone"),
        }
    }

    /// 说明（走 i18n）。
    pub fn subtitle(self, lang: crate::i18n::Lang) -> &'static str {
        use crate::i18n::tr;
        match self {
            Self::Assistive => tr(
                lang,
                "用于检测双击 ⌘ Command 键来触发截图",
                "Used to detect a double ⌘ Command press",
            ),
            Self::ScreenCapture => tr(
                lang,
                "用于捕获屏幕内容进行截图",
                "Used to capture on-screen content",
            ),
            Self::Microphone => tr(
                lang,
                "可选：用于在录屏时录制你的声音",
                "Optional: record your voice while screen recording",
            ),
        }
    }
}

/// 单个权限的当前状态。
///
/// `Unsupported` 与 `Denied` 必须分开：Windows 抓屏根本不需要授权，
/// 显示成「未授权」会让用户跑去找一个不存在的开关。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionState {
    Granted,
    Denied,
    Unsupported,
    /// 系统尚未询问过（授权弹窗还没出现）。
    NotDetermined,
}

impl PermissionState {
    /// 徽章文案（走 i18n）。`None` 表示这一行不该显示徽章。
    pub fn badge(self, lang: crate::i18n::Lang) -> Option<&'static str> {
        use crate::i18n::tr;
        match self {
            Self::Granted => Some(tr(lang, "已授权", "Granted")),
            Self::Denied => Some(tr(lang, "未授权", "Denied")),
            Self::NotDetermined => Some(tr(lang, "未授权", "Not Requested")),
            Self::Unsupported => None,
        }
    }

    /// 是否算「已授权」（决定徽章配色）。
    pub fn is_ok(self) -> bool {
        matches!(self, Self::Granted)
    }
}
