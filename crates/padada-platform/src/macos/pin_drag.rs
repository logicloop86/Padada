//! 贴图拖出（macOS）：从贴图窗口发起一次真正的文件拖放。
//!
//! # 做法
//!
//! egui 已经吃掉了鼠标事件，拿不到原生的 mouseDragged，所以这里：
//! 1. 把图写成临时 PNG；
//! 2. 用 `NSPasteboardItem` 装 `public.file-url`；
//! 3. 造一个 `leftMouseDown` 事件（位置取当前鼠标在窗口内的坐标）；
//! 4. 对贴图窗口的 contentView 调 `beginDraggingSessionWithItems:event:source:`。
//!
//! 拖拽会话会阻塞在 `beginDraggingSession` 里直到用户松手，和 Windows 的
//! `SHDoDragDrop` 行为一致。调用点本来就在主线程（egui 的绘制回调），不再切队列。
//!
//! # 为什么是文件而不是图片数据
//!
//! CapCap 的拖出语义是「把这张图当文件送到别的应用」：Finder 里落成 png，
//! 聊天窗口里变成待发送图片。只放 TIFF/PNG 数据的话，Finder 收不到。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use image::RgbaImage;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSEvent, NSEventModifierFlags, NSEventType, NSGraphicsContext, NSPasteboardItem,
    NSPasteboardTypeFileURL,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString, NSURL};

use crate::api::{DragBackend, PlatformError};

pub struct MacDrag;

impl DragBackend for MacDrag {
    fn supported(&self) -> bool {
        true
    }

    fn drag_out(&self, title: &str, image: &RgbaImage) -> Result<(), PlatformError> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| PlatformError::Failed(anyhow::anyhow!("拖出必须在主线程执行")))?;
        let path = write_temp_png(image)?;
        let app = NSApplication::sharedApplication(mtm);
        let windows = app.windows();
        let Some(window) = windows.iter().find(|w| w.title().to_string() == title) else {
            return Err(PlatformError::Failed(anyhow::anyhow!(
                "贴图窗口尚未创建：{title}"
            )));
        };
        let Some(view) = window.contentView() else {
            return Err(PlatformError::Failed(anyhow::anyhow!(
                "贴图窗口没有 contentView"
            )));
        };

        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let board = NSPasteboardItem::new();
        let file_url = unsafe { NSPasteboardTypeFileURL };
        let wrote = board.setString_forType(&url.absoluteString().unwrap(), file_url);
        if !wrote {
            return Err(PlatformError::Failed(anyhow::anyhow!(
                "写入拖拽剪贴板失败"
            )));
        }
        let writer = ProtocolObject::from_ref(&*board);
        let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), writer);

        // 拖动图跟着鼠标：以当前指针在窗口内的位置为中心画一个 48pt 的方块。
        let screen_point = NSEvent::mouseLocation();
        let local = window.convertPointFromScreen(screen_point);
        let frame = NSRect::new(
            NSPoint::new(local.x - 24.0, local.y - 24.0),
            NSSize::new(48.0, 48.0),
        );
        item.setDraggingFrame(frame);

        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDown,
            local,
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None::<&NSGraphicsContext>,
            0,
            1,
            0.0,
        )
        .ok_or_else(|| PlatformError::Failed(anyhow::anyhow!("构造拖拽事件失败")))?;

        let source = DragSource::new(mtm);
        let items = NSArray::from_retained_slice(&[item]);
        let protocol = ProtocolObject::from_ref(&*source);
        let _session = view.beginDraggingSessionWithItems_event_source(&items, &event, protocol);
        Ok(())
    }
}

/// 临时 PNG 放在系统临时目录，按「进程号 + 纳秒」命名，避免连续拖出互相覆盖。
fn write_temp_png(image: &RgbaImage) -> Result<PathBuf, PlatformError> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "padada-drag-{}-{stamp}.png",
        std::process::id()
    ));
    image
        .save(&path)
        .map_err(|e| PlatformError::Failed(anyhow::anyhow!("写入临时图片失败：{e}")))?;
    Ok(path)
}

#[derive(Default)]
struct DragSourceIvars;

define_class!(
    #[unsafe(super(objc2::runtime::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PadadaDragSource"]
    #[ivars = DragSourceIvars]
    struct DragSource;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for DragSource {}

    // SAFETY: `NSDraggingSource` has no safety requirements.
    unsafe impl NSDraggingSource for DragSource {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operation_mask(
            &self,
            _session: &NSDraggingSession,
            _context: NSDraggingContext,
        ) -> NSDragOperation {
            // 拖到别的应用永远是「复制」，源文件不搬走。
            NSDragOperation::Copy
        }
    }
);

impl DragSource {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(DragSourceIvars);
        unsafe { msg_send![super(this), init] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_png_is_written_and_unique() {
        let img = RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]));
        let a = write_temp_png(&img).expect("写入临时图");
        let b = write_temp_png(&img).expect("再写一张");
        assert_ne!(a, b);
        assert!(a.is_file() && b.is_file());
        let _ = std::fs::remove_file(a);
        let _ = std::fs::remove_file(b);
    }
}