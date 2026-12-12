//! 全局快捷键分发、倒计时视图、剪贴板/全屏入口。
//!
//! 这里只做「收到一个动作后走哪个用例」，不重复 capture/edit/output 里已有的实现。
//! 按职责拆成 hotkey / capture / scroll / clipboard / upload / translate / ocr。

mod capture;
mod clipboard;
mod hotkey;
pub(crate) mod ocr;
mod scroll;
mod translate;
mod upload;

/// 按选区裁一张帧（长截图拼接触点用）。
fn crop_frame(img: &image::RgbaImage, sel: padada_core::Rect) -> Option<image::RgbaImage> {
    let x = sel.x.round().max(0.0) as u32;
    let y = sel.y.round().max(0.0) as u32;
    let w = sel.w.round().max(1.0) as u32;
    let h = sel.h.round().max(1.0) as u32;
    let x1 = (x + w).min(img.width());
    let y1 = (y + h).min(img.height());
    if x1 <= x || y1 <= y || x >= img.width() || y >= img.height() {
        return None;
    }
    Some(image::imageops::crop_imm(img, x, y, x1 - x, y1 - y).to_image())
}
