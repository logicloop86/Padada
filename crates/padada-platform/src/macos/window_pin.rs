//! 跨虚拟桌面贴图（macOS）：`NSWindowCollectionBehaviorCanJoinAllSpaces`。
//!
//! macOS 没有「把这个窗口钉到所有 Space」的公开开关，等价物是窗口的
//! `collectionBehavior`：
//! - `CanJoinAllSpaces`：切 Space 时窗口跟着出现；
//! - `Stationary`：Mission Control 里不参与移动；
//! - `FullScreenAuxiliary`：别的应用全屏时仍可见（贴图本来就该浮在上面）。
//!
//! 贴图窗口是 winit 通过 egui deferred viewport 建的独立 NSWindow，没有句柄
//! 传下来，只能按窗口标题回查——标题里带自增序号，不会认错。
//!
//! # 线程
//!
//! 调用方在后台线程里重试等窗口建好（首帧前 NSWindow 还不存在）。AppKit 要求
//! 主线程，所以这里用 `dispatch_sync` 切到主队列执行；如果本来就在主线程，
//! 直接原地执行，避免自己等自己。

use std::sync::{Arc, Mutex};

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWindowCollectionBehavior};

use crate::api::{PlatformError, WindowPinBackend};

pub struct MacWindowPin;

impl WindowPinBackend for MacWindowPin {
    fn supported(&self) -> bool {
        true
    }

    fn set_pinned(&self, title: &str, pinned: bool) -> Result<(), PlatformError> {
        let title = title.to_string();
        on_main(move || apply(&title, pinned))
    }
}

fn apply(title: &str, pinned: bool) -> Result<(), PlatformError> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Err(PlatformError::Failed(anyhow::anyhow!(
            "跨桌面设置必须在主线程执行"
        )));
    };
    let app = NSApplication::sharedApplication(mtm);
    let windows = app.windows();
    let Some(window) = windows.iter().find(|w| w.title().to_string() == title) else {
        // 调用方按这段文字判断「窗口还没建好，继续等」。
        return Err(PlatformError::Failed(anyhow::anyhow!(
            "贴图窗口尚未创建：{title}"
        )));
    };
    let mut behavior = window.collectionBehavior();
    let flags = NSWindowCollectionBehavior::CanJoinAllSpaces
        | NSWindowCollectionBehavior::Stationary
        | NSWindowCollectionBehavior::FullScreenAuxiliary;
    if pinned {
        behavior.insert(flags);
    } else {
        behavior.remove(flags);
    }
    window.setCollectionBehavior(behavior);
    Ok(())
}

/// 到主线程跑一段 AppKit 调用并取回结果。已在主线程则原地执行。
fn on_main<T, F>(work: F) -> T
where
    T: Send,
    F: FnOnce() -> T + Send,
{
    if MainThreadMarker::new().is_some() {
        return work();
    }
    let slot = Arc::new(Mutex::new(None));
    let out = slot.clone();
    dispatch2::DispatchQueue::main().exec_sync(move || {
        *out.lock().unwrap_or_else(|e| e.into_inner()) = Some(work());
    });
    let result = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
    result.expect("主队列同步任务必须写回结果")
}