//! 全局快捷键（macOS）—— 接口已就位，实现待接入。
//!
//! macOS 没有 GetAsyncKeyState 这类无权限轮询接口，只能用 CGEventTap 或
//! NSEvent 全局监视，两者都需要「辅助功能」授权。未实现前返回空服务：
//! 设置页可正常显示与录制，但不会真正抢占系统按键（能力降级，不报错）。

use std::collections::BTreeMap;

use crate::api::hotkey::closed_hotkey_service;
use crate::api::{HotkeyBackend, HotkeyService};

/// macOS 全局按键后端（占位）。
pub struct MacHotkey;

impl HotkeyBackend for MacHotkey {
    fn supported(&self) -> bool {
        false
    }

    fn spawn(
        &self,
        _bindings: &BTreeMap<String, String>,
        _wake: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) -> HotkeyService {
        closed_hotkey_service()
    }
}
