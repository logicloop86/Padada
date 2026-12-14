//! 设置用例：面板动作分发、设置持久化、历史加载与缩略图。

use std::time::{Duration, Instant};

use egui::{Key, Ui};
use padada_core::shortcut::{Trigger, MOD_ALT, MOD_CTRL, MOD_META, MOD_SHIFT};
use padada_platform::{hotkey, storage};
use padada_ui::keymap;
use padada_ui::settings_panel::{self, SettingsAction, SettingsTab, SettingsView};
use padada_ui::theme;

use super::{App, APP_VERSION};

impl App {
    fn bind_global_shortcut(&mut self, action: padada_core::shortcut::Action, t: Trigger) {
        self.recording = None;
        if let Some(owner) = self.settings.shortcut_owner(action, t) {
            let lang = self.settings.lang;
            let name = owner.name(lang);
            self.toast(format!("{} {name}", padada_core::i18n::tr(
                lang, "快捷键已被占用，原设置未更改。占用功能", "Shortcut already assigned to"
            )));
            return;
        }
        self.settings.shortcuts.insert(action.id().to_string(), t.to_id());
        self.persist_settings();
        self.sync_tray();
    }

    // ------------------------------------------------------------------
    // 视图
    // ------------------------------------------------------------------

    /// 当前搜索/分类筛选后的历史条目 id（本地时间参与搜索）。
    pub(crate) fn filtered_history_ids(&self) -> Vec<String> {
        let q = self.history_query.trim().to_lowercase();
        self.history
            .iter()
            .filter(|e| {
                let kind_ok = self.history_kind.map_or(true, |k| e.kind == k);
                let time = padada_core::history::format_time_offset(
                    e.created_at,
                    self.history_offset_secs,
                )
                .to_lowercase();
                let size = format!("{}x{}", e.width, e.height);
                let size2 = format!("{} × {}", e.width, e.height);
                let path = e.path.as_deref().unwrap_or("").to_lowercase();
                kind_ok
                    && (q.is_empty()
                        || time.contains(&q)
                        || size.contains(&q)
                        || size2.contains(&q)
                        || path.contains(&q))
            })
            .map(|e| e.id.clone())
            .collect()
    }

    pub(crate) fn view_settings(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // 最小尺寸兜底：有的窗口管理器允许程序绕过 WM_GETMINMAXINFO 改尺寸，
        // 这里发现小于 780×560 就再喂一次下限，保证布局不被压坏。
        let vp = ctx.viewport_rect().size();
        // The first frame can still report the hidden 2x2 viewport. Keep the
        // pending settings resize instead of overriding it with the minimum.
        if vp.x <= 4.0 && vp.y <= 4.0 {
            ctx.request_repaint();
            return;
        }
        if vp.x < padada_ui::layout::WINDOW_MIN_W - 0.5
            || vp.y < padada_ui::layout::WINDOW_MIN_H - 0.5
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                vp.x.max(padada_ui::layout::WINDOW_MIN_W),
                vp.y.max(padada_ui::layout::WINDOW_MIN_H),
            )));
        }

        // 历史缩略图按页懒加载：只有真的在看历史时才上传纹理。
        // 61 条 × 360×216 RGBA 实测约 33MB（打开设置默认页不该付这笔内存）。
        if self.settings_tab == SettingsTab::History {
            self.load_thumbs(&ctx);
        }

        // 授权状态：**后台线程查，这里只读缓存**。
        //
        // 权限只有「权限」页看，所以只在这一页发刷新请求，且 800ms 节流——
        // 用户去系统设置改完授权、切回来能自动看到新值。
        // 其他页一律不发请求：这是把整窗帧率从 37 拉回 80+ 的关键。
        if self.settings_tab == SettingsTab::Permission {
            self.perm
                .request_if_stale(std::time::Duration::from_millis(800));
        }
        if self.perm.poll() {
            ctx.request_repaint();
        }
        let permissions = self.perm.latest();
        let data_dir = self.data_dir.display().to_string();

        ui.painter()
            .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, theme::panel());

        // 这两行文案背后是 create_dir_all + 路径展开（系统调用），只在设置变化后算一次。
        // 以前每帧算两次，等于每帧建两次目录——违反铁律 32「帧内禁止系统调用」。
        let save_path = self
            .settings
            .save_dir
            .clone()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(storage::default_save_dir);
        let record_path = self
            .settings
            .record_dir
            .clone()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(default_record_dir);
        let stale = self.dir_labels.is_none()
            || self.dir_labels_src.0 != self.settings.save_dir
            || self.dir_labels_src.1 != self.settings.record_dir;
        if stale {
            self.dir_labels_src = (
                self.settings.save_dir.clone(),
                self.settings.record_dir.clone(),
            );
            let save = save_path.clone();
            let record = record_path.clone();
            self.dir_labels = Some((user_path_label(&save), user_path_label(&record)));
        }
        let (save_dir_label, record_dir_label) = self.dir_labels.clone().unwrap_or_default();

        // 文件名预览要「现在几点」与「上次截图多大」：时间来自平台时钟，
        // 尺寸取最近一次抓屏（还没抓过就按屏幕分辨率给个合理值）。
        let now = padada_platform::local_now();
        let (pw, ph) = self.last_capture_size.unwrap_or((1920, 1080));
        // 预览与真实保存共用同一展开逻辑；daily 用目标目录已有同日文件数 +1。
        let preview_date = now.date_stamp();
        let seed = (now.second as u64) * 977 + now.minute as u64;
        // daily 要数目录文件，不能每帧 read_dir：按（保存目录, 录制目录, 日期）缓存。
        let daily_key = (
            save_path.display().to_string(),
            record_path.display().to_string(),
            preview_date.clone(),
        );
        if self.naming_daily_key.as_ref() != Some(&daily_key) {
            self.naming_daily = (
                super::output::count_dated_files(&save_path, &preview_date) + 1,
                super::output::count_dated_files(&record_path, &preview_date) + 1,
            );
            self.naming_daily_key = Some(daily_key);
        }
        let naming = padada_core::naming::ExpandCtx {
            date: preview_date.clone(),
            time: now.time_stamp(),
            daily: self.naming_daily.0,
            seed,
            width: pw,
            height: ph,
        };
        let naming_record = padada_core::naming::ExpandCtx {
            date: preview_date,
            time: now.time_stamp(),
            daily: self.naming_daily.1,
            seed,
            width: pw,
            height: ph,
        };

        let record_system_audio_available =
            padada_platform::record::record_system_audio_supported();
        let record_microphone_available = padada_platform::record::record_microphone_supported();
        // 设备枚举是系统调用，只在进入录制页的那一帧做。离开该页后清掉，下次进来再问。
        if record_microphone_available
            && self.settings_tab == settings_panel::SettingsTab::Recording
        {
            if !self.mic_devices_ready {
                self.mic_device_names = padada_platform::input_devices();
                self.mic_devices_ready = true;
            }
        } else if self.mic_devices_ready {
            self.mic_device_names.clear();
            self.mic_devices_ready = false;
        }
        let mic_devices = &self.mic_device_names;

        // 图床页日志要的是墙上时钟；查时间属平台层职责，UI 只拿字符串。
        let now_local = padada_platform::local_now();
        let clock = format!(
            "{:02}:{:02}:{:02}",
            now_local.hour, now_local.minute, now_local.second
        );
        // 历史条目存的是 Unix 秒；换算本地时间只需当前时区偏移（同一进程运行期间足够）。
        let local_offset_secs = padada_core::history::unix_from_civil(
            now_local.year as i64,
            now_local.month,
            now_local.day,
            now_local.hour,
            now_local.minute,
            now_local.second,
        ) - std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.history_offset_secs = local_offset_secs;

        let update_source = self.settings.update_source;
        let update_check = self.settings.update_check;
        // 版本号优先取「发现的新版本」，其次取上次已下载就绪的版本。
        let update_version = self
            .update_info
            .as_ref()
            .map(|i| i.version.as_str())
            .or_else(|| self.update_ready.as_ref().map(|r| r.version.as_str()));
        let actions = {
            let mut view = SettingsView {
                settings: &mut self.settings,
                history: &self.history,
                thumbs: &self.thumbs,
                history_selected: &self.history_selected,
                history_query: &mut self.history_query,
                history_cursor: self.history_cursor.as_deref(),
                upload_queue: self.upload_queue.as_ref(),
                upload_busy: self.upload_queue_busy,
                upload_provider: self.upload_queue_provider.as_deref(),
                history_kind: self.history_kind,
                tab: &mut self.settings_tab,
                version: APP_VERSION,
                data_dir: &data_dir,
                recording: self.recording,
                recording_tool: self.recording_tool,
                scroll_init: &mut self.scroll_init,
                toolbar_drag: &mut self.toolbar_drag,
                toolbar_menu: self.toolbar_menu,
                // 三项授权状态每帧现查：AXIsProcessTrusted / CGPreflightScreenCaptureAccess
                // 都是无副作用的内存查询，用户去系统设置改完回来立刻能看到变化。
                permissions,
                // 目录文案由 app 层算好注入：UI 不碰路径（铁律三）。
                // 缩成 `~/…` 与真机一致（真机就显示 `~/Documents/screenshots`）。
                save_dir_label: &save_dir_label,
                record_dir_label: &record_dir_label,
                naming: &naming,
                naming_record: &naming_record,
                naming_target: &mut self.naming_target,
                // 设备列表由平台层枚举（CoreAudio / waveIn），UI 层只负责显示。
                mic_devices,
                record_system_audio_available,
                record_microphone_available,
                update_status: &self.update_status,
                update_state: &self.update_state,
                update_version,
                update_error: self.update_error.as_deref(),
                update_source,
                update_check,
                clock: &clock,
                gallery: self.gallery,
                gallery_page: self.gallery_page,
                window_controls_left: padada_platform::window_controls_on_left(),
                local_offset_secs,
            };
            settings_panel::show(ui, &mut view)
        };

        for action in actions {
            match action {
                SettingsAction::PickSaveDir => {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.settings.save_dir = Some(dir.to_string_lossy().to_string());
                        self.persist_settings();
                    }
                }
                SettingsAction::PickRecordDir => {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.settings.record_dir = Some(dir.to_string_lossy().to_string());
                        self.persist_settings();
                    }
                }
                SettingsAction::RevealSaveDir => {
                    let dir = self
                        .settings
                        .save_dir
                        .clone()
                        .map(std::path::PathBuf::from)
                        .unwrap_or_else(storage::default_save_dir);
                    let _ = std::fs::create_dir_all(&dir);
                    if let Err(e) = padada_platform::shell::open_in_file_manager(&dir) {
                        self.toast(format!("{e}"));
                    }
                }
                SettingsAction::RevealRecordDir => {
                    let dir = self
                        .settings
                        .record_dir
                        .clone()
                        .map(std::path::PathBuf::from)
                        .unwrap_or_else(default_record_dir);
                    let _ = std::fs::create_dir_all(&dir);
                    if let Err(e) = padada_platform::shell::open_in_file_manager(&dir) {
                        self.toast(format!("{e}"));
                    }
                }
                SettingsAction::RecordFormat(_)
                | SettingsAction::RecordSave(_)
                | SettingsAction::RecordGifFps(_)
                | SettingsAction::RecordSystemAudio(_)
                | SettingsAction::MicDevice(_)
                | SettingsAction::OcrProvider(_)
                | SettingsAction::TranslateChanged
                | SettingsAction::FileNaming
                | SettingsAction::QualityUpload(_)
                | SettingsAction::QualitySave(_)
                | SettingsAction::QualityClipboard(_)
                | SettingsAction::JpegQuality(_)
                | SettingsAction::PngCompression(_)
                | SettingsAction::ShowInFinder(_)
                | SettingsAction::ImageHostSaved
                | SettingsAction::AskSavePath(_)
                | SettingsAction::HistoryLimit
                | SettingsAction::WatermarkChanged => {
                    self.persist_settings();
                }
                SettingsAction::PickWatermarkImage => {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
                        .pick_file()
                    {
                        self.settings.watermark.image_path = path.display().to_string();
                        self.reload_watermark_image();
                        self.persist_settings();
                        if self.watermark_image.is_none() {
                            self.toast("无法读取水印图片");
                        }
                    }
                }
                SettingsAction::HistorySettingsChanged => {
                    self.persist_settings();
                }
                SettingsAction::PickHistoryExportDir => {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.settings.history_export_dir = Some(dir.display().to_string());
                        self.persist_settings();
                    }
                }
                SettingsAction::HistoryExportSettings => {
                    self.persist_settings();
                }
                SettingsAction::ExportSelectedHistory => {
                    let visible: std::collections::BTreeSet<String> =
                        self.filtered_history_ids().into_iter().collect();
                    let ids: Vec<String> = self
                        .history_selected
                        .iter()
                        .filter(|id| visible.contains(*id))
                        .cloned()
                        .collect();
                    self.export_history_batch(&ctx, ids);
                }
                SettingsAction::StartBatchUpload => self.start_selected_batch_upload(&ctx),
                SettingsAction::RetryUploadItem(index) => self.retry_upload_item(&ctx, index),
                SettingsAction::ClearUploadQueue => self.clear_upload_queue(),
                SettingsAction::CopyHistoryLink { id, markdown } => {
                    let url = self
                        .history
                        .iter()
                        .find(|e| e.id == id)
                        .and_then(|e| e.link.clone());
                    if let Some(url) = url {
                        let text = padada_core::imagehost::format_link(&url, markdown);
                        if let Err(e) = padada_platform::clipboard::copy_text(&text) {
                            self.toast(format!("复制失败：{e}"));
                        } else {
                            self.toast("已复制链接");
                        }
                    }
                }
                SettingsAction::OpenHistoryLink(id) => {
                    let url = self
                        .history
                        .iter()
                        .find(|e| e.id == id)
                        .and_then(|e| e.link.clone());
                    if let Some(url) = url {
                        if let Err(e) = padada_platform::open_url(&url) {
                            self.toast(format!("打开链接失败：{e}"));
                        }
                    }
                }
                SettingsAction::RemoveHistoryLink(id) => {
                    self.remove_history_link(&id);
                    self.toast(padada_core::i18n::tr(
                        self.settings.lang,
                        "已移除链接记录，本地历史保留",
                        "link record removed; local history kept",
                    ));
                }
                SettingsAction::ImageHostTest(provider) => {
                    self.start_test_upload(&ctx, provider);
                }
                SettingsAction::CopyText(text) => {
                    if let Err(e) = padada_platform::clipboard::copy_text(&text) {
                        self.toast(format!("复制失败：{e}"));
                    } else {
                        self.toast("已复制");
                    }
                }
                SettingsAction::OpenDataDir => {
                    if let Err(e) = padada_platform::shell::open_in_file_manager(&self.data_dir)
                    {
                        self.toast(format!("{e}"));
                    }
                }
                SettingsAction::ChangeDataDir => {
                    // 取消选择 = 什么都不做：当前目录与数据保持不变。
                    if let Some(dir) = rfd::FileDialog::new()
                        .set_directory(&self.data_dir)
                        .pick_folder()
                    {
                        match storage::change_data_dir(&dir) {
                            Ok(_) => self.toast(padada_core::i18n::tr(
                                self.settings.lang,
                                "数据目录已更改，重启后生效",
                                "Data folder changed. Restart to apply.",
                            )),
                            Err(e) => self.toast(format!("{e}")),
                        }
                    }
                }
                SettingsAction::OpenLogDir => {
                    let _ = std::fs::create_dir_all(&self.data_dir);
                    let log = self.data_dir.join("debug.log");
                    let target = if log.exists() { log } else { self.data_dir.clone() };
                    let result = if target.is_file() {
                        padada_platform::shell::reveal_in_file_manager(&target)
                    } else {
                        padada_platform::shell::open_in_file_manager(&target)
                    };
                    if let Err(e) = result {
                        self.toast(format!("{e}"));
                    }
                }
                SettingsAction::RefreshMicDevices => {
                    // 下一帧重新枚举（系统调用仍由平台层在页面入口做，不塞在这里）。
                    self.mic_devices_ready = false;
                    ctx.request_repaint();
                }
                SettingsAction::RecordMic(on) => {
                    // 关麦克风时把已选设备一起清空：真机再打开时回到「系统默认」，
                    // 否则会残留一台已拔掉的设备名。
                    if !on {
                        self.settings.mic_device = None;
                    }
                    self.persist_settings();
                }
                SettingsAction::OpenPermission(kind) => {
                    if let Err(e) = padada_platform::permission::open_permission_settings(kind) {
                        self.toast(&format!("{e}"));
                    }
                }
                SettingsAction::Close => {
                    self.flush_beautify_persist();
                    self.persist_settings();
                    if !self.resume_edit_after_settings(&ctx) {
                        padada_shell::App::on_close(self, &ctx);
                    }
                }
                SettingsAction::QuitApp => {
                    // 侧栏「退出应用」：走和托盘菜单相同的退出路径（落盘 / 录制收尾都在里面）。
                    self.quit_app(&ctx);
                }
                SettingsAction::ClearHistory => {
                    storage::clear_history();
                    self.history.clear();
                    self.thumbs.clear();
                    self.history_selected.clear();
                    self.editor_drafts.clear();
                }
                SettingsAction::CopyHistory(id) => self.copy_history(&id),
                SettingsAction::HistoryCursor(id) => self.history_cursor = Some(id),
                SettingsAction::HistoryMove(delta) => {
                    let ids = self.filtered_history_ids();
                    let len = ids.len();
                    if len == 0 {
                        self.history_cursor = None;
                    } else {
                        let idx = self
                            .history_cursor
                            .as_ref()
                            .and_then(|id| ids.iter().position(|x| x == id));
                        let next = match idx {
                            Some(i) => (i as i32 + delta).clamp(0, len as i32 - 1) as usize,
                            None if delta >= 0 => 0,
                            None => len - 1,
                        };
                        self.history_cursor = Some(ids[next].clone());
                    }
                }
                SettingsAction::SetHistoryKind(kind) => {
                    self.history_kind = kind;
                }
                SettingsAction::ToggleHistoryLock => {
                    self.settings.history_locked = !self.settings.history_locked;
                    self.persist_settings();
                }
                SettingsAction::ToggleHistoryNotch => {
                    self.settings.history_notch = !self.settings.history_notch;
                    self.persist_settings();
                }
                SettingsAction::HistoryActivate => {
                    if let Some(id) = self.history_cursor.clone() {
                        self.copy_history(&id);
                    }
                }
                SettingsAction::EditHistory(id) => {
                    self.persist_settings();
                    let file = self.history.iter().find(|e| e.id == id).and_then(|e| {
                        if e.kind == padada_core::history::HistoryKind::File {
                            e.path.clone()
                        } else {
                            None
                        }
                    });
                    if let Some(path) = file {
                        let _ = padada_platform::shell::open_in_file_manager(std::path::Path::new(
                            &path,
                        ));
                    } else {
                        self.open_history_doc(&ctx, &id);
                    }
                }
                SettingsAction::ToggleHistorySelected(id) => {
                    if !self.history_selected.remove(&id) {
                        self.history_selected.insert(id);
                    }
                }
                SettingsAction::SelectAllHistory => {
                    // 增量选中当前筛选结果，保留隐藏项已有的选择。
                    self.history_selected.extend(self.filtered_history_ids());
                }
                SettingsAction::ClearHistorySelection => {
                    // 只取消当前筛选结果里的选择，隐藏项保留。
                    let visible: std::collections::BTreeSet<String> =
                        self.filtered_history_ids().into_iter().collect();
                    self.history_selected.retain(|id| !visible.contains(id));
                }
                SettingsAction::DeleteSelectedHistory => {
                    // 只删除当前筛选结果里选中的项，隐藏项不受影响。
                    let visible: std::collections::BTreeSet<String> =
                        self.filtered_history_ids().into_iter().collect();
                    let ids: Vec<String> = self
                        .history_selected
                        .iter()
                        .filter(|id| visible.contains(*id))
                        .cloned()
                        .collect();
                    for id in &ids {
                        if let Some(entry) = self.history.iter().find(|e| &e.id == id).cloned() {
                            storage::delete_history(&entry);
                            self.history.retain(|e| &e.id != id);
                            self.thumbs.remove(id);
                        }
                    }
                    // 只移除被删除项的选择；隐藏项的选中保留。
                    for id in &ids {
                        self.forget_editor_draft(id);
                    }
                    self.history_selected.retain(|id| !ids.contains(id));
                }
                SettingsAction::ToggleHistoryStar(id) => {
                    if let Some(starred) = storage::toggle_history_star(&id) {
                        if let Some(entry) = self.history.iter_mut().find(|e| e.id == id) {
                            entry.starred = starred;
                        }
                    }
                }
                SettingsAction::DeleteHistory(id) => {
                    if let Some(entry) = self.history.iter().find(|e| e.id == id).cloned() {
                        storage::delete_history(&entry);
                        self.history.retain(|e| e.id != id);
                        self.thumbs.remove(&id);
                        self.history_selected.remove(&id);
                        self.forget_editor_draft(&id);
                    }
                }
                SettingsAction::ChooseSaveDir => {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.settings.save_dir = Some(dir.display().to_string());
                        self.persist_settings();
                    }
                }
                SettingsAction::ResetSaveDir => {
                    self.settings.save_dir = None;
                    self.persist_settings();
                }
                SettingsAction::OpenSaveDir => {
                    let dir = self
                        .settings
                        .save_dir
                        .clone()
                        .map(std::path::PathBuf::from)
                        .unwrap_or_else(storage::default_save_dir);
                    let _ = std::fs::create_dir_all(&dir);
                    if let Err(e) = padada_platform::shell::open_in_file_manager(&dir) {
                        self.toast(format!("{e}"));
                    }
                }
                SettingsAction::Lang(l) => {
                    self.settings.lang = l;
                    self.sync_tray();
                    self.persist_settings();
                }
                SettingsAction::Theme(pref) => {
                    let spec = match pref {
                        padada_core::ThemePref::Light => "light",
                        padada_core::ThemePref::Dark => "dark",
                        padada_core::ThemePref::System => {
                            if padada_platform::system_theme_dark().unwrap_or(true) {
                                "dark"
                            } else {
                                "light"
                            }
                        }
                    };
                    if let Err(e) = theme::apply_skin(spec) {
                        self.toast(format!("{e}"));
                    } else {
                        theme::apply_style(&ctx);
                        self.persist_settings();
                    }
                    ctx.request_repaint();
                }
                SettingsAction::ShortcutRecord(action) => {
                    // 开始录制前丢掉旧的钩子双击缓存，避免录到一个陈旧按键。
                    self.pending_mod_tap = None;
                    if self.recording == Some(action) {
                        self.recording = None;
                    } else {
                        self.recording = Some(action);
                        self.rec_mod_last = None;
                        self.rec_mod_down = [false; 4];
                    }
                }
                SettingsAction::ShortcutClear(action) => {
                    self.settings.shortcuts.insert(action.id().to_string(), String::new());
                    if self.recording == Some(action) {
                        self.recording = None;
                    }
                    self.persist_settings();
                    self.sync_tray();
                }
                SettingsAction::ShortcutsReset => {
                    self.settings.shortcuts = padada_core::shortcut::default_bindings();
                    self.settings.tool_shortcuts.clear();
                    self.recording = None;
                    self.recording_tool = None;
                    self.persist_settings();
                    self.sync_tray();
                }
                SettingsAction::ToolbarShortcutsReset => {
                    self.settings.tool_shortcuts.clear();
                    self.recording_tool = None;
                    self.persist_settings();
                }
                SettingsAction::ToolbarLayout(layout) => {
                    self.settings.toolbar = *layout;
                    self.persist_settings();
                }
                SettingsAction::ToolbarReset => {
                    // 规范：布局重置只恢复排序与显隐，不碰工具快捷键。
                    self.settings.toolbar =
                        padada_core::toolbar::ToolbarLayout::default_layout();
                    self.persist_settings();
                }
                SettingsAction::ToolbarMenuOpen { item, at } => {
                    self.toolbar_menu = Some(padada_ui::settings_panel::ToolbarMenu { item, at });
                    ctx.request_repaint();
                }
                SettingsAction::ToolbarMenuClose => {
                    self.toolbar_menu = None;
                }
                SettingsAction::ToolbarShortcutRecord(item) => {
                    self.toolbar_menu = None;
                    self.recording = None;
                    self.recording_tool = Some(item);
                }
                SettingsAction::ToolbarShortcutClear(item) => {
                    self.toolbar_menu = None;
                    // 空串 = 显式清除；删键会回落默认，所以不能删
                    self.settings
                        .tool_shortcuts
                        .insert(item.id().to_string(), String::new());
                    if self.recording_tool == Some(item) {
                        self.recording_tool = None;
                    }
                    self.persist_settings();
                }
                SettingsAction::ShowMenuBarIcon(enabled) => {
                    self.settings.show_menu_bar_icon = enabled;
                    self.sync_tray();
                    self.persist_settings();
                }
                SettingsAction::CopyToast(on) => {
                    self.settings.copy_toast = on;
                    self.persist_settings();
                }
                SettingsAction::CountdownSecs(secs) => {
                    self.settings.countdown_secs = secs.clamp(3, 60);
                    self.persist_settings();
                }
                SettingsAction::WindowShadow(on) => {
                    self.settings.window_shadow = on;
                    self.persist_settings();
                }
                SettingsAction::ShadowSize(size) => {
                    self.settings.shadow_size = size.clamp(1, 70);
                    self.persist_settings();
                }
                SettingsAction::PinAllSpaces(on) => {
                    self.settings.pin_all_spaces = on;
                    self.apply_pin_all_spaces(on);
                    self.persist_settings();
                }
                SettingsAction::CheckUpdate => {
                    self.check_updates(&ctx, true);
                }
                SettingsAction::InstallUpdate => {
                    // 下载已完成 → 立即重启安装；否则（用户提前点）开始下载。
                    if self.update_state.is_ready() {
                        self.install_ready_now(&ctx);
                    } else {
                        self.start_update_download(&ctx);
                    }
                }
                SettingsAction::CancelUpdate => {
                    self.cancel_update_download();
                }
                SettingsAction::SetUpdateSource(source) => {
                    self.set_update_source(&ctx, source);
                }
                SettingsAction::SetUpdateCheck(on) => {
                    self.set_update_check(on);
                }
                SettingsAction::SetAutoDownload(on) => {
                    self.set_auto_download(&ctx, on);
                }
                SettingsAction::AutoStart(enabled) => {
                    self.settings.auto_start = enabled;
                    let _ = hotkey::set_auto_start(enabled);
                    self.persist_settings();
                }
            }
        }

        // 录制中：读取本帧按键；Esc 放弃、退格/Delete 清空、其余键直接绑定
        if let Some(action) = self.recording {
            match keymap::recorded(&ctx) {
                keymap::Recorded::Set(t) => {
                    self.bind_global_shortcut(action, t);
                }
                keymap::Recorded::Clear => {
                    self.settings.shortcuts.insert(action.id().to_string(), String::new());
                    self.recording = None;
                    self.persist_settings();
                    self.sync_tray();
                }
                keymap::Recorded::Cancel => {
                    self.recording = None;
                }
                keymap::Recorded::None => {}
            }
            if self.recording == Some(action) {
                if let Some(t) = self.double_mod_record(&ctx) {
                    self.bind_global_shortcut(action, t);
                }
            }
            ctx.request_repaint();
        }

        // 工具快捷键录制：与上面同一套按键语义，只是落到 tool_shortcuts
        if let Some(item) = self.recording_tool {
            match keymap::recorded(&ctx) {
                keymap::Recorded::Set(t) => {
                    self.settings
                        .tool_shortcuts
                        .insert(item.id().to_string(), t.to_id());
                    self.recording_tool = None;
                    self.persist_settings();
                }
                keymap::Recorded::Clear => {
                    self.settings
                        .tool_shortcuts
                        .insert(item.id().to_string(), String::new());
                    self.recording_tool = None;
                    self.persist_settings();
                }
                keymap::Recorded::Cancel => {
                    self.recording_tool = None;
                }
                keymap::Recorded::None => {}
            }
            ctx.request_repaint();
        }

        if self.recording.is_none()
            && self.recording_tool.is_none()
            && self.toolbar_menu.is_none()
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            // 和右上关闭钮同一条路径：托盘图标不可用时不隐藏，避免窗口失去入口。
            self.persist_settings();
            padada_shell::App::on_close(self, &ctx);
        }
    }
    /// 录制「双击修饰键」：egui 不把单独按修饰键报成 Key 事件，
    /// 只能在录制期间自己看 modifiers 的上升沿，420ms 内两次同一个键算双击。
    /// 复制一条历史，成功后按 used_at 提到最前。
    pub(crate) fn copy_history(&mut self, id: &str) {
        let mut copied = false;
        if let Some(e) = self.history.iter().find(|e| e.id == id) {
            if e.kind == padada_core::history::HistoryKind::File {
                if let Some(path) = &e.path {
                    match padada_platform::clipboard::copy_files(&[std::path::PathBuf::from(path)])
                    {
                        Ok(()) => {
                            copied = true;
                            self.toast_copied("已复制文件引用");
                        }
                        Err(e) => self.toast(format!("复制失败：{e}")),
                    }
                }
            } else if e.kind == padada_core::history::HistoryKind::Text {
                if let Some(text) = &e.text {
                    match padada_platform::clipboard::copy_text(text) {
                        Ok(()) => {
                            copied = true;
                            self.toast_copied("已复制文本");
                        }
                        Err(err) => self.toast(format!("复制失败：{err}")),
                    }
                }
            } else if let Some(img) = storage::load_history_image(e) {
                match padada_platform::clipboard::copy_image(&img) {
                    Ok(()) => {
                        copied = true;
                        // 与编辑器复制一致：关掉「复制成功后显示提示」就静默复制，
                        // 错误提示不受影响。
                        if self.settings.copy_toast {
                            self.toast_copied("已复制历史截图");
                        }
                    }
                    Err(e) => self.toast(format!("复制失败：{e}")),
                }
            }
        }
        if copied {
            if let Some(entry) = storage::promote_history(id) {
                self.history.retain(|e| e.id != id);
                self.history.insert(0, entry);
            }
        }
    }

    fn double_mod_record(&mut self, ctx: &egui::Context) -> Option<Trigger> {
        // 平台钩子能看见 Win 键，优先用它上报的双击修饰位。
        if let Some(bits) = self.pending_mod_tap.take() {
            return Some(Trigger::DoubleMod(bits));
        }
        let m = ctx.input(|i| i.modifiers);
        // Windows 上 Ctrl 会同时置 ctrl 与 command；存 META 才能与出厂默认
        // 的「双击 ⌘」显示一致。macOS 上 ctrl 与 command 是两个键，分开存。
        let bits = [
            if m.command { MOD_META } else { MOD_CTRL },
            MOD_ALT,
            MOD_SHIFT,
        ];
        let down = [m.ctrl || m.command, m.alt, m.shift];
        for i in 0..3 {
            if down[i] && !self.rec_mod_down[i] {
                if let Some((last, at)) = self.rec_mod_last {
                    if last == bits[i] && at.elapsed() <= Duration::from_millis(420) {
                        self.rec_mod_last = None;
                        self.rec_mod_down = [false; 4];
                        return Some(Trigger::DoubleMod(bits[i]));
                    }
                }
                self.rec_mod_last = Some((bits[i], Instant::now()));
            }
            self.rec_mod_down[i] = down[i];
        }
        None
    }
}

mod persist;

use persist::{default_record_dir, user_path_label};

#[cfg(test)]
mod hotkey_record_tests {
    use super::*;
    use padada_core::shortcut::{Trigger, MOD_WIN};

    #[test]
    fn double_win_tap_is_recorded_from_platform_hook() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, None, None, None);
        app.pending_mod_tap = Some(MOD_WIN);
        assert_eq!(
            app.double_mod_record(&ctx),
            Some(Trigger::DoubleMod(MOD_WIN))
        );
        assert!(app.pending_mod_tap.is_none(), "录制后应消费掉 tap");
    }
}
