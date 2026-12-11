//! 菜单栏 / 托盘图标。
//!
//! macOS 是状态栏图标，Windows 是通知区域图标。上层只发「显不显示」和
//! 「用户点了哪一项」，不关心图标画在哪。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// 用户从托盘菜单点到的动作。
///
/// 只放现在确实能做的事。录制、合并、上传、检查更新在对应功能落地之前
/// 不进菜单，避免点了没有反应。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    /// 开始框选截图
    Screenshot,
    /// 直接截全屏（不框选）
    CaptureFullScreen,
    /// 合并多张图片
    MergeImages,
    /// 剪贴板文本生成二维码
    QrCode,
    /// 上传当前画布
    Upload,
    /// 开始/停止录制
    Record,
    /// 把剪贴板图片作为编辑源
    ClipboardImage,
    /// 打开独立历史弹窗
    History,
    /// 打开设置窗口
    Settings,
    /// 退出进程
    Quit,
}

/// 菜单上的三句文案。由 app 按当前语言填好再交下来，平台层不自己翻译。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayLabels {
    pub screenshot: String,
    pub fullscreen: String,
    pub merge: String,
    pub qrcode: String,
    pub upload: String,
    pub record: String,
    pub clipboard_image: String,
    pub history: String,
    pub settings: String,
    pub quit: String,
}

/// 发给托盘线程的指令。
///
/// 只有 Windows 有真实的托盘线程去消费它；macOS / Linux 走高亮的
/// `unsupported_tray()`（发不出去的控制器），因此这两个字段在
/// macOS 构建里"never read"。api/ 禁用 cfg，所以用 allow 压掉。
pub enum TrayCommand {
    #[allow(dead_code)]
    SetVisible { visible: bool, labels: TrayLabels },
}

/// 控制已经在跑的托盘线程。不支持的平台上发送会被丢掉。
pub struct TrayControl {
    tx: Option<Sender<TrayCommand>>,
    /// 指令进通道后叫醒阻塞的托盘消息循环。
    kick: Option<Arc<dyn Fn() + Send + Sync>>,
    /// 托盘图标是否真的挂到了通知区。
    ///
    /// 低完整性进程（例如从带 Low 标签的目录启动）调 `Shell_NotifyIcon` 会被
    /// UIPI 拒绝；此时若还把窗口藏起来，用户就再也找不回来了。
    icon_ready: Arc<AtomicBool>,
}

impl TrayControl {
    pub fn set_visible(&self, visible: bool, labels: TrayLabels) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(TrayCommand::SetVisible { visible, labels });
        }
        if let Some(kick) = &self.kick {
            kick();
        }
    }

    /// 图标是否已经在通知区里。没有就别把窗口藏起来。
    pub fn icon_ready(&self) -> bool {
        self.icon_ready.load(Ordering::Acquire)
    }
}

/// 菜单栏 / 托盘。
pub trait TrayBackend: Send + Sync {
    fn supported(&self) -> bool;

    /// 拉起托盘线程。图标默认不显示，等 `set_visible(true)`。
    /// 不支持时返回一个发不出去的控制器和一条已经关闭的通道。
    ///
    /// `wake` 在用户点了菜单之后调用，让主线程去收 `TrayAction`。
    fn spawn(
        &self,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> (TrayControl, Receiver<TrayAction>);

    /// 主线程每帧调用一次（macOS 用懒建 NSStatusItem）。
    ///
    /// 默认空实现：Windows/Linux 的托盘线程自己跑消息循环，不需要主线程泵。
    fn pump(&self) {}
}

/// macOS 占位与 Linux 预留共用这一份：没有第二套「空通道」写法。
///
/// Windows 构建不会引用它，所以这里压掉 dead_code；另外两个平台的托盘实现会调用。
#[allow(dead_code)]
pub fn unsupported_tray() -> (TrayControl, Receiver<TrayAction>) {
    let (_tx, rx) = channel();
    (
        TrayControl {
            tx: None,
            kick: None,
            icon_ready: Arc::new(AtomicBool::new(false)),
        },
        rx,
    )
}

/// 由**有真实托盘实现**的平台后端调用（当前是 Windows）。
/// macOS 走 `unsupported_tray()`，所以这里在 macOS 构建中是 dead_code。
#[allow(dead_code)]
pub(crate) fn connected_tray(tx: Sender<TrayCommand>) -> TrayControl {
    TrayControl {
        tx: Some(tx),
        kick: None,
        icon_ready: Arc::new(AtomicBool::new(false)),
    }
}

/// Windows 托盘线程阻塞在 `GetMessage` 上，发指令之后还要 `PostMessage` 才醒得来。
///
/// `icon_ready` 由托盘线程在 `Shell_NotifyIcon(NIM_ADD)` 成功后置位，
/// 上层据此判断「关窗口时能不能安全地藏到托盘里」。
#[allow(dead_code)]
pub(crate) fn connected_tray_with_kick(
    tx: Sender<TrayCommand>,
    kick: Arc<dyn Fn() + Send + Sync>,
    icon_ready: Arc<AtomicBool>,
) -> TrayControl {
    TrayControl {
        tx: Some(tx),
        kick: Some(kick),
        icon_ready,
    }
}
