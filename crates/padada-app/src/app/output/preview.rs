//! Editor texture ownership and preview rasterization.
use super::App;
use egui::Context;
use padada_core::export;
use padada_ui::tex;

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
        // 打开美化开关时可能只是补烘源图，文档本身没变，别把面板已缓存的小预览丢掉。
        let source_only = self.beautify_main_dirty;
        if !source_only {
            self.invalidate_beautify_preview_base();
        }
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
        // 美化开启或面板打开时保留一份 CPU 源图，滑块变化只让后台重算美化，
        // 不必每次重新导出/缩放整张预览。水印开启时不复用冻结纹理。
        let store_src = beautify_on || self.beautify_panel;
        let shared = shared.filter(|_| base_only && !watermark.0.enabled && !store_src);
        self.preview_tex = shared.or_else(|| {
            let img_arc: std::sync::Arc<image::RgbaImage> = if base_only && !watermark.0.enabled {
                doc.image.clone()
            } else {
                let img = if base_only {
                    doc.image.as_ref().clone()
                } else if live.is_empty() {
                    export::render(doc)
                } else {
                    export::render_excluding(doc, live)
                };
                std::sync::Arc::new(super::super::watermark::apply(img, &watermark))
            };
            if store_src {
                self.beautify_canvas_src = Some(img_arc.clone());
                self.beautify_source_rev = self.beautify_source_rev.wrapping_add(1);
                self.beautify_canvas_rev = self.beautify_canvas_rev.wrapping_add(1);
            }
            // 尺寸按画布显示物理像素（8px 量化）烘焙：纹理与目标 1:1，
            // shell 才能整行直拷；量化是为了避免每帧取整抖动触发反复重烘。
            let resize_target = match bake_target {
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
                    Some((w, h))
                }
                _ => None,
            };
            let (target_w, target_h) = resize_target
                .unwrap_or_else(|| tex::fit_size(img_arc.width(), img_arc.height(), preview_max_w()));
            // 目标尺寸与来源一致时直接复用，省一次整图拷贝（4K 24MB）。
            //
            // 8px 量化是「向上取整到 8 的倍数」，所以目标天生可能比原图多 0..7px：
            // 2937×1652 会算成 2944×1656。为这几像素做整图 Triangle 重采样
            // 实测要 130ms+（3072×1920 上采样甚至 1s），而显示侧本来就是
            // LINEAR 采样，差 8px 以内肉眼不可分 —— 直接复用原图，
            // 否则每次松手/落笔都要白卡一百多毫秒。
            let (target_w, target_h) = if resize_target.is_some() {
                let close_to_native = target_w.abs_diff(img_arc.width()) <= 8
                    && target_h.abs_diff(img_arc.height()) <= 8;
                if close_to_native {
                    (img_arc.width(), img_arc.height())
                } else {
                    (target_w, target_h)
                }
            } else {
                (target_w, target_h)
            };
            let handle = if (target_w, target_h) == (img_arc.width(), img_arc.height()) {
                if store_src {
                    tex::upload(ctx, "preview", img_arc.as_ref())
                } else {
                    tex::upload_owned(
                        ctx,
                        "preview",
                        std::sync::Arc::unwrap_or_clone(img_arc),
                        egui::TextureOptions::LINEAR,
                    )
                }
            } else {
                let resized = image::imageops::resize(
                    img_arc.as_ref(),
                    target_w,
                    target_h,
                    image::imageops::FilterType::Triangle,
                );
                tex::upload_owned(ctx, "preview", resized, egui::TextureOptions::LINEAR)
            };
            Some((
                handle,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            ))
        });
        if !store_src {
            self.beautify_canvas_src = None;
        }
        if !beautify_on {
            self.beautify_canvas_tex = None;
            self.beautify_canvas_layout = None;
        }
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
