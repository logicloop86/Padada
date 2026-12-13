//! 业务工作流：托盘/热键带入的预设、A|B 对比、一键敏感打码。
//!
//! 所有入口都只改「当前会话的默认值」，不新增设置页；生成的打码块是普通
//! 可撤销标注，Ctrl+Z 可整步撤回。

use egui::Context;
use padada_core::{Pt, Tool};

use crate::app::{App, WorkflowPreset};

impl App {
    /// 托盘/热键入口：需要框选的预设先记下来，框选确认后一次性消费。
    pub(crate) fn start_workflow(&mut self, ctx: &Context, preset: WorkflowPreset) {
        match preset {
            WorkflowPreset::Compare => {
                self.maybe_show_workflow_hint(ctx, preset);
                self.compare_with_previous(ctx)
            }
            _ => {
                self.pending_workflow = Some(preset);
                self.begin_capture(ctx);
            }
        }
    }

    /// 从历史竖拼入口打开最近截图拼图抽屉。
    pub(crate) fn open_stitch_drawer(&mut self, ctx: &Context) {
        self.load_history();
        self.stitch_drawer = true;
        ctx.request_repaint();
    }

    /// 框选确认后应用预设（只在进入编辑态那一帧调用一次）。
    pub(crate) fn apply_workflow_preset(&mut self, ctx: &Context) {
        let Some(preset) = self.pending_workflow.take() else {
            return;
        };
        self.maybe_show_workflow_hint(ctx, preset);
        match preset {
            WorkflowPreset::Translate => {
                self.translate_panel_anchor_right = true;
                self.start_screenshot_translate(ctx);
            }
            WorkflowPreset::Ocr => self.start_ocr(ctx),
            WorkflowPreset::Credential => {
                self.credential_mode = true;
                self.credential_watermark = true;
                self.set_tool_preset(Tool::Mosaic, 12.0);
                self.toast("凭证模式：点「自动打码敏感项」遮手机号/订单号");
            }
            WorkflowPreset::Steps => {
                self.set_tool_preset(Tool::Number, 10.0);
                self.toast("步骤模式：点画布放置 ①②③");
            }
            WorkflowPreset::UploadAfter => self.start_upload(ctx),
            WorkflowPreset::Scroll => self.begin_scroll_capture(ctx),
            WorkflowPreset::Compare => self.compare_with_previous(ctx),
        }
    }

    /// 首次进入工作流时给一行轻提示；看过一次后永久静默（记录在 Settings）。
    fn maybe_show_workflow_hint(&mut self, ctx: &Context, preset: WorkflowPreset) {
        let lang = self.settings.lang;
        let crossborder = matches!(
            preset,
            WorkflowPreset::Translate | WorkflowPreset::Compare | WorkflowPreset::Scroll | WorkflowPreset::Ocr
        );
        if crossborder && !self.settings.hint_seen_crossborder {
            self.workflow_hint = Some(
                padada_core::i18n::tr(
                    lang,
                    "提示：松手即自动翻译 · Enter 复制译文 · P 钉图对照 · Ctrl+Shift+8 并排对比",
                    "Tip: translate on release · Enter copies · P pins · Ctrl+Shift+8 compares",
                )
                .to_owned(),
            );
            self.settings.hint_seen_crossborder = true;
            self.persist_settings();
        } else if !crossborder && !self.settings.hint_seen_cs {
            self.workflow_hint = Some(
                padada_core::i18n::tr(
                    lang,
                    "凭证模式：点「自动打码敏感项」遮手机号/订单号 · Ctrl+Z 撤回 · Ctrl+Shift+7 直传图床",
                    "Receipt mode: auto-mask sensitive items · Ctrl+Z undo · Ctrl+Shift+7 upload",
                )
                .to_owned(),
            );
            self.settings.hint_seen_cs = true;
            self.persist_settings();
        }
        ctx.request_repaint();
    }

    fn set_tool_preset(&mut self, tool: Tool, block: f32) {        self.tool = tool;
        self.hand_tool = false;
        self.selected = None;
        self.multi.clear();
        if let Some(style) = self.tool_styles.get(&tool).copied() {
            self.color = padada_ui::theme::to_color(style.color);
            self.width = style.width;
            self.font_size = style.font_size;
            self.block = style.block;
        }
        if tool == Tool::Mosaic {
            self.block = block;
        }
    }

    /// 与上一张历史截图横向拼成 A|B（等高、16px 间距、左上角可撤回角标）。
    pub(crate) fn compare_with_previous(&mut self, ctx: &Context) {
        let Some(doc) = self.doc.as_ref() else {
            self.toast("先截图，再做竞品并排对比");
            return;
        };
        let current = padada_core::export::render(doc);
        self.load_history();
        let previous = self
            .history
            .iter()
            .filter(|e| e.kind == padada_core::history::HistoryKind::Screenshot)
            .filter(|e| self.current_history.as_deref() != Some(e.id.as_str()))
            .find_map(|e| padada_platform::storage::load_history_image(e));
        let Some(previous) = previous else {
            self.toast("历史里还没有上一张截图，先截一张 A 再对比");
            return;
        };
        let (pw, ph) = previous.dimensions();
        let (_, ch) = current.dimensions();
        let gap = 16u32;
        let mut merged = match padada_core::merge::stack_horizontal(
            &[previous, current],
            gap,
            [255, 255, 255, 255],
        ) {
            Some(m) => m,
            None => {
                self.toast("图片尺寸过大，无法并排");
                return;
            }
        };
        let height = ph.max(ch);
        let ay = (height.saturating_sub(ph)) / 2;
        let by = (height.saturating_sub(ch)) / 2;
        padada_core::merge::label_panels(
            &mut merged,
            &[(0, ay), (pw + gap, by)],
            &["A", "B"],
        );
        self.open_image_doc(ctx, merged);
        self.toast("已并排 A | B · Ctrl+Z 可撤回标注");
    }

    /// 一键敏感打码：本机 OCR 词框 + 内置正则，一次生成可单步撤销的马赛克块。
    pub(crate) fn start_auto_mask(&mut self, ctx: &Context) {
        if self.auto_mask_rx.is_some() {
            return;
        }
        if !padada_platform::ocr::ocr_supported() {
            self.toast("当前系统不支持本机文字识别，请手动打码");
            return;
        }
        let Some(doc) = self.doc.as_ref().map(|d| d.snapshot_for_export()) else {
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let img = padada_core::export::render(&doc);
            let out = padada_platform::ocr::recognize_lines(&img)
                .map(|lines| {
                    let boxes: Vec<padada_core::sensitive::TextBox> = lines
                        .into_iter()
                        .map(|l| padada_core::sensitive::TextBox {
                            text: l.text,
                            rect: l.bbox,
                        })
                        .collect();
                    padada_core::sensitive::mask_rects(&boxes)
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(out);
            wake.request_repaint();
        });
        self.auto_mask_rx = Some(rx);
        self.toast("正在识别敏感信息…");
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
    }

    pub(crate) fn poll_auto_mask(&mut self, ctx: &Context) {
        let Some(rx) = self.auto_mask_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(rects)) => {
                self.auto_mask_rx = None;
                if rects.is_empty() {
                    self.toast("未发现敏感信息，可手动打码");
                    return;
                }
                let Some(doc) = self.doc.as_mut() else {
                    return;
                };
                // 一次快照 = 一次 Ctrl+Z 撤回全部自动块。
                doc.snapshot();
                let n = rects.len();
                for r in rects {
                    let pad = 2.0;
                    let x0 = (r.x - pad).max(0.0);
                    let y0 = (r.y - pad).max(0.0);
                    let x1 = r.right() + pad;
                    let y1 = r.bottom() + pad;
                    if let Some(id) = doc.create(
                        Tool::Mosaic,
                        vec![Pt::new(x0, y0), Pt::new(x1, y1)],
                        [0, 0, 0, 255],
                        1.0,
                        10.0,
                    ) {
                        if let Some(a) = doc.get_mut(id) {
                            a.block = 12.0;
                        }
                    }
                }
                self.preview_dirty = true;
                self.toast(format!("已自动遮盖 {n} 处敏感信息 · Ctrl+Z 撤回"));
                ctx.request_repaint();
            }
            Ok(Err(e)) => {
                self.auto_mask_rx = None;
                self.debug_log(&format!("auto mask failed {e}"));
                self.toast("自动识别失败，已保留手动打码");
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.auto_mask_rx = None;
                self.toast("自动识别线程异常退出，已保留手动打码");
            }
        }
    }
}
