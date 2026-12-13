//! macOS 菜单栏图标：NSStatusItem + NSMenu。
//!
//! # 线程模型
//!
//! AppKit 的状态栏项只能在主线程创建与修改。`spawn` 由 `App::new` 在主线程调用，
//! 但那时 winit 的事件循环还没建（NSApp 未初始化），因此这里**只登记通道**，
//! 真正的 NSStatusItem 在首帧的 `pump`（主线程、事件循环已就绪）里懒建。
//!
//! 主线程每帧调一次 `pump`：把 `TrayControl` 发来的显隐指令落到图标上。
//! 指令只在开关切换 / 启动时发一次，不是每帧重画菜单。
//!
//! # 菜单动作
//!
//! 每个 NSMenuItem 的 tag 就是 `TrayAction` 的下标，target 是一个自建的
//! NSObject 子类；点击时把动作塞回通道并叫醒界面。

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{define_class, msg_send, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem};
use objc2_foundation::NSString;

use crate::api::tray::{
    connected_tray_with_kick, unsupported_tray, TrayAction, TrayBackend, TrayCommand, TrayControl,
    TrayLabels,
};

pub struct MacTray;

impl TrayBackend for MacTray {
    fn supported(&self) -> bool {
        true
    }

    fn spawn(&self, wake: Arc<dyn Fn() + Send + Sync>) -> (TrayControl, Receiver<TrayAction>) {
        if MainThreadMarker::new().is_none() {
            // 状态栏项只能在主线程建；不在主线程时不假装成功。
            return unsupported_tray();
        }
        let (cmd_tx, cmd_rx) = channel::<TrayCommand>();
        let (action_tx, action_rx) = channel::<TrayAction>();
        let icon_ready = Arc::new(AtomicBool::new(false));
        HANDLE.with(|slot| {
            *slot.borrow_mut() = Some(Handle {
                rx: cmd_rx,
                tx: action_tx,
                wake,
                item: None,
                target: None,
                labels: None,
                visible: false,
                icon_ready: icon_ready.clone(),
            });
        });
        (
            connected_tray_with_kick(cmd_tx, Arc::new(|| {}), icon_ready, Arc::new(AtomicBool::new(false))),
            action_rx,
        )
    }

    fn pump(&self) {
        pump();
    }
}

/// 主线程每帧调用：把待处理的显隐指令落到状态栏项上。
pub fn pump() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    HANDLE.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let Some(handle) = borrow.as_mut() else {
            return;
        };
        while let Ok(cmd) = handle.rx.try_recv() {
            match cmd {
                TrayCommand::SetVisible { visible, labels } => {
                    handle.apply(mtm, visible, *labels);
                }
                // macOS 的托盘气泡要接 UserNotifications（需要用户授权），
                // 暂不实现；更新就绪仍有 Toast + 关于页徽标兜底。
                TrayCommand::Notify { .. } => {}
                TrayCommand::SetTip { tip } => handle.set_tip(mtm, &tip),
            }
        }
    });
}

struct Handle {
    rx: Receiver<TrayCommand>,
    tx: Sender<TrayAction>,
    wake: Arc<dyn Fn() + Send + Sync>,
    item: Option<Retained<NSStatusItem>>,
    target: Option<Retained<TrayTarget>>,
    labels: Option<TrayLabels>,
    visible: bool,
    icon_ready: Arc<AtomicBool>,
}

impl Handle {
    fn apply(&mut self, mtm: MainThreadMarker, visible: bool, labels: TrayLabels) {
        if !visible {
            if let Some(item) = self.item.as_ref() {
                item.setVisible(false);
            }
            self.visible = false;
            self.icon_ready.store(false, Ordering::Release);
            return;
        }
        self.ensure_item(mtm);
        if self.labels.as_ref() != Some(&labels) {
            self.rebuild_menu(mtm, &labels);
            self.labels = Some(labels);
        }
        if let Some(item) = self.item.as_ref() {
            item.setVisible(true);
        }
        self.visible = true;
        self.icon_ready.store(true, Ordering::Release);
    }

    fn set_tip(&mut self, mtm: MainThreadMarker, tip: &str) {
        if let Some(button) = self.item.as_ref().and_then(|item| item.button(mtm)) {
            button.setToolTip(Some(&NSString::from_str(tip)));
        }
    }

    fn ensure_item(&mut self, mtm: MainThreadMarker) {
        if self.item.is_some() {
            return;
        }
        let target = TrayTarget::new(self.tx.clone(), self.wake.clone());
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);
        if let Some(button) = item.button(mtm) {
            // 菜单栏图标用系统符号（模板图，跟随深浅色）；缺失时退回文字标题。
            if let Some(image) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str("camera.viewfinder"),
                Some(&NSString::from_str("Padada")),
            ) {
                image.setTemplate(true);
                image.setSize(objc2_foundation::NSSize::new(18.0, 18.0));
                button.setImage(Some(&image));
            }
            button.setToolTip(Some(&NSString::from_str("Padada")));
        }
        self.item = Some(item);
        self.target = Some(target);
    }

    fn rebuild_menu(&mut self, mtm: MainThreadMarker, labels: &TrayLabels) {
        let Some(item) = self.item.as_ref() else {
            return;
        };
        let Some(target) = self.target.as_ref() else {
            return;
        };
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let action_item = |title: &str, tag: isize| {
            let menu_item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(title),
                    Some(sel!(menuItemClicked:)),
                    &NSString::from_str(""),
                )
            };
            menu_item.setTag(tag);
            unsafe { menu_item.setTarget(Some(target)) };
            menu_item
        };
        let submenu = |title: &str, items: &[(&str, isize)]| {
            let sub = NSMenu::new(mtm);
            sub.setAutoenablesItems(false);
            for (t, tag) in items {
                sub.addItem(&action_item(t, *tag));
            }
            let parent = action_item(title, -1);
            parent.setSubmenu(Some(&sub));
            parent
        };
        menu.addItem(&action_item(&labels.screenshot, 0));
        menu.addItem(&action_item(&labels.fullscreen, 1));
        menu.addItem(&action_item(&labels.record, 5));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&submenu(
            &labels.crossborder,
            &[
                (&labels.translate, 10),
                (&labels.compare, 11),
                (&labels.scroll, 12),
                (&labels.ocr, 13),
            ],
        ));
        menu.addItem(&submenu(
            &labels.ecommerce,
            &[
                (&labels.credential, 14),
                (&labels.steps, 15),
                (&labels.chat_stitch, 16),
                (&labels.upload_after, 17),
            ],
        ));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&action_item(&labels.clipboard_image, 6));
        menu.addItem(&action_item(&labels.history, 7));
        menu.addItem(&action_item(&labels.qrcode, 3));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&action_item(&labels.settings, 8));
        menu.addItem(&action_item(&labels.quit, 9));
        item.setMenu(Some(&menu));
    }
}

thread_local! {
    /// 状态栏项只能活在主线程；用 thread_local 而不是全局静态，
    /// 避免把非 Send 的 AppKit 对象硬塞进 `Mutex`。
    static HANDLE: RefCell<Option<Handle>> = const { RefCell::new(None) };
}

struct TrayTargetIvars {
    tx: Mutex<Sender<TrayAction>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "PadadaTrayTarget"]
    #[ivars = TrayTargetIvars]
    struct TrayTarget;

    impl TrayTarget {
        #[unsafe(method(menuItemClicked:))]
        fn menu_item_clicked(&self, sender: &NSMenuItem) {
            let Some(action) = action_for_tag(sender.tag()) else {
                return;
            };
            if let Ok(tx) = self.ivars().tx.lock() {
                let _ = tx.send(action);
            }
            (self.ivars().wake)();
        }
    }
);

impl TrayTarget {
    fn new(tx: Sender<TrayAction>, wake: Arc<dyn Fn() + Send + Sync>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(TrayTargetIvars {
            tx: Mutex::new(tx),
            wake,
        });
        unsafe { msg_send![super(this), init] }
    }
}

/// tag 与 `TrayAction` 的固定顺序一一对应，菜单构建与点击共用这一份。
fn action_for_tag(tag: isize) -> Option<TrayAction> {
    Some(match tag {
        0 => TrayAction::Screenshot,
        1 => TrayAction::CaptureFullScreen,
        2 => TrayAction::MergeImages,
        3 => TrayAction::QrCode,
        4 => TrayAction::Upload,
        5 => TrayAction::Record,
        6 => TrayAction::ClipboardImage,
        7 => TrayAction::History,
        8 => TrayAction::Settings,
        9 => TrayAction::Quit,
        10 => TrayAction::TranslateShot,
        11 => TrayAction::CompareSideBySide,
        12 => TrayAction::ScrollCapture,
        13 => TrayAction::OcrExtract,
        14 => TrayAction::CredentialShot,
        15 => TrayAction::StepShot,
        16 => TrayAction::ChatStitch,
        17 => TrayAction::UploadAfterShot,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_menu_tag_maps_to_a_distinct_action() {
        let mut seen = std::collections::BTreeSet::new();
        for tag in 0..18 {
            let action = action_for_tag(tag).expect("tag must map");
            assert!(seen.insert(format!("{action:?}")));
        }
        assert_eq!(action_for_tag(18), None);
        assert_eq!(action_for_tag(-1), None);
    }
}