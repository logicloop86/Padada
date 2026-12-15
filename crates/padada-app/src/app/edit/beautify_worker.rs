//! 美化后台渲染：面板小预览与主画布整图各用一个后台线程，主线程只上传纹理。
//!
//! 背景：美化渲染是逐像素计算（4K 源图整图约 160ms、560 预览约 6ms）。
//! 如果在 UI 线程同步做，拖一次滑块就会卡一帧。这里采用「同一时刻只跑一个
//! 任务」的流水线：后台完成后唤醒界面，主线程上传结果；如果参数在渲染期间
//! 又变了，下一帧立刻用最新参数再跑一次。

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use image::RgbaImage;
use padada_core::beautify::BeautifySettings;
use padada_core::Doc;
use egui::Context;

use crate::app::App;

pub(crate) struct BackgroundWorker<J, R> {
    tx: Sender<J>,
    rx: Receiver<R>,
}

impl<J: Send + 'static, R: Send + 'static> BackgroundWorker<J, R> {
    pub(crate) fn spawn(
        name: &str,
        wake: Arc<dyn Fn() + Send + Sync>,
        run: impl Fn(J) -> R + Send + 'static,
    ) -> Option<Self> {
        let (job_tx, job_rx) = mpsc::channel::<J>();
        let (res_tx, res_rx) = mpsc::channel::<R>();
        std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    let res = run(job);
                    if res_tx.send(res).is_err() {
                        break;
                    }
                    wake();
                }
            })
            .ok()?;
        Some(Self { tx: job_tx, rx: res_rx })
    }

    pub(crate) fn submit(&self, job: J) -> Result<(), J> {
        self.tx.send(job).map_err(|e| e.0)
    }

    /// 返回最新结果与「后台线程是否已经退出」（例如渲染 panic）。
    pub(crate) fn poll(&self) -> (Option<R>, bool) {
        let mut latest = None;
        loop {
            match self.rx.try_recv() {
                Ok(res) => latest = Some(res),
                Err(mpsc::TryRecvError::Empty) => return (latest, false),
                Err(mpsc::TryRecvError::Disconnected) => return (latest, true),
            }
        }
    }
}

pub(crate) enum PreviewInput {
    BuildBase(Doc),
    Render { base: Arc<RgbaImage>, scale: f32 },
}

pub(crate) struct PreviewJob {
    pub base_token: u64,
    pub rev: u64,
    pub input: PreviewInput,
    pub settings: BeautifySettings,
    pub wallpaper: Option<Arc<RgbaImage>>,
}

pub(crate) struct PreviewResult {
    pub base_token: u64,
    pub rev: u64,
    pub image: RgbaImage,
    pub built_base: Option<(Arc<RgbaImage>, f32)>,
}

pub(crate) struct CanvasJob {
    pub rev: u64,
    pub source_rev: u64,
    pub src: Arc<RgbaImage>,
    pub settings: BeautifySettings,
    pub wallpaper: Option<Arc<RgbaImage>>,
    pub max_w: u32,
}

pub(crate) struct CanvasResult {
    pub rev: u64,
    pub source_rev: u64,
    pub image: RgbaImage,
    pub layout: ((u32, u32), (u32, u32)),
}

fn wake_for(ctx: &Context) -> Arc<dyn Fn() + Send + Sync> {
    let ctx = ctx.clone();
    Arc::new(move || ctx.request_repaint())
}

fn render_panel_base(doc: &Doc) -> (Arc<RgbaImage>, f32) {
    let full = padada_core::export::render(doc);
    let (w, h) = full.dimensions();
    let scale = (560.0 / w.max(h) as f32).min(1.0);
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    if (nw, nh) == (w, h) {
        (Arc::new(full), scale)
    } else {
        let small = image::imageops::resize(
            &full,
            nw,
            nh,
            image::imageops::FilterType::Triangle,
        );
        (Arc::new(small), scale)
    }
}

pub(crate) fn run_preview_job(job: PreviewJob) -> PreviewResult {
    let (base, scale, built_base) = match job.input {
        PreviewInput::BuildBase(doc) => {
            let (base, scale) = render_panel_base(&doc);
            (base.clone(), scale, Some((base, scale)))
        }
        PreviewInput::Render { base, scale } => (base, scale, None),
    };
    let image = padada_core::beautify::render_at(
        &base,
        &job.settings,
        job.wallpaper.as_deref(),
        scale,
    );
    PreviewResult {
        base_token: job.base_token,
        rev: job.rev,
        image,
        built_base,
    }
}

pub(crate) fn run_canvas_job(job: CanvasJob) -> CanvasResult {
    let out = padada_core::beautify::render(
        &job.src,
        &job.settings,
        job.wallpaper.as_deref(),
    );
    let output_size = out.dimensions();
    let offset = padada_core::beautify::content_offset(&job.settings);
    let (fw, fh) = padada_ui::tex::fit_size(output_size.0, output_size.1, job.max_w);
    let image = if (fw, fh) == output_size {
        out
    } else {
        image::imageops::resize(&out, fw, fh, image::imageops::FilterType::Triangle)
    };
    CanvasResult {
        rev: job.rev,
        source_rev: job.source_rev,
        image,
        layout: (output_size, offset),
    }
}

impl App {
    /// 文档/截图变化时，面板缩略预览的源图缓存失效。
    pub(crate) fn invalidate_beautify_preview_base(&mut self) {
        self.beautify_preview_base = None;
        self.beautify_preview_base_token = self.beautify_preview_base_token.wrapping_add(1);
        self.beautify_preview_rev = self.beautify_preview_rev.wrapping_add(1);
        self.beautify_preview = None;
    }

    fn apply_preview_result(&mut self, ctx: &Context, res: PreviewResult) {
        if !self.beautify_panel || res.base_token != self.beautify_preview_base_token {
            return;
        }
        if let Some(base) = res.built_base {
            self.beautify_preview_base = Some(base);
        }
        self.beautify_preview = Some(padada_ui::tex::upload(ctx, "beautify-preview", &res.image));
        if res.rev > self.beautify_preview_applied_rev {
            self.beautify_preview_applied_rev = res.rev;
        }
    }

    fn apply_canvas_result(&mut self, ctx: &Context, res: CanvasResult) {
        if !self.settings.beautify.enabled
            || res.source_rev != self.beautify_source_rev
            || res.rev <= self.beautify_canvas_applied_rev
        {
            return;
        }
        let handle = padada_ui::tex::upload_owned(
            ctx,
            "beautify-canvas",
            res.image,
            egui::TextureOptions::LINEAR,
        );
        self.beautify_canvas_tex = Some(handle);
        self.beautify_canvas_layout = Some(res.layout);
        self.beautify_canvas_applied_rev = res.rev;
    }

    fn submit_preview_job(&mut self, ctx: &Context, job: PreviewJob) {
        if self.beautify_preview_worker.is_none() {
            self.beautify_preview_worker = BackgroundWorker::spawn(
                "padada-beautify-preview",
                wake_for(ctx),
                run_preview_job,
            );
        }
        let submitted = match self.beautify_preview_worker.as_ref() {
            Some(worker) => worker.submit(job),
            None => Err(job),
        };
        match submitted {
            Ok(()) => {
                self.beautify_preview_in_flight = true;
            }
            Err(returned) => {
                self.beautify_preview_worker = None;
                let res = run_preview_job(returned);
                self.apply_preview_result(ctx, res);
            }
        }
    }

    fn submit_canvas_job(&mut self, ctx: &Context, job: CanvasJob) {
        if self.beautify_canvas_worker.is_none() {
            self.beautify_canvas_worker = BackgroundWorker::spawn(
                "padada-beautify-canvas",
                wake_for(ctx),
                run_canvas_job,
            );
        }
        let submitted = match self.beautify_canvas_worker.as_ref() {
            Some(worker) => worker.submit(job),
            None => Err(job),
        };
        match submitted {
            Ok(()) => {
                self.beautify_canvas_in_flight = true;
            }
            Err(returned) => {
                self.beautify_canvas_worker = None;
                let res = run_canvas_job(returned);
                self.apply_canvas_result(ctx, res);
            }
        }
    }

    /// 每帧轮询两个美化后台线程：先收结果并上传纹理，再按最新参数补发任务。
    pub(crate) fn poll_beautify_workers(&mut self, ctx: &Context) {
        let (preview_res, preview_closed) = self
            .beautify_preview_worker
            .as_ref()
            .map(|w| w.poll())
            .unwrap_or((None, false));
        if let Some(res) = preview_res {
            self.beautify_preview_in_flight = false;
            self.apply_preview_result(ctx, res);
        }
        if preview_closed {
            self.beautify_preview_worker = None;
            self.beautify_preview_in_flight = false;
        }
        let (canvas_res, canvas_closed) = self
            .beautify_canvas_worker
            .as_ref()
            .map(|w| w.poll())
            .unwrap_or((None, false));
        if let Some(res) = canvas_res {
            self.beautify_canvas_in_flight = false;
            self.apply_canvas_result(ctx, res);
        }
        if canvas_closed {
            self.beautify_canvas_worker = None;
            self.beautify_canvas_in_flight = false;
        }

        if !self.settings.beautify.enabled
            && (self.beautify_canvas_tex.is_some() || self.beautify_canvas_layout.is_some())
        {
            self.beautify_canvas_tex = None;
            self.beautify_canvas_layout = None;
        }

        if self.beautify_panel
            && !self.beautify_preview_in_flight
            && self.beautify_preview_applied_rev < self.beautify_preview_rev
        {
            let input = if let Some((base, scale)) = self.beautify_preview_base.clone() {
                Some(PreviewInput::Render { base, scale })
            } else {
                self.doc
                    .as_ref()
                    .map(|doc| PreviewInput::BuildBase(doc.snapshot_for_export()))
            };
            if let Some(input) = input {
                let job = PreviewJob {
                    base_token: self.beautify_preview_base_token,
                    rev: self.beautify_preview_rev,
                    input,
                    settings: self.settings.beautify.clone().clamped(),
                    wallpaper: self.beautify_wallpaper.clone(),
                };
                self.submit_preview_job(ctx, job);
            }
        }

        if self.settings.beautify.enabled
            && !self.beautify_canvas_in_flight
            && self.beautify_canvas_applied_rev < self.beautify_canvas_rev
        {
            if let Some(src) = self.beautify_canvas_src.clone() {
                let job = CanvasJob {
                    rev: self.beautify_canvas_rev,
                    source_rev: self.beautify_source_rev,
                    src,
                    settings: self.settings.beautify.clone().clamped(),
                    wallpaper: self.beautify_wallpaper.clone(),
                    max_w: 4096,
                };
                self.submit_canvas_job(ctx, job);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn canvas_job_keeps_native_layout_when_texture_is_capped() {
        let src = Arc::new(RgbaImage::from_pixel(64, 48, Rgba([10, 20, 30, 255])));
        let settings = BeautifySettings {
            padding: 10,
            shadow: 4,
            title_bar: true,
            ..BeautifySettings::default()
        };
        let native = padada_core::beautify::output_size((64, 48), &settings);
        let offset = padada_core::beautify::content_offset(&settings);

        let res = run_canvas_job(CanvasJob {
            rev: 7,
            source_rev: 3,
            src: src.clone(),
            settings: settings.clone(),
            wallpaper: None,
            max_w: 4096,
        });
        assert_eq!(res.rev, 7);
        assert_eq!(res.source_rev, 3);
        assert_eq!(res.layout, (native, offset));
        assert_eq!(res.image.dimensions(), native);

        let capped = run_canvas_job(CanvasJob {
            rev: 8,
            source_rev: 3,
            src,
            settings,
            wallpaper: None,
            max_w: 32,
        });
        assert_eq!(capped.layout, (native, offset));
        assert!(capped.image.width() <= 32);
        assert!(capped.image.height() > 0);
    }

    #[test]
    fn preview_job_builds_base_once_then_renders_from_cache() {
        let doc = Doc::new(RgbaImage::from_pixel(120, 90, Rgba([100, 120, 140, 255])));
        let settings = BeautifySettings {
            padding: 8,
            shadow: 4,
            ..BeautifySettings::default()
        };

        let first = run_preview_job(PreviewJob {
            base_token: 1,
            rev: 1,
            input: PreviewInput::BuildBase(doc),
            settings: settings.clone(),
            wallpaper: None,
        });
        let (base, scale) = first.built_base.expect("first job should cache base");
        assert_eq!(first.base_token, 1);
        assert_eq!(first.rev, 1);
        assert_eq!(base.dimensions(), (120, 90));
        assert_eq!(scale, 1.0);
        assert!(first.image.width() > 0 && first.image.height() > 0);

        let mut changed = settings;
        changed.padding = 16;
        let second = run_preview_job(PreviewJob {
            base_token: 1,
            rev: 2,
            input: PreviewInput::Render {
                base: base.clone(),
                scale,
            },
            settings: changed.clone(),
            wallpaper: None,
        });
        assert!(second.built_base.is_none());
        assert_eq!(second.rev, 2);
        assert_eq!(
            second.image.dimensions(),
            padada_core::beautify::output_size((120, 90), &changed)
        );
        assert_eq!(base.dimensions(), (120, 90));
    }
}
