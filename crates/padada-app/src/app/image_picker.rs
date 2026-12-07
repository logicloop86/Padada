//! Native image selection and decoding outside the editor's frame loop.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use egui::Context;
use image::RgbaImage;
use padada_core::i18n::tr;
use padada_core::Lang;
use rfd::{AsyncFileDialog, FileHandle};

use super::{App, Mode};

#[derive(Clone, Copy)]
pub(super) enum ImagePick {
    Open,
    Insert,
    Merge,
}

type PickResult = Result<Option<RgbaImage>, String>;

pub(super) struct ImagePicker {
    dialog: AsyncFileDialog,
    pending: Option<(ImagePick, Receiver<PickResult>)>,
}

impl ImagePicker {
    pub(super) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let dialog = AsyncFileDialog::new();
        // An owned picker stays above the full-screen, always-on-top editor.
        let dialog = match cc.winit_window() {
            Some(window) => dialog.set_parent(window.as_ref()),
            None => dialog,
        };
        Self {
            dialog,
            pending: None,
        }
    }

    pub(super) fn is_pending(&self) -> bool {
        self.pending.is_some()
    }
}

impl App {
    pub(super) fn start_image_pick(&mut self, ctx: &Context, purpose: ImagePick) {
        if self.image_picker.is_pending() {
            return;
        }
        let lang = self.settings.lang;
        let dialog = if self.mode == Mode::Hidden {
            AsyncFileDialog::new()
        } else {
            self.image_picker.dialog.clone()
        };
        let dialog = dialog
            .set_title(tr(lang, "选择图片", "Choose Images"))
            .add_filter(
                tr(lang, "图片", "Images"),
                &["png", "jpg", "jpeg", "webp", "bmp", "gif"],
            );
        let (tx, rx) = mpsc::channel();
        let wake = ctx.clone();
        match std::thread::Builder::new()
            .name("padada-image-picker".into())
            .spawn(move || {
                let result = pollster::block_on(pick_image(dialog, purpose, lang));
                let _ = tx.send(result);
                wake.request_repaint();
            }) {
            Ok(_) => {
                self.image_picker.pending = Some((purpose, rx));
                ctx.request_repaint();
            }
            Err(error) => self.toast(format!(
                "{} {error}",
                tr(
                    lang,
                    "无法打开图片选择框。",
                    "Could not open the image picker."
                )
            )),
        }
    }

    pub(super) fn poll_image_picker(&mut self, ctx: &Context) {
        let Some((purpose, rx)) = self.image_picker.pending.as_ref() else {
            return;
        };
        let purpose = *purpose;
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                // Also notice an unexpected worker exit that missed the wake-up.
                ctx.request_repaint_after(Duration::from_millis(150));
                return;
            }
            Err(TryRecvError::Disconnected) => Err(tr(
                self.settings.lang,
                "图片选择框异常关闭。",
                "The image picker closed unexpectedly.",
            )
            .into()),
        };
        self.image_picker.pending = None;
        if self.mode != Mode::Hidden {
            // The modal can deactivate the editor. Give its owner input again
            // after the dialog has fully closed, on both selection and cancel.
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        match (purpose, result) {
            (ImagePick::Insert, Ok(Some(img))) if self.mode == Mode::Edit => {
                self.insert_image_annotation(img);
                self.rebuild_preview(ctx);
            }
            (ImagePick::Open | ImagePick::Merge, Ok(Some(img))) => self.open_image_doc(ctx, img),
            (_, Err(error)) => self.toast(error),
            _ => {}
        }
    }
}

async fn pick_image(dialog: AsyncFileDialog, purpose: ImagePick, lang: Lang) -> PickResult {
    if !matches!(purpose, ImagePick::Merge) {
        return dialog
            .pick_file()
            .await
            .map(|file| decode_image(&file, lang))
            .transpose();
    }
    let Some(files) = dialog.pick_files().await else {
        return Ok(None);
    };
    let mut images = files
        .iter()
        .map(|file| decode_image(file, lang))
        .collect::<Result<Vec<_>, _>>()?;
    match images.len() {
        0 => Ok(None),
        1 => Ok(images.pop()),
        _ => padada_core::merge::stack_vertical(&images, 12, [255; 4])
            .map(Some)
            .ok_or_else(|| {
                tr(
                    lang,
                    "图片过多或尺寸过大，无法合并。",
                    "Too many images or the images are too large to combine.",
                )
                .into()
            }),
    }
}

fn decode_image(file: &FileHandle, lang: Lang) -> Result<RgbaImage, String> {
    image::open(file.path())
        .map(image::DynamicImage::into_rgba8)
        .map_err(|error| {
            format!(
                "{} {} ({error})",
                tr(lang, "无法打开图片", "Could not open image"),
                file.path().display()
            )
        })
}
