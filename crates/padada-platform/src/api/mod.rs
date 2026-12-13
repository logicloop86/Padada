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
pub(crate) mod hotkey;
mod input;
pub(crate) mod ocr;
pub(crate) mod shell;
pub(crate) mod tray;
pub(crate) mod translate;
pub(crate) mod upload;
pub(crate) mod record;
pub(crate) mod window_pin;
pub(crate) mod drag;
pub(crate) mod elevation;
mod types;

pub use error::{Capability, PlatformError};
pub use elevation::{ElevationBackend, RESTART_FLAG};
// 只在 macOS / Linux 装配里使用；Windows 构建下这条 re-export 属于未用，
// 与上面的 `UnsupportedInput` 同理压掉。
#[allow(unused_imports)]
pub use elevation::UnsupportedElevation;
pub use hotkey::{HotkeyControl, HotkeyError, HotkeyEvent, HotkeyService};
#[allow(unused_imports)]
pub use input::{InputBackend, UnsupportedInput};
pub use ocr::OcrBackend;
pub use ocr::OcrLine;
pub use translate::{TranslateBackend, TranslateRequest};
pub use upload::{UploadBackend, UploadRequest};
pub use record::{RecordRegion, RecordRequest, Recorder, RecorderBackend};
pub use window_pin::WindowPinBackend;
pub use drag::DragBackend;
pub use shell::ShellBackend;
pub use tray::{TrayAction, TrayBackend, TrayControl, TrayLabels};
pub use types::{
    monitor_at, window_at, BoundsUnit, CaptureFallback, CapturePath, CivilTime, MonitorInfo,
    PermissionKind, PermissionState, Snapshot, WindowInfo,
};

use padada_core::Rect;
use std::path::PathBuf;

use image::RgbaImage;

/// 屏幕采集与多显示器几何。
///
/// # 坐标单位：一律逻辑点
///
/// [`MonitorInfo::bounds`] 与 [`Snapshot::bounds`] 都是逻辑点，与 egui 的
/// 几何同一单位。**上层不需要也不允许再用 `pixels_per_point` 换算一次**——
/// 曾经这么做，导致虚拟桌面 3360×1080 被除成 1680×540，框选窗口只盖住半个屏。
///
/// 各平台原生 API 的单位并不一致（macOS 给 points、Windows 给物理像素），
/// 所以每个后端在**构造时**用 [`BoundsUnit`] 自报单位并在内部归一；
/// 归一之后 trait 的调用方再也看不到这个差异。抓图返回的图像是物理像素，
/// 与几何之间的倍率由 [`Snapshot::image_scale`] 与图像尺寸本身承载。
pub trait ScreenBackend: Send + Sync {
    fn monitors(&self) -> Vec<MonitorInfo>;

    /// 抓**一块**屏，返回该屏的原始分辨率图像（Retina 上是 2x）。
    ///
    /// 框选窗口只铺一块屏，所以正常路径只走这里：既不抓用不到的屏，
    /// 也不会因为把多块异倍率的屏拼进同一张画布而丢掉 Retina 清晰度。
    fn capture_monitor(&self, bounds: Rect) -> Result<Snapshot, PlatformError>;

    /// 后台预热：把第一次抓屏要付的一次性开销提前付掉。
    ///
    /// 桌面复制第一次要建设备（本机实测 66–72ms）并拿首帧，如果等到用户按下
    /// 快捷键才做，第一次截图反而比 GDI 还慢。app 启动时调一次，预热在后台线程里跑。
    /// 默认什么都不做。
    fn prewarm(&self) {}

    /// 放掉为了提速而缓存的大块资源（staging 纹理、复制会话）。
    ///
    /// app 在退出编辑 / 回到隐藏态时调用，空闲内存就不会一直挂着几十 MB。
    /// 默认什么都不做：GDI 路径本来就没有缓存。
    fn flush_cache(&self) {}

    /// 立刻放掉抓屏会话和它的缓存帧（进入编辑态后就用不到了）。
    ///
    /// 与 flush_cache 的区别：后者在快速抓屏模式下会**保留**会话，
    /// 好让下一次唤起命中「桌面没变就复用上一帧」；而进了编辑器说明
    /// 这次截图的像素已经拿到手，会话连同缓存帧（如 4K 下 ~47MB）可以先放掉，
    /// 下一次抓屏重建只要 ~10ms。默认转调 flush_cache。
    fn drop_session(&self) {
        self.flush_cache();
    }

    /// 抓整个虚拟桌面并拼成一张图。
    ///
    /// 语义是"跨屏一张图"，多屏不同倍率时按主屏倍率统一采样，
    /// 因此**非主屏的清晰度会退化**。只给"整张桌面"类功能用；
    /// 框选请用 [`ScreenBackend::capture_monitor`]。
    fn capture_virtual(&self) -> Result<Snapshot, PlatformError>;
}

/// 顶层窗口枚举，供悬停贴合使用。
pub trait WindowBackend: Send + Sync {
    /// 返回可见顶层窗口，**按优先级从高到低**排列（`window_at` 取第一个命中）。
    ///
    /// 优先级的语义只有一个——"指针下面最该截的那个窗口"，但**排序依据随平台不同**：
    ///
    /// - Windows：`EnumWindows` 的原始顺序，就是 z 序（最前面的窗口在前）。
    ///   面积小不等于在前面：被大窗口盖住的资源管理器面积更小，
    ///   按面积排会把"盖在上面的那个"选丢（实测见 `win/window.rs`）。
    /// - macOS / Linux（xcap）：拿不到可靠的 z 序，按面积升序排——
    ///   浮层 / 弹窗通常比主窗口小，这个近似在 mac 上表现正常。
    fn list_top_windows(&self) -> Vec<WindowInfo>;
}

/// 剪贴板读写。
pub trait ClipboardBackend: Send + Sync {
    fn copy_image(&self, img: &RgbaImage) -> Result<(), PlatformError>;
    fn copy_text(&self, text: &str) -> Result<(), PlatformError>;

    /// 读取剪贴板图片。剪贴板里没有图片时返回 Ok(None)（不是错误）。
    fn read_image(&self) -> Result<Option<RgbaImage>, PlatformError>;
    /// 读取剪贴板文本。没有文本时返回 Ok(None)。
    fn read_text(&self) -> Result<Option<String>, PlatformError>;
    /// 读取剪贴板文件列表。没有文件时返回空。
    fn read_files(&self) -> Result<Vec<std::path::PathBuf>, PlatformError>;
    /// 把文件列表写入剪贴板（资源管理器可粘贴）。
    fn copy_files(&self, files: &[std::path::PathBuf]) -> Result<(), PlatformError>;
}

/// 鼠标指针当前在哪块屏上。
///
/// # 为什么这件事必须由平台层回答
///
/// 框选窗口只能覆盖**一块**屏，不能覆盖整个虚拟桌面：
///
/// - macOS 的窗口在某个方向上大于单块屏时，AppKit 会把 frame 拽回可见区域
///   （实测：3360×1080 的窗口请求摆在 `(-1440,0)`，落地成 `(0,180)`；
///   同样位置放 400×300 的小窗则纹丝不动）。也就是说 `VirtualBounds`
///   这种"跨屏大窗"在 macOS 上**根本摆不出来**。
/// - Windows 允许负坐标与大窗口，但多屏不同 DPI 时"逻辑坐标"本身不唯一。
///
/// 所以统一口径：**框选窗口铺满指针所在的那块屏**，冻结帧按该屏裁剪显示。
/// 单屏时与整屏框选完全等价（真机基准就是单屏）。
///
/// "指针位置怎么读、怎么换算"属于平台细节（`CGEventGetLocation` 给点，
/// `GetCursorPos` 给像素），一律封在平台层，接口只暴露"哪块屏"。
pub trait PointerBackend: Send + Sync {
    /// 指针所在的显示器；指针读不到时返回 `None`，调用方回退到主屏。
    ///
    /// `monitors` 由调用方传入（平台层内部已有归一好的列表，避免二次查询
    /// 与两套 monitor 列表不一致）。
    fn pointer_monitor(&self, monitors: &[MonitorInfo]) -> Option<MonitorInfo>;
}

/// 全局触发（默认是双击 Ctrl）。
pub trait HotkeyBackend: Send + Sync {
    /// 此系统是否支持全局按键监听。UI 据此决定是否置灰相关设置项。
    fn supported(&self) -> bool;

    /// 启动监听并注册当前绑定。不支持时返回空控制端 + 已关闭通道。
    ///
    /// wake 由 app 注入（通常是 egui 的 request_repaint）：热键到达时窗口
    /// 往往没有焦点、也就没有重绘事件，不主动唤醒的话事件会躺在通道里
    /// 直到下一次用户碰窗口才被处理。
    fn spawn(
        &self,
        bindings: &std::collections::BTreeMap<String, String>,
        wake: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> HotkeyService;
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

    /// 表情字体候选（😀❤ 等）。没有时返回空表，文字里出现表情会画成空白。
    fn emoji_font_candidates(&self) -> &'static [&'static str] {
        &[]
    }
}

/// 音频设备枚举。
///
/// 为什么在平台层：macOS 要问 CoreAudio（`AudioObjectGetPropertyData`），
/// Windows 要问 `waveInGetNumDevs`，UI 层一个系统调用都不许有（铁律三）。
///
/// 只列**输入**设备（录制麦克风用），输出设备不在此列。
pub trait AudioBackend: Send + Sync {
    /// 输入设备名（人类可读）。不含「系统默认」这一项——那是 UI 层的选项，
    /// 语义是 `mic_device = None`，不是一台真实设备。
    fn input_devices(&self) -> Vec<String>;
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

// 不支持的平台共用 closed_hotkey_service()，见 api/hotkey.rs。
