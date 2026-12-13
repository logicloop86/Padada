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
    // ---- 跨境运营子菜单 ----
    /// 截图即译（框选后自动识别并翻译）
    TranslateShot,
    /// 竞品并排对比（与上一张横排 A|B）
    CompareSideBySide,
    /// 网页长截图（滚动拼接）
    ScrollCapture,
    /// 提取外文文案 OCR
    OcrExtract,
    // ---- 电商客服子菜单 ----
    /// 凭证截图（默认马赛克 + 凭证水印）
    CredentialShot,
    /// 步骤图说明（默认序号工具）
    StepShot,
    /// 聊天 / 订单竖拼（历史最近直拼）
    ChatStitch,
    /// 截后直传图床
    UploadAfterShot,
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
    // ---- 两个业务子菜单 ----
    pub crossborder: String,
    pub translate: String,
    pub compare: String,
    pub scroll: String,
    pub ocr: String,
    pub ecommerce: String,
    pub credential: String,
    pub steps: String,
    pub chat_stitch: String,
    pub upload_after: String,
}

/// 发给托盘线程的指令。
///
/// 只有 Windows 有真实的托盘线程去消费它；macOS / Linux 走高亮的
/// `unsupported_tray()`（发不出去的控制器），因此这两个字段在
/// macOS 构建里"never read"。api/ 禁用 cfg，所以用 allow 压掉。
pub enum TrayCommand {
    #[allow(dead_code)]
    // labels 很大（约 480B），装箱避免把整个通道消息撑大。
    SetVisible {
        visible: bool,
        labels: Box<TrayLabels>,
    },
    /// 非阻塞气泡提示（Windows 通知区域；不支持气泡的平台忽略）。
    Notify { title: String, body: String },
    /// 更新托盘图标的悬停提示（下载进度等）。
    SetTip { tip: String },
}

/// 控制已经在跑的托盘线程。不支持的平台上发送会被丢掉。
pub struct TrayControl {
    tx: Option<Sender<TrayCommand>>,
    /// 指令进通道后叫醒阻塞的托盘消息循环。
    kick: Option<Arc<dyn Fn() + Send + Sync>>,
    /// 通知区里现在确实有这枚图标。
    ///
    /// Explorer 把图标清掉、或 `Shell_NotifyIcon` 失败时为 false。
    /// 这时不能把窗口藏到屏幕外，否则用户没有入口把它叫回来。
    icon_ready: Arc<AtomicBool>,
    /// 主线程要不要显示图标。托盘线程每轮都读它。
    ///
    /// 只靠通道会丢：叫醒消息若赶在窗口建好之前发出，或者定时器那一轮
    /// 没读到，图标就一直不出现。这个原子和通道写在同一次 `set_visible` 里，
    /// 托盘线程不用等那条消息也能把图标挂上。
    want_visible: Arc<AtomicBool>,
}

impl TrayControl {
    pub fn set_visible(&self, visible: bool, labels: TrayLabels) {
        self.want_visible.store(visible, Ordering::Release);
        if let Some(tx) = &self.tx {
            let _ = tx.send(TrayCommand::SetVisible {
                visible,
                labels: Box::new(labels),
            });
        }
        if let Some(kick) = &self.kick {
            kick();
        }
    }

    /// 弹一条托盘气泡提示。不支持托盘气泡的平台会静默丢弃，
    /// 调用方仍需用页面内徽标/Toast 兜底。
    pub fn notify(&self, title: impl Into<String>, body: impl Into<String>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(TrayCommand::Notify {
                title: title.into(),
                body: body.into(),
            });
        }
        if let Some(kick) = &self.kick {
            kick();
        }
    }

    /// 更新托盘图标的悬停提示（下载进度 41% 之类）。
    pub fn set_tip(&self, tip: impl Into<String>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(TrayCommand::SetTip { tip: tip.into() });
        }
        if let Some(kick) = &self.kick {
            kick();
        }
    }

    /// 图标是否正在通知区域里。没有就别把窗口藏起来。
    pub fn icon_ready(&self) -> bool {
        self.icon_ready.load(Ordering::Acquire)
    }

    /// 等托盘线程把图标删掉（退出前调用）。
    ///
    /// process::exit 不会等后台线程，直接退出会在通知区留一枚灰色幽灵图标，
    /// 直到用户把鼠标划过去才消失。这里最多等 timeout，超时也照常退出。
    pub fn wait_icon_removed(&self, timeout: std::time::Duration) {
        let start = std::time::Instant::now();
        while self.icon_ready() && start.elapsed() < timeout {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

/// 菜单栏 / 托盘。
pub trait TrayBackend: Send + Sync {
    fn supported(&self) -> bool;

    /// 拉起托盘线程。图标默认不显示，等 `set_visible(true)`。
    /// 不支持时返回一个发不出去的控制器和一条已经关闭的通道。
    ///
    /// `wake` 在用户点了菜单之后调用，让主线程去收 `TrayAction`。
    fn spawn(&self, wake: Arc<dyn Fn() + Send + Sync>) -> (TrayControl, Receiver<TrayAction>);

    /// 主线程每帧调用一次（macOS 用懒建 NSStatusItem）；Windows/Linux 默认空实现。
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
            want_visible: Arc::new(AtomicBool::new(false)),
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
        want_visible: Arc::new(AtomicBool::new(false)),
    }
}

/// Windows 托盘线程阻塞在 `GetMessage` 上，发指令之后还要 `PostMessage` 才醒得来。
#[allow(dead_code)]
pub(crate) fn connected_tray_with_kick(
    tx: Sender<TrayCommand>,
    kick: Arc<dyn Fn() + Send + Sync>,
    icon_ready: Arc<AtomicBool>,
    want_visible: Arc<AtomicBool>,
) -> TrayControl {
    TrayControl {
        tx: Some(tx),
        kick: Some(kick),
        icon_ready,
        want_visible,
    }
}
