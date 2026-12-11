//! 进程提权：以管理员权限重新启动本程序。
//!
//! # 为什么这是一项平台能力
//!
//! Windows 的 UIPI 会挡住低完整性进程对「前台是更高完整性窗口」时的键盘观察：
//! Raw Input 的 `WM_INPUT`、`GetAsyncKeyState`、键盘钩子全部收不到。
//! 任务管理器、事件查看器这类自带 `autoElevate` 的程序一进前台，双击 Ctrl 就
//! 静默失效（2026-12-11 实测：任务管理器前台时，本进程 Raw Input 与轮询均为零）。
//! 这是权限边界，不是热键注册的问题；唯一不改产品形态的解法是把进程提到高完整性。
//!
//! macOS 的「辅助功能」是另一种授权模型；Linux 没有这个概念。
//! 三端共用本 trait，不支持的平台返回 `Unsupported`，UI 据此隐藏入口。

use super::{Capability, PlatformError};

/// 提权重启时追加的命令行标记。
///
/// 旧进程把新进程拉起来后立刻退出，但「立刻」与新进程抢单实例锁之间存在时间差；
/// 带这个标记的实例会在拿不到锁时**短暂重试**，而不是把自己当成第二个实例退掉。
pub const RESTART_FLAG: &str = "--elevated-restart";

pub trait ElevationBackend: Send + Sync {
    /// 此平台是否支持「以管理员身份重启」。
    fn supported(&self) -> bool;

    /// 当前进程是否已经处于高完整性（管理员）。
    fn is_elevated(&self) -> bool;

    /// 以管理员身份重新启动本程序。
    ///
    /// 成功返回时新进程已经拉起，调用方应立刻退出当前进程（让出单实例锁）。
    /// 用户取消 UAC → `PermissionDenied`；其它失败 → `Failed`。
    fn relaunch_elevated(&self) -> Result<(), PlatformError>;
}

/// 不支持提权的平台共用（macOS / Linux）：三项都表达「没有这项能力」。
///
/// 放在 api/ 而不是各平台目录，避免 mac 与 stub 各写一份一模一样的空实现。
/// Windows 构建里它不会被装配（保留只为平台分叉不产生第二份实现），故压掉 dead_code。
#[allow(dead_code)]
pub struct UnsupportedElevation;

impl ElevationBackend for UnsupportedElevation {
    fn supported(&self) -> bool {
        false
    }

    fn is_elevated(&self) -> bool {
        false
    }

    fn relaunch_elevated(&self) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(Capability::Elevation))
    }
}
