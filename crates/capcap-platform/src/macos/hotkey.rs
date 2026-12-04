//! 全局触发（macOS 实现）—— 接口已就位，实现待接入。
//!
//! # 后续实现路径
//!
//! macOS 没有 `GetAsyncKeyState` 这类无权限轮询接口，只能用：
//!
//! - `CGEventTapCreate`（CoreGraphics）监听全局 `flagsChanged` 事件；
//! - 或 `NSEvent.addGlobalMonitorForEvents(.flagsChanged)`（更简单，但回调
//!   在主线程，需转投到 channel）。
//!
//! 两条路都要求用户在「系统设置 → 隐私与安全性 → 辅助功能」里授权本进程，
//! **授权后必须重启进程才生效**。因此实现时不能直接返回 `false`，
//! 而应先调用 `AXIsProcessTrustedWithOptions` 判断，未授权则返回
//! `PlatformError::PermissionDenied`，由 UI 引导用户。
//!
//! 当前返回「不支持」而不是「报错」，这样设置界面只会把这一项置灰，
//! 不影响其他功能使用。

use std::sync::mpsc::Receiver;

use crate::api::{closed_hotkey_channel, HotkeyBackend};

/// macOS 全局按键后端（占位）。
pub struct MacHotkey;

impl HotkeyBackend for MacHotkey {
    fn double_ctrl_supported(&self) -> bool {
        false
    }

    fn spawn_double_ctrl(&self) -> Receiver<()> {
        closed_hotkey_channel()
    }
}
