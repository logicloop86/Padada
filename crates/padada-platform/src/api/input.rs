//! 指针输入模拟（自动滚动截图用）。
//!
//! 单位约定：屏幕坐标一律 **物理像素**，与 `SetCursorPos` / `SendInput` 一致。
//! 上层（app）用 `screen_scale` 把逻辑点换成物理像素后再调用。

use crate::api::PlatformError;

pub trait InputBackend: Send + Sync {
    fn supported(&self) -> bool;

    /// 在屏幕坐标 `(x, y)` 处滚动滚轮；`notches > 0` 向下滚。
    ///
    /// 实现要保证不改变用户的鼠标最终位置：临时移到目标点、发滚轮、再移回去。
    fn scroll_at(&self, x: f32, y: f32, notches: i32) -> Result<(), PlatformError>;

    /// 结束自动滚动时把指针还原到第一次滚动前的位置。不支持的平台不用实现。
    fn restore_cursor(&self) {}
}

/// 暂不支持输入模拟的平台（macOS 未接入 / Linux 预留）。
///
/// Windows 构建里不会被构造，但接口层不允许写 cfg，所以这里统一压掉 dead_code。
#[allow(dead_code)]
pub struct UnsupportedInput;

impl InputBackend for UnsupportedInput {
    fn supported(&self) -> bool {
        false
    }

    fn scroll_at(&self, _x: f32, _y: f32, _notches: i32) -> Result<(), PlatformError> {
        Err(PlatformError::Failed(anyhow::anyhow!(
            "当前平台不支持模拟滚轮"
        )))
    }
}
