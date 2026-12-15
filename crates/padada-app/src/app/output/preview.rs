//! Editor texture ownership and preview rasterization.
use super::App;
use egui::Context;
use padada_core::export;
use padada_ui::tex;
use std::borrow::Cow;

/// `last_image_px` 只对“算它时的那张底图”有效；换图/裁剪/旋转/撤销换图后
/// 旧尺寸不能拿去重采样新图。
fn bake_target_for(
    target: Option<(u32, u32)>,
    source: &std::sync::Weak<image::RgbaImage>,
    image: &std::sync::Arc<image::RgbaImage>,
) -> Option<(u32, u32)> {
    match source.upgrade() {
        Some(src) if std::sync::Arc::ptr_eq(&src, image) => target,
        _ => None,
    }
}

/// 预览纹理的硬上限（宽度）。
///
/// 这里**不再按核心数降档**：上限原来写 2200/1600，结果 3072×1920 的整屏选区
/// 被烘成 2200 宽再拉回 3072 显示，整幅画面糊成一片（用户 2026-12-10 报的
/// 「截图过后整体变模糊」）。烘焙本来就推迟到空闲 150ms，1:1 只会让那次烘焙
/// 慢几十毫秒，换来的是像素级清晰。
///
/// 上限只用来兜住「放大到离谱」的情况（比如缩放到 4 倍，显示宽 12000）。
fn preview_max_w() -> u32 {
    4096
}

pub(crate) fn vector_shape_preview(doc: &padada_core::Doc) -> bool {
    use padada_core::AnnotationKind::{Arrow, Ellipse, Line, Pen, Rect, Spotlight};
    // Keep short strokes on the existing live overlay. Cap work per frame
    // for long freehand sessions and retain baked rendering for pixel effects.
    let mut remaining = 256usize;
    doc.annotations.iter().all(|a| match a.kind {
        Rect | Ellipse | Line | Arrow | Spotlight => true,
        Pen if !a.sketch && a.points.len() <= remaining => {
            remaining -= a.points.len();
            true
        }
        _ => false,
    })
}

impl App {
    /// 标注变更后重建预览纹理。
    pub(crate) fn rebuild_preview(&mut self, ctx: &Context) {
        self.prepare_preview(ctx, None);
    }

    // Only the caller that just cropped this exact frozen frame can opt in.
    // An undo, rotation or history restore can have identical bounds but different pixels.
    pub(crate) fn preview_from_capture(&mut self, ctx: &Context) {
        let shared = (|| {
            let doc = self.doc.as_ref()?;
            let tex = self.frozen_tex.as_ref()?;
            let pixels = self.capture_pixels?;
            let sel = self.selection?;
            let (w, h) = doc.size();
            if tex.size() != [pixels.0 as usize, pixels.1 as usize] {
                return None;
            }
            let src = padada_core::Rect::new(
                sel.x.round().max(0.0),
                sel.y.round().max(0.0),
                w as f32,
                h as f32,
            );
            if src.right() > pixels.0 as f32 || src.bottom() > pixels.1 as f32 {
                return None;
            }
            Some((tex.clone(), padada_ui::map::selection_uv(src, pixels)))
        })();
        self.prepare_preview(ctx, shared);
    }

    fn prepare_preview(
        &mut self,
        ctx: &Context,
        shared: Option<(egui::TextureHandle, egui::Rect)>,
    ) {
        let Some(doc) = &self.doc else { return };
        let bake_target =
            bake_target_for(self.last_image_px, &self.preview_target_src, &doc.image);
        let base_only = vector_shape_preview(doc);
        // 正在拖动的那一组标注由 UI 矢量叠加绘制，烘进纹理只会留下旧位置的残影。
        // A spotlight mask cannot be split across the texture and live overlay.
        // Keep the drag IDs separate so moving one hole never moves its siblings.
        self.preview_excluded.clear();
        if !base_only {
            use padada_core::AnnotationKind::Spotlight;
            let live = &self.live_annotations;
            self.preview_excluded.extend_from_slice(live);
            let editing_mask = self.active_id.into_iter().chain(live.iter().copied()).any(|id| {
                doc.get(id).is_some_and(|a| matches!(a.kind, Spotlight))
            });
            if editing_mask {
                self.preview_excluded.extend(doc.annotations.iter().filter_map(|a| {
                    (matches!(a.kind, Spotlight) && !live.contains(&a.id)).then_some(a.id)
                }));
            }
        }
        let live = &self.preview_excluded;
        // 预览必须与复制/保存看到同一张图：水印参数（含凭证时间戳）只取一份。
        let watermark = self.watermark_export_parts();
        let beautify_on = self.settings.beautify.enabled;
        let beautify_settings = self.settings.beautify.clone().clamped();
        let beautify_wallpaper = self.beautify_wallpaper.clone();
        // 主画布美化结果每帧先清空，只有本帧真的重建并开启时才写回。
        self.beautify_canvas_tex = None;
        self.beautify_canvas_layout = None;
        // 水印开启时不复用冻结纹理，否则预览会绕过水印；美化同理需要 CPU 源图。
        let shared = shared.filter(|_| base_only && !watermark.0.enabled && !beautify_on);
        self.preview_tex = shared.or_else(|| {
            let img = if base_only {
                Cow::Borrowed(doc.image.as_ref())
            } else if live.is_empty() {
                Cow::Owned(export::render(doc))
            } else {
                Cow::Owned(export::render_excluding(doc, live))
            };
            let img = super::super::watermark::apply(img.into_owned(), &watermark);
            if beautify_on {
                let out = padada_core::beautify::render(
                    &img,
                    &beautify_settings,
                    beautify_wallpaper.as_deref(),
                );
                let out_size = out.dimensions();
                let offset = padada_core::beautify::content_offset(&beautify_settings);
                let fitted = tex::fit_width(&out, preview_max_w());
                let handle = match fitted {
                    Cow::Owned(img) => {
                        tex::upload_owned(ctx, "beautify-canvas", img, egui::TextureOptions::LINEAR)
                    }
                    Cow::Borrowed(img) => tex::upload(ctx, "beautify-canvas", img),
                };
                self.beautify_canvas_tex = Some(handle);
                self.beautify_canvas_layout = Some((out_size, offset));
            }
            // 尺寸按画布显示物理像素（8px 量化）烘焙：纹理与目标 1:1，
            // shell 才能整行直拷；量化是为了避免每帧取整抖动触发反复重烘。
            let fitted: std::borrow::Cow<'_, image::RgbaImage> = match bake_target {
                Some((w0, h0)) if w0 > 0 && h0 > 0 => {
                    // 放大后显示尺寸可能到 4K 甚至更大：烘焙纹理要封顶，
                    // 否则每落一笔都要缩放+上传几十 MB，快速连画直接丢笔。
                    // 封顶后放大时走纹理缩放（略软），但落笔永远不卡。
                    let max_w = preview_max_w();
                    let (mut w, mut h) = (w0, h0);
                    if w > max_w {
                        h = ((h as u64 * max_w as u64) / w as u64).max(1) as u32;
                        w = max_w;
                    }
                    // 目标尺寸与来源一致时直接复用，省一次整图拷贝（4K 24MB）。
                    //
                    // 8px 量化是「向上取整到 8 的倍数」，所以目标天生可能比原图多 0..7px：
                    // 2937×1652 会算成 2944×1656。为这几像素做整图 Triangle 重采样
                    // 实测要 130ms+（3072×1920 上采样甚至 1s），而显示侧本来就是
                    // LINEAR 采样，差 8px 以内肉眼不可分 —— 直接复用原图，
                    // 否则每次松手/落笔都要白卡一百多毫秒。
                    let close_to_native =
                        w.abs_diff(img.width()) <= 8 && h.abs_diff(img.height()) <= 8;
                    if (w == img.width() && h == img.height()) || close_to_native {
                        std::borrow::Cow::Owned(img)
                    } else {
                        std::borrow::Cow::Owned(image::imageops::resize(
                            &img,
                            w,
                            h,
                            image::imageops::FilterType::Triangle,
                        ))
                    }
                }
                _ => tex::fit_width(&img, preview_max_w()),
            };
            // 烘焙产物本来就是「预乘/不透明」的 image（export::render 出自 tiny-skia），
            // 走 upload_owned 把像素缓冲直接交给 egui，省掉一次整图拷贝和转换（5-10ms）。
            let handle = match fitted {
                Cow::Owned(img) => {
                    tex::upload_owned(ctx, "preview", img, egui::TextureOptions::LINEAR)
                }
                Cow::Borrowed(img) => tex::upload(ctx, "preview", img),
            };
            Some((
                handle,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            ))
        });
        self.preview_base = if base_only {
            std::sync::Arc::downgrade(&doc.image)
        } else {
            Default::default()
        };
        self.baked = if base_only { 0 } else { doc.annotations.len() };
        self.preview_dirty = false;
        self.live_bake_pending = false;
        self.beautify_main_dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::bake_target_for;

    #[test]
    fn stale_preview_target_is_ignored_after_base_replaced() {
        let first = std::sync::Arc::new(image::RgbaImage::new(2, 2));
        let source = std::sync::Arc::downgrade(&first);
        assert_eq!(bake_target_for(Some((99, 99)), &source, &first), Some((99, 99)));
        let second = std::sync::Arc::new(image::RgbaImage::new(2, 2));
        assert_eq!(bake_target_for(Some((99, 99)), &source, &second), None);
        assert_eq!(
            bake_target_for(Some((99, 99)), &std::sync::Weak::new(), &second),
            None
        );
    }
}
