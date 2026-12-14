//! Padada 平台层：全项目唯一的操作系统边界。
//!
//! # 分层
//!
//! ```text
//! api/        接口契约（零 cfg、零 OS）——所有平台共用同一套 trait 与类型
//! portable/   可移植实现（xcap / arboard）——Windows 与 macOS 共用同一份代码
//! storage     通用存储逻辑（JSON、历史裁剪）——只向 api 要「目录在哪」
//! win/        仅 Windows 编译：目录约定、全局按键、开机自启
//! macos/      仅 macOS 编译：同上（接口齐备，部分实现待接入）
//! stub/       兜底：Linux 及未知平台（同时是 Linux 的预留位）
//! assembly    装配点——全仓库唯一按平台选择实现的地方
//! ```
//!
//! # 三条不可破的规则
//!
//! 1. **上层永不写平台判断**。UI 想知道「这项能力可用吗」，问
//!    [`capability_available`]，不要写 `if cfg!(windows)`。
//! 2. **能复用的代码只写一遍**。在另一个系统上不需要改一行的逻辑，
//!    必须放 `portable/` 或 `storage`，不许在 `win/` 与 `macos/` 各写一份。
//! 3. **能力缺失要降级，不要让程序编译不过**。不支持时返回
//!    [`PlatformError::Unsupported`]，界面置灰即可；整仓必须在所有目标平台
//!    都能 `cargo check` 通过。

mod api;
mod assembly;
pub mod update;
mod permission_watch;
mod portable;
pub mod single_instance;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod win;
/// 兜底实现只在非 Windows / 非 macOS 上编译，同时是 Linux 的预留位。
#[cfg(not(any(windows, target_os = "macos")))]
mod stub;

pub mod storage;

pub use permission_watch::{PermissionWatch, PERMISSION_COUNT};

pub use api::{
    Capability, CivilTime, FontFile, MonitorInfo, PermissionKind, PermissionState, PlatformError, Snapshot,
    WindowInfo,
};
pub use assembly::{
    auto_start_supported, capability_available, capture_desktop_frame, capture_screen, capture_virtual_screen, cjk_bold_font,
    drop_capture_session,
    cjk_font, data_dir, default_data_dir, emoji_font, hotkey_supported, input_devices, list_top_windows, local_now,
    monitor_at_point, monitor_under_pointer, monitors, open_in_file_manager, open_url, prewarm_capture,
    reveal_in_file_manager, save_dir, set_auto_start, spawn_hotkeys, symbol_font,
    virtual_bounds, window_at_point, window_controls_on_left, scroll_input_supported, scroll_wheel_at, restore_pointer,
    system_theme_dark,
};

/// 窗口能力。保留模块路径是为了让调用方读起来更明确。
pub mod windows {
    pub use crate::api::{window_at, WindowInfo};
    pub use crate::assembly::list_top_windows;
    #[cfg(windows)]
    pub use crate::win::desktop_icons::desktop_icons;
}

/// 系统授权状态（设置界面「权限」页）。
///
/// 单独一个模块而不是并进 `screen`：Windows 抓屏根本不需要授权，
/// 把两件事绑在一起会让上层以为「抓屏必须先授权」。
pub mod permission {
    pub use crate::assembly::{open_permission_settings, permission_state, permission_states};
}

/// 管理员权限（Windows UIPI 边界）：检测是否提权、以管理员身份重启。
///
/// macOS / Linux 不支持，`supported()` 返回 false，UI 据此隐藏入口。
pub mod elevation {
    pub use crate::api::RESTART_FLAG;
    pub use crate::assembly::{elevation_supported, is_elevated, relaunch_elevated};
}

/// 剪贴板能力。
pub mod clipboard {
    pub use crate::assembly::{
        copy_files, copy_image, copy_text, read_clipboard_image, read_clipboard_text, read_files,
        spawn_clipboard_watch,
    };
    pub use crate::portable::clipboard_watch::ClipboardWatchEvent;
}

/// 全局按键与开机自启。
pub mod hotkey {
    pub use crate::api::{HotkeyControl, HotkeyEvent, HotkeyService};
    pub use crate::assembly::{
        hotkey_supported, prepare_elevated_helper, run_hotkey_helper_if_requested,
        set_auto_start, spawn_hotkeys,
    };
}

/// 本机文字识别。
pub mod ocr {
    pub use crate::assembly::{ocr_supported, recognize_lines, recognize_text};
    pub use crate::api::OcrLine;
}

/// 云端 OCR（OpenAI 兼容 / Ollama），可移植实现。
pub mod ocr_cloud {
    pub use crate::portable::{recognize_cloud_ocr as recognize, CloudOcrRequest};
}

/// 跨虚拟桌面贴图。
pub mod window_pin {
    pub use crate::assembly::{set_window_alpha, set_window_pinned, window_pin_supported};
}

/// 贴图拖出到其他应用。
pub mod drag {
    pub use crate::assembly::{drag_out, drag_supported};
}

/// 屏幕录制。
pub mod record {
    pub use crate::api::{RecordRegion, RecordRequest, Recorder};
    pub use crate::assembly::{
        record_microphone_supported, record_supported, record_system_audio_supported, start_recording,
    };
}

/// 录制区红虚线框（独立透明点击穿透置顶层；非 Windows 返回 None）。
pub mod record_frame {
    pub use crate::api::RecordRegion;
    #[cfg(windows)]
    pub use crate::win::record_frame::{show, RecordFrame};
    #[cfg(target_os = "macos")]
    pub use crate::macos::record_frame::{show, RecordFrame};
    #[cfg(not(any(windows, target_os = "macos")))]
    pub use crate::stub::record_frame::{show, RecordFrame};
}

/// 图床上传。
pub mod upload {
    pub use crate::api::UploadRequest;
    pub use crate::assembly::upload_image;
}

/// 在线翻译。
pub mod translate {
    pub use crate::api::TranslateRequest;
    pub use crate::assembly::translate_text;
}

/// 文件管理器：打开目录 / 定位文件。
pub mod shell {
    pub use crate::assembly::{open_in_file_manager, open_url, reveal_in_file_manager};
}

/// 菜单栏 / 托盘。
pub mod tray {
    pub use crate::api::{TrayAction, TrayControl, TrayLabels};
    pub use crate::assembly::{pump_tray, spawn_tray, tray_supported};
}
pub use assembly::trim_working_set;
