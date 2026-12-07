//! 菜单栏 / 托盘图标。
//!
//! macOS 是状态栏图标，Windows 是通知区域图标。上层只发「显不显示」和
//! 「用户点了哪一项」，不关心图标画在哪。

use std::sync::mpsc::{channel, Receiver, Sender};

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
#[derive(Clone, Debug)]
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
}

impl TrayControl {
    pub fn set_visible(&self, visible: bool, labels: TrayLabels) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(TrayCommand::SetVisible { visible, labels });
        }
    }
}

/// 菜单栏 / 托盘。
pub trait TrayBackend: Send + Sync {
    fn supported(&self) -> bool;

    /// 拉起托盘线程。图标默认不显示，等 `set_visible(true)`。
    /// 不支持时返回一个发不出去的控制器和一条已经关闭的通道。
    fn spawn(&self) -> (TrayControl, Receiver<TrayAction>);
}

/// macOS 占位与 Linux 预留共用这一份：没有第二套「空通道」写法。
///
/// Windows 构建不会引用它，所以这里压掉 dead_code；另外两个平台的托盘实现会调用。
#[allow(dead_code)]
pub fn unsupported_tray() -> (TrayControl, Receiver<TrayAction>) {
    let (_tx, rx) = channel();
    (TrayControl { tx: None }, rx)
}

/// 由**有真实托盘实现**的平台后端调用（当前是 Windows）。
/// macOS 走 `unsupported_tray()`，所以这里在 macOS 构建中是 dead_code。
#[allow(dead_code)]
pub(crate) fn connected_tray(tx: Sender<TrayCommand>) -> TrayControl {
    TrayControl { tx: Some(tx) }
}
