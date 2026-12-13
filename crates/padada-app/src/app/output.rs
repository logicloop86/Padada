//! 输出用例：预览重建、复制、保存、写历史。所有产物渲染都走 padada_core::export。

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use padada_core::encode;
use padada_core::export;
use padada_core::settings::OutputQuality;
use padada_platform::{clipboard, storage};
use padada_ui::tex;
use egui::Context;

use super::App;

/// 后台保存完成后回传的结果。
pub(crate) struct SaveDone {
    /// None = 用户在保存对话框里取消了。
    pub path: Option<PathBuf>,
    pub result: Result<(), String>,
    pub history: Option<padada_core::history::HistoryEntry>,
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

pub(super) fn vector_shape_preview(doc: &padada_core::Doc) -> bool {
    use padada_core::AnnotationKind::{Arrow, Ellipse, Line, Rect};
    doc.annotations.iter().all(|a| matches!(a.kind, Rect | Ellipse | Line | Arrow))
}

impl App {
    /// 标注变更后重建预览纹理。
    pub(crate) fn rebuild_preview(&mut self, ctx: &Context) {
        let Some(doc) = &self.doc else { return };
        let base_only = vector_shape_preview(doc);
        // 正在拖动的那一组标注由 UI 矢量叠加绘制，烘进纹理只会留下旧位置的残影。
        let live = self.live_annotations.clone();
        let img = if base_only {
            Cow::Borrowed(doc.image.as_ref())
        } else if live.is_empty() {
            Cow::Owned(export::render(doc))
        } else {
            Cow::Owned(export::render_excluding(doc, &live))
        };
        // 尺寸按画布显示物理像素（8px 量化）烘焙：纹理与目标 1:1，
        // shell 才能整行直拷；量化是为了避免每帧取整抖动触发反复重烘。
        let fitted: std::borrow::Cow<'_, image::RgbaImage> = match self.last_image_px {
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
                    img
                } else {
                    std::borrow::Cow::Owned(image::imageops::resize(
                        img.as_ref(),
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
        self.preview_tex = Some(match fitted {
            Cow::Owned(img) => tex::upload_owned(ctx, "preview", img, egui::TextureOptions::LINEAR),
            Cow::Borrowed(img) => tex::upload(ctx, "preview", img),
        });
        self.preview_base = if base_only {
            std::sync::Arc::downgrade(&doc.image)
        } else {
            Default::default()
        };
        self.baked = if base_only { 0 } else { doc.annotations.len() };
        self.preview_dirty = false;
        self.live_bake_pending = false;
    }

    /// 复制到剪贴板，并写入历史。
    ///
    /// 全部放后台线程：剪贴板被别的程序占用时 arboard 会退避重试（最长约 1 秒），
    /// 同步做会把“打对勾”卡死整整一秒；历史写盘（PNG + 缩略图 + JSON）也在里面。
    pub(crate) fn copy_current(&mut self, ctx: &Context) {
        if self.copy_rx.is_some() {
            return;
        }
        // 界面线程只克隆标注列表和底图的引用。整图光栅在后台，按下复制立刻返回。
        let Some(doc) = self.doc.as_ref().map(|d| d.snapshot_for_export()) else {
            return;
        };
        let quality = self.settings.quality_clipboard;
        let jpeg_quality = self.settings.jpeg_quality;
        let (beautify, wallpaper) = self.beautify_parts();
        let want_history = self.settings.history_enabled && !self.settings.history_locked;
        let limit = self.settings.history_limit;
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        let history_tx = self.history_done_tx.clone();
        let spawned = std::thread::Builder::new()
            .name("padada-copy".into())
            .spawn(move || {
                let img = export::render(&doc);
                let img = if beautify.enabled {
                    padada_core::beautify::render(&img, &beautify, wallpaper.as_deref())
                } else {
                    img
                };
                // 「压缩」档必须真的改变字节：先编码再解码，剪贴板里就是压缩后的像素。
                let img = match quality {
                    OutputQuality::Original => img,
                    OutputQuality::Compressed => encode::compress(&img, jpeg_quality),
                };
                let result = clipboard::copy_image(&img).map_err(|e| e.to_string());
                // 先回传剪贴板结果：历史 PNG/缩略图/JSON 还要几百毫秒，
                // 不能让它拖住“提示 + 关窗”的时机。
                let ok = result.is_ok();
                let _ = tx.send(result);
                wake.request_repaint();
                if ok && want_history {
                    if let Ok(entry) = storage::push_history(&img, limit) {
                        let _ = history_tx.send(entry);
                    }
                }
            });
        if spawned.is_err() {
            self.toast("复制失败：无法启动复制线程");
            return;
        }
        self.copy_rx = Some(rx);
    }

    /// 非阻塞收取后台复制结果；成功后才提示并安排关窗。
    pub(crate) fn poll_copy(&mut self, ctx: &Context) {
        let Some(rx) = self.copy_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.copy_rx = None;
                match result {
                    Ok(()) => {
                        // 复制完成就立刻收起编辑器：不再等“提示停留”的 120ms。
                        // 反馈改由独立小浮窗承担（它不随编辑器一起消失）。
                        if self.settings.copy_toast {
                            self.toast_view_text = Some("已复制到剪贴板".to_owned());
                            self.toast_view_level = 1;
                            self.toast_view_until = Some(
                                std::time::Instant::now()
                                    + std::time::Duration::from_millis(1800),
                            );
                        }
                        self.go_hidden(ctx);
                    }
                    Err(e) => self.toast(format!("复制失败：{e}")),
                }
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.copy_rx = None;
                self.toast("复制失败：后台线程已退出");
            }
        }
    }

    /// 保存为 PNG / JPEG：路径选择留在 UI 线程，编码/落盘/写历史都放后台。
    pub(crate) fn save_current(&mut self, ctx: &Context) {
        if self.save_rx.is_some() {
            self.toast("正在保存…");
            return;
        }
        let Some(doc) = self.doc.as_ref().map(|d| d.snapshot_for_export()) else {
            return;
        };
        let dir = self
            .settings
            .save_dir
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(storage::default_save_dir);
        let _ = std::fs::create_dir_all(&dir);

        let compressed = matches!(self.settings.quality_save, OutputQuality::Compressed);
        let ext = if compressed { "jpg" } else { "png" };
        let (w, h) = doc.size();
        let stem = self.expanded_file_name(&dir, &self.settings.image_template, w, h);
        let default_name = format!("{stem}.{ext}");

        // 保存对话框也走后台线程：编辑窗口是全屏置顶的，同步弹 rfd 会
        // 1) 对话框被压在置顶窗口后面，2) 整个 UI 线程被模态循环卡住。
        // 线程里弹框 + 编码 + 落盘，主线程先降到普通层，对话框就能到前面。
        let ask = self.settings.ask_save_path;
        let want_history = self.settings.history_enabled && !self.settings.history_locked;
        let limit = self.settings.history_limit;
        let jpeg_quality = self.settings.jpeg_quality;
        let png_compression = self.settings.png_compression;
        let (beautify, wallpaper) = self.beautify_parts();
        let dir2 = dir.clone();
        let name2 = default_name.clone();
        let filter = if compressed { "JPEG" } else { "PNG" };
        if ask {
            self.save_lowered = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::viewport::WindowLevel::Normal,
            ));
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("padada-save".into())
            .spawn(move || {
                let img2 = export::render(&doc);
                let img2 = if beautify.enabled {
                    padada_core::beautify::render(&img2, &beautify, wallpaper.as_deref())
                } else {
                    img2
                };
                let path = if ask {
                    rfd::FileDialog::new()
                        .set_directory(&dir2)
                        .set_file_name(&name2)
                        .add_filter(filter, &[ext])
                        .save_file()
                } else {
                    Some(unique_path(&dir2.join(&name2)))
                };
                let Some(path) = path else {
                    let _ = tx.send(SaveDone {
                        path: None,
                        result: Ok(()),
                        history: None,
                    });
                    return;
                };
                let result = if compressed {
                    encode::jpeg_bytes(&img2, jpeg_quality)
                        .map_err(|e| e.to_string())
                        .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()))
                } else {
                    encode::png_bytes(&img2, png_compression)
                        .map_err(|e| e.to_string())
                        .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()))
                };
                let history = if result.is_ok() && want_history {
                    storage::push_history(&img2, limit).ok()
                } else {
                    None
                };
                let _ = tx.send(SaveDone {
                    path: Some(path),
                    result,
                    history,
                });
            });
        if spawned.is_err() {
            if self.save_lowered {
                self.save_lowered = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                    egui::viewport::WindowLevel::AlwaysOnTop,
                ));
            }
            self.toast("无法启动保存线程");
            return;
        }
        self.save_rx = Some(rx);
        self.toast("正在保存…");
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }

    /// 每帧非阻塞收保存结果；保存期间定时唤醒，避免窗口没事件时结果躺着。
    pub(crate) fn poll_save(&mut self, ctx: &Context) {
        let Some(rx) = self.save_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(done) => {
                self.save_rx = None;
                if self.save_lowered {
                    self.save_lowered = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                        egui::viewport::WindowLevel::AlwaysOnTop,
                    ));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                match (done.path, done.result) {
                    (Some(path), Ok(())) => {
                        if let Some(entry) = done.history {
                            self.history.insert(0, entry);
                        }
                        // 新文件会改变预览里的 daily，下次进设置页重算一次。
                        self.naming_daily_key = None;
                        self.toast(format!("已保存：{}", path.display()));
                        if self.settings.show_in_finder {
                            let _ = padada_platform::shell::reveal_in_file_manager(&path);
                        }
                    }
                    (Some(_), Err(e)) => self.toast(format!("保存失败：{e}")),
                    // 用户取消：不提示，只恢复窗口层级。
                    (None, _) => {}
                }
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.save_rx = None;
            }
        }
    }

    /// 按文件名模板展开出**不含扩展名**的文件名。
    ///
    /// 时间来自平台层的本地墙上时钟；{daily:N} 用目录里已有的同日文件数 +1，
    /// 这样用户删掉几张后编号仍然接着走，不会覆盖旧文件。
    pub(crate) fn expanded_image_name(&self, dir: &Path, img: &image::RgbaImage) -> String {
        self.expanded_file_name(
            dir,
            &self.settings.image_template,
            img.width(),
            img.height(),
        )
    }

    /// 录制文件名：与图片共用同一套模板变量，只是模板与尺寸来源不同。
    pub(crate) fn expanded_record_name(&self, dir: &Path, size: (u32, u32)) -> String {
        self.expanded_file_name(dir, &self.settings.record_template, size.0, size.1)
    }

    fn expanded_file_name(
        &self,
        dir: &Path,
        template: &str,
        width: u32,
        height: u32,
    ) -> String {
        let now = padada_platform::local_now();
        let date = now.date_stamp();
        let daily = count_dated_files(dir, &date) + 1;
        let ctx = padada_core::naming::ExpandCtx {
            date,
            time: now.time_stamp(),
            daily,
            seed: (now.second as u64) * 977 + now.minute as u64,
            width,
            height,
        };
        let raw = padada_core::naming::expand(template, &ctx);
        let cleaned = sanitize_filename(&raw);
        if cleaned.is_empty() {
            padada_core::brand::NAME.to_string()
        } else {
            cleaned
        }
    }
}

/// 目录里文件名包含某个日期串的文件数（只数文件，不递归）。
pub(super) fn count_dated_files(dir: &Path, date: &str) -> u32 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter(|e| e.file_name().to_string_lossy().contains(date))
        .count() as u32
}

/// 去掉 Windows / macOS 都不允许出现在文件名里的字符。
fn sanitize_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => out.push('-'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    // 末尾的点和空格在 Windows 上会被静默吃掉，进而变成重名。
    let mut s = out.trim().trim_end_matches(['.', ' ']).to_string();
    // Windows 单段文件名上限 255；给扩展名/唯一后缀留余量，统一截到 120 字符。
    if s.chars().count() > 120 {
        s = s.chars().take(120).collect::<String>();
        s = s.trim_end_matches(['.', ' ']).to_string();
    }
    s
}

/// 同名文件已存在时加 -2、-3……，绝不覆盖用户已有截图。
pub(super) fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "capture".into());
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    for i in 2..1000 {
        let name = if ext.is_empty() {
            format!("{stem}-{i}")
        } else {
            format!("{stem}-{i}.{ext}")
        };
        let candidate = parent.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn filename_sanitizer_strips_path_separators() {
        assert_eq!(sanitize_filename("a/b:c*d?.png"), "a-b-c-d-.png");
        assert_eq!(sanitize_filename("shot  "), "shot");
        let long = "a".repeat(300);
        assert_eq!(sanitize_filename(&long).chars().count(), 120);
    }

    #[test]
    fn unique_path_adds_suffix() {
        let dir = std::env::temp_dir().join(format!(
            "padada-name-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("a.png");
        std::fs::write(&first, b"x").unwrap();
        let next = unique_path(&first);
        assert_eq!(next.file_name().unwrap().to_string_lossy(), "a-2.png");
        let _ = std::fs::remove_dir_all(&dir);
    }
}