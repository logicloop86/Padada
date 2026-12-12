//! 全局快捷键的接口契约（零 cfg）。
//!
//! 平台层负责把「用户录下来的绑定文本」变成真正的系统热键，并回报动作；
//! 上层只处理 HotkeyEvent，不认识 RegisterHotKey / CGEventTap。
//!
//! 绑定用的是 core::shortcut 的稳定文本格式，与设置页、编辑器内快捷键共用同一份，
//! 不存在第二套存储格式。

use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use padada_core::shortcut::Action;

/// 一次全局触发的语义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyEvent {
    pub action: Action,
    /// 触发时按住了 Alt：截图类动作走倒计时。
    pub countdown: bool,
}

/// 系统热键注册失败（被其它程序占用/系统拒绝）。带 action id 与触发文本，由 app 本地化提示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyError {
    pub action_id: String,
    pub trigger: String,
}

/// 重新注册绑定（设置页改完快捷键后调用）。
pub struct HotkeyControl {
    updates: Option<Sender<BTreeMap<String, String>>>,
    /// 绑定已经进通道之后，把阻塞在 `GetMessage` 上的线程叫醒。
    kick: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl HotkeyControl {
    pub fn new(updates: Sender<BTreeMap<String, String>>) -> Self {
        Self {
            updates: Some(updates),
            kick: None,
        }
    }

    /// Windows 热键线程阻塞等消息，改绑定后必须再踢它一下，否则要等到下一次按键。
    pub fn with_kick(
        updates: Sender<BTreeMap<String, String>>,
        kick: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            updates: Some(updates),
            kick: Some(kick),
        }
    }

    pub fn none() -> Self {
        Self {
            updates: None,
            kick: None,
        }
    }

    /// 把最新绑定推给平台热键线程。线程不在（不支持的平台）时静默忽略。
    pub fn update(&self, bindings: &BTreeMap<String, String>) {
        if let Some(tx) = &self.updates {
            let _ = tx.send(bindings.clone());
        }
        if let Some(kick) = &self.kick {
            kick();
        }
    }
}

/// 热键服务：控制端 + 事件端。
pub struct HotkeyService {
    pub control: HotkeyControl,
    pub events: Receiver<HotkeyEvent>,
    /// 双击修饰键的原始逻辑位（MOD_CTRL/META、ALT、SHIFT、WIN），用于设置页录制。
    pub mod_taps: Receiver<u8>,
    /// 注册失败事件（只影响该键）。
    pub errors: Receiver<HotkeyError>,
}

/// 不支持的平台共用：控制端空实现、事件通道立即关闭。
/// Windows 分支不编译 mac/stub，所以本函数在 Windows 上暂时没有调用者。
#[allow(dead_code)]
pub fn closed_hotkey_service() -> HotkeyService {
    let (_tx, rx) = channel::<HotkeyEvent>();
    let (_tap_tx, mod_taps) = channel::<u8>();
    let (_err_tx, errors) = channel::<HotkeyError>();
    HotkeyService {
        control: HotkeyControl::none(),
        events: rx,
        mod_taps,
        errors,
    }
}
