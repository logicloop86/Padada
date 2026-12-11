//! 系统授权状态（macOS 实现）。
//!
//! # 三项权限各自的真实查询方式
//!
//! | 项 | API | 说明 |
//! |---|---|---|
//! | 辅助功能 | `AXIsProcessTrusted()` | ApplicationServices，10.9+ |
//! | 屏幕录制 | `CGPreflightScreenCaptureAccess()` | CoreGraphics，10.15+，只查询不弹窗 |
//! | 麦克风 | `AVCaptureDevice.authorizationStatusForMediaType:` | AVFoundation，ObjC 类方法 |
//!
//! # 为什么麦克风要走 ObjC 消息
//!
//! 麦克风授权状态没有 C 函数入口，只有 `AVCaptureDevice` 的类方法。
//! 这里不引入 `objc2`（会为一处调用拖进整套绑定），改用最小编排：
//! 声明 `objc_msgSend` 并把调用点转换成准确签名。
//!
//! # 为什么查不到要返回 `NotDetermined` 而不是 `Denied`
//!
//! 三个值在 UI 上的文案不同：`Denied` 要引导用户去系统设置，
//! `NotDetermined` 表示「还没问过」，用户第一次触发时会看到系统弹窗。
//! 混成一个会让「刚装好、还没授权」显得像「被拒绝过」。

use std::ffi::{c_char, c_void};

use crate::api::{PermissionBackend, PermissionKind, PermissionState, PlatformError};

pub struct MacPermission;

// ---- 辅助功能 / 屏幕录制：C 函数，零风险 ----

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

pub(super) fn request_screen_capture() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess() }
}

// ---- 麦克风：AVFoundation 类方法 ----

type ObjcId = *mut c_void;

#[link(name = "AVFoundation", kind = "framework")]
extern "C" {
    static AVMediaTypeAudio: ObjcId;
}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> ObjcId;
    fn sel_registerName(name: *const c_char) -> ObjcId;
}

/// `AVAuthorizationStatus`：0 未决定、1 受限、2 拒绝、3 已授权。
fn microphone_status() -> Option<i64> {
    // objc_msgSend 必须按真实签名调用。这里只有「类方法、一个对象参数、
    // 返回 NSInteger」这一种形状，单独 cast 一次即可，不需要全局 trampoline。
    type MsgSendClass = unsafe extern "C" fn(ObjcId, ObjcId, ObjcId) -> i64;
    extern "C" {
        fn objc_msgSend();
    }

    unsafe {
        let cls = objc_getClass(c"AVCaptureDevice".as_ptr());
        if cls.is_null() {
            return None;
        }
        let sel = sel_registerName(c"authorizationStatusForMediaType:".as_ptr());
        let f: MsgSendClass = std::mem::transmute(objc_msgSend as *const ());
        Some(f(cls, sel, AVMediaTypeAudio))
    }
}

/// 主动申请麦克风权限；已授权立即返回 true，被拒返回 false。
///
/// `AVCaptureDevice.requestAccessForMediaType:completionHandler:` 的回调在任意
/// 队列上执行，用通道把结果同步回来即可，不依赖 run loop。
pub(super) fn request_microphone() -> bool {
    match microphone_status() {
        Some(3) => return true,
        Some(2) | Some(1) => return false,
        _ => {}
    }
    use std::sync::mpsc;
    use std::time::Duration;

    type MsgSendRequest = unsafe extern "C" fn(ObjcId, ObjcId, ObjcId, *mut c_void);
    extern "C" {
        fn objc_msgSend();
    }

    let (tx, rx) = mpsc::channel::<bool>();
    // ObjC 的 BOOL 是 signed char；block2 对 bool 参数不会自动映射。
    let block = block2::RcBlock::new(move |granted: i8| {
        let _ = tx.send(granted != 0);
    });
    unsafe {
        let cls = objc_getClass(c"AVCaptureDevice".as_ptr());
        if cls.is_null() {
            return false;
        }
        let sel = sel_registerName(c"requestAccessForMediaType:completionHandler:".as_ptr());
        let f: MsgSendRequest = std::mem::transmute(objc_msgSend as *const ());
        let block_ptr = &*block as *const block2::Block<dyn Fn(i8)> as *mut c_void;
        f(cls, sel, AVMediaTypeAudio, block_ptr);
    }
    rx.recv_timeout(Duration::from_secs(30)).unwrap_or(false)
}

impl PermissionBackend for MacPermission {
    fn state(&self, kind: PermissionKind) -> PermissionState {
        match kind {
            PermissionKind::Assistive => {
                if unsafe { AXIsProcessTrusted() } {
                    PermissionState::Granted
                } else {
                    PermissionState::Denied
                }
            }
            PermissionKind::ScreenCapture => {
                if unsafe { CGPreflightScreenCaptureAccess() } {
                    PermissionState::Granted
                } else {
                    PermissionState::Denied
                }
            }
            PermissionKind::Microphone => match microphone_status() {
                Some(3) => PermissionState::Granted,
                Some(0) => PermissionState::NotDetermined,
                Some(_) => PermissionState::Denied,
                // 拿不到（系统过旧 / 类缺失）就降级成「未决定」，
                // 不谎报成「已授权」，也不谎报成「被拒绝」。
                None => PermissionState::NotDetermined,
            },
        }
    }

    fn open_settings(&self, kind: PermissionKind) -> Result<(), PlatformError> {
        // 深链到具体面板，用户少点三层。锚点见 Apple 文档 "Privacy preference pane"。
        let anchor = match kind {
            PermissionKind::Assistive => "Privacy_Accessibility",
            PermissionKind::ScreenCapture => "Privacy_ScreenCapture",
            PermissionKind::Microphone => "Privacy_Microphone",
        };
        if matches!(kind, PermissionKind::ScreenCapture) {
            // 未授权时先走一次正式请求，系统会把本进程列入清单并弹窗，
            // 用户之后在设置里能直接看到 Padada 这一条。
            request_screen_capture();
        }
        let url = format!("x-apple.systempreferences:com.apple.preference.security?{anchor}");
        let status = std::process::Command::new("open").arg(&url).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::Failed(anyhow::anyhow!("打开系统设置失败")))
        }
    }
}
