//! 平台层的接口契约。
//!
//! # 本目录的硬性纪律：零 `#[cfg]`
//!
//! 接口层一旦出现条件编译，就意味着「Windows 上的 trait 和 Mac 上的 trait
//! 不是同一个东西」，上层代码立刻开始分叉，最终变成两套程序。接口零 cfg，
//! 编译器才会强制你在改接口时面对所有平台。
//!
//! # 按能力拆 trait，不要一个大 trait
//!
//! 拆开的好处：
//! 1. 能力缺失能精确表达（Mac 没有 Windows 式按键钩子，只是 `HotkeyBackend`
//!    降级，其余能力照常工作）；
//! 2. 测试能单独注入 fake，不必实现用不到的 50 个方法；
//! 3. 不会「为了用一个方法被迫实现一整套」。

mod error;
mod types;

pub use error::{Capability, PlatformError};
pub use types::{
    monitor_at, window_at, CivilTime, MonitorInfo, PermissionKind, PermissionState, Snapshot,
    WindowInfo,
};

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
#[cfg(not(windows))]
use std::sync::mpsc::channel;

use image::RgbaImage;

/// 屏幕采集与多显示器几何。坐标一律物理像素。
pub trait ScreenBackend: Send + Sync {
    fn monitors(&self) -> Vec<MonitorInfo>;
    fn capture_virtual(&self) -> Result<Snapshot, PlatformError>;
}

/// 顶层窗口枚举，供悬停贴合使用。
pub trait WindowBackend: Send + Sync {
    /// 返回可见顶层窗口，须按面积升序（小面积在前）。
    fn list_top_windows(&self) -> Vec<WindowInfo>;
}

/// 剪贴板读写。
pub trait ClipboardBackend: Send + Sync {
    fn copy_image(&self, img: &RgbaImage) -> Result<(), PlatformError>;
    fn copy_text(&self, text: &str) -> Result<(), PlatformError>;
}

/// 全局触发（默认是双击 Ctrl）。
pub trait HotkeyBackend: Send + Sync {
    /// 此系统是否支持全局按键监听。UI 据此决定是否置灰相关设置项。
    fn double_ctrl_supported(&self) -> bool;

    /// 启动监听，返回事件通道。不支持时返回一个已关闭的通道，
    /// 调用方的 `for _ in rx` 会立即正常结束，不会 panic。
    fn spawn_double_ctrl(&self) -> Receiver<()>;
}

/// 本地墙上时间。
///
/// 为什么这是一项"平台能力"而不是 `std::time`：`std::time` 只有 UTC 秒，
/// 而 `{date}` / `{time}` 要的是用户眼里那个时钟。时区数据库属于操作系统。
pub trait ClockBackend: Send + Sync {
    fn local_now(&self) -> CivilTime;
}

/// 开机自启。
pub trait AutoStartBackend: Send + Sync {
    fn supported(&self) -> bool;
    fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError>;
}

/// 各平台目录约定。存储逻辑本身是通用的，只有「目录在哪」属于平台差异。
pub trait PathsBackend: Send + Sync {
    /// 应用数据目录（放 settings.json 与 history/）。
    fn data_dir(&self) -> PathBuf;
    /// 默认截图保存目录。
    fn save_dir(&self) -> PathBuf;
}

/// 字体位置。中文字体在三个系统上路径完全不同，且 macOS 没有 `msyh`，
/// 这是最常见的「Windows 上好看、Mac 上全是方块」的根因。
///
/// 只暴露路径列表；「逐个尝试、读取、缓存」的循环是通用逻辑，写在装配点里。
/// 一个字体字面：文件路径 + 字体集合内的索引。
///
/// 中文字体在 macOS 上是 `.ttc` 集合，粗体字面是同一文件里的另一个 index，
/// 所以「粗体」不能只用一个路径表达。
#[derive(Clone, Copy, Debug)]
pub struct FontFile {
    pub path: &'static str,
    pub index: u32,
}

pub trait FontsBackend: Send + Sync {
    /// 候选 CJK 字体路径，按优先级从高到低。
    fn cjk_font_candidates(&self) -> &'static [&'static str];

    /// CJK 常规字面。默认取候选表第一项 + index 0；
    /// 平台若需要指定字体集合里的某一面（如苹方 SC Regular = index 3），覆盖本方法。
    ///
    /// 这里给的是「路径 + index」，不是字节：读文件与缓存只在 `assembly` 里写一次。
    fn cjk_face(&self) -> Option<FontFile> {
        self.cjk_font_candidates()
            .first()
            .map(|path| FontFile { path, index: 0 })
    }

    /// 候选「符号字体」路径（含 ⌘ ⇧ ⌥ ⌃ 等修饰键字形）。
    /// 中文字体普遍缺这些字形，必须单独挂一份，否则快捷键胶囊里全是方块。
    fn symbol_font_candidates(&self) -> &'static [&'static str];

    /// 粗体字面（页面标题、版本号等处需要 semibold）。
    ///
    /// 拿不到就返回 `None`：界面退回常规字重，属于能力降级，不 panic。
    /// 默认 `None`，由各平台按自己的字体体系覆盖。
    fn cjk_bold_face(&self) -> Option<FontFile> {
        None
    }
}

/// 系统授权状态查询与跳转。
///
/// 为什么单独成 trait：设置界面要逐项展示「辅助功能 / 屏幕录制 / 麦克风」，
/// 三者在各平台的含义完全不同（Windows 抓屏不需要授权），
/// 混进 `ScreenBackend` 会让「抓屏」这一件事背上权限语义。
pub trait PermissionBackend: Send + Sync {
    /// 查询单项权限。不支持的平台返回 `Unsupported`，不返回错误。
    fn state(&self, kind: PermissionKind) -> PermissionState;

    /// 打开系统设置里对应的面板。返回 `Unsupported` 表示该平台没有这个概念。
    fn open_settings(&self, kind: PermissionKind) -> Result<(), PlatformError>;
}

/// 构造一个「永不触发」的按键通道，供不支持的平台复用。
///
/// 放在接口层是为了让 macOS 与 stub 共用同一份实现，避免各写一遍。
/// Windows 有自己的轮询实现，用不到本函数，故条件编译掉以保持零警告。
#[cfg(not(windows))]
pub fn closed_hotkey_channel() -> Receiver<()> {
    let (_tx, rx) = channel::<()>();
    rx
}
