//! 平台层错误类型。
//!
//! 必须区分三种情况，否则 UI 只能一律弹「错误」——这是跨平台项目最常见的
//! 体验灾难（Mac 上按一下双击 Ctrl 就跳错误窗口）。

use std::fmt;

/// 平台能力标识，用于表达「哪一项能力不可用」。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    ScreenCapture,
    WindowEnum,
    GlobalHotkey,
    Clipboard,
    AutoStart,
    TextRender,
    /// 系统授权状态查询（设置界面「权限」页）。
    Permission,
    /// 菜单栏 / 托盘图标。
    MenuBar,
    /// 文件管理器集成（打开目录 / 定位文件）。
    Shell,
    /// 本机文字识别。
    Ocr,
    /// 在线翻译。
    Translate,
    /// 图床上传。
    Upload,
    /// 屏幕录制。
    Record,
    /// 跨虚拟桌面贴图。
    WindowPin,
    /// 贴图拖出到其他应用。
    DragOut,
    /// 以管理员身份运行（Windows UIPI 边界）。
    Elevation,
}

impl Capability {
    /// 面向用户的简称，UI 直接展示。
    pub fn label(self) -> &'static str {
        match self {
            Self::ScreenCapture => "屏幕采集",
            Self::WindowEnum => "窗口枚举",
            Self::GlobalHotkey => "全局快捷键",
            Self::Clipboard => "剪贴板",
            Self::AutoStart => "开机自启",
            Self::TextRender => "文字渲染",
            Self::Permission => "授权状态",
            Self::MenuBar => "菜单栏图标",
            Self::Shell => "文件管理器",
            Self::Ocr => "文字识别",
            Self::Translate => "翻译",
            Self::Upload => "图床上传",
            Self::Record => "屏幕录制",
            Self::WindowPin => "跨桌面贴图",
            Self::DragOut => "拖出图片",
            Self::Elevation => "管理员权限",
        }
    }
}

/// 平台层统一错误。
///
/// - `Unsupported`：这个系统根本没有这项能力 → 界面隐藏或置灰，静默降级
/// - `PermissionDenied`：有能力但用户没授权 → 引导去系统设置授权
/// - `Failed`：有授权、这次失败了 → 提示重试
#[derive(Debug)]
pub enum PlatformError {
    Unsupported(Capability),
    PermissionDenied { capability: Capability, hint: String },
    Failed(anyhow::Error),
}

impl PlatformError {
    /// 该错误是否只意味「此系统不支持该能力」。
    pub fn is_unsupported(&self) -> bool {
        matches!(self, Self::Unsupported(_))
    }

    /// 该错误是否意味着需要用户去授权。
    pub fn is_permission(&self) -> bool {
        matches!(self, Self::PermissionDenied { .. })
    }
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(cap) => write!(f, "当前系统不支持{}", cap.label()),
            Self::PermissionDenied { capability, hint } => {
                write!(f, "{}未授权：{hint}", capability.label())
            }
            Self::Failed(e) => write!(f, "{e:#}"),
        }
    }
}

impl std::error::Error for PlatformError {}

impl From<anyhow::Error> for PlatformError {
    fn from(e: anyhow::Error) -> Self {
        Self::Failed(e)
    }
}

impl From<std::io::Error> for PlatformError {
    fn from(e: std::io::Error) -> Self {
        Self::Failed(e.into())
    }
}

impl From<image::ImageError> for PlatformError {
    fn from(e: image::ImageError) -> Self {
        Self::Failed(e.into())
    }
}

impl From<serde_json::Error> for PlatformError {
    fn from(e: serde_json::Error) -> Self {
        Self::Failed(e.into())
    }
}
