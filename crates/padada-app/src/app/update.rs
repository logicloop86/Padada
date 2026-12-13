//! 自动更新流程：检查、下载、校验、安装与状态机。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::Context;
use padada_core::update::{available_for, feed_urls};

pub(crate) enum DownloadEvent {
    Progress(u64, u64),
    Ready(std::path::PathBuf),
    Failed(String),
}

impl super::App {
    pub(crate) fn poll_update(&mut self, ctx: &Context) {
        if self.update_startup_at.is_some_and(|t| Instant::now() >= t) {
            self.update_startup_at = None;
            let now = unix_now();
            let due = now.saturating_sub(self.settings.update_last_check) >= 24 * 3600;
            if self.settings.update_check && due && self.update_check_rx.is_none() {
                self.check_updates(ctx, false);
            }
        }
        if let Some(rx) = self.update_check_rx.as_ref() {
            match rx.try_recv() {
                Ok(Ok((Some(info), used))) => {
                    self.update_check_rx = None;
                    self.update_status = format!("发现新版本 v{}（来源：{}）", info.version, source_name(&used));
                    self.update_info = Some(info);
                    self.settings.update_last_check = unix_now();
                    self.persist_settings();
                }
                Ok(Ok((None, used))) => {
                    self.update_check_rx = None;
                    self.update_status = format!("已是最新版本（来源：{}）", source_name(&used));
                    self.settings.update_last_check = unix_now();
                    self.persist_settings();
                }
                Ok(Err(e)) => {
                    self.update_check_rx = None;
                    self.update_status = format!("检查失败：{e}");
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.update_check_rx = None;
                    self.update_status = "检查失败：后台线程已退出".to_owned();
                }
            }
        }
        if let Some(rx) = self.update_download_rx.as_ref() {
            match rx.try_recv() {
                Ok(DownloadEvent::Progress(got, total)) => {
                    self.update_progress = Some((got, total));
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                Ok(DownloadEvent::Ready(staging)) => {
                    self.update_download_rx = None;
                    self.update_progress = None;
                    self.update_cancel = None;
                    match padada_platform::update::launch_install(&staging) {
                        Ok(()) => self.quit_app(ctx),
                        Err(e) => self.update_status = format!("安装失败：{e}"),
                    }
                }
                Ok(DownloadEvent::Failed(e)) => {
                    self.update_download_rx = None;
                    self.update_progress = None;
                    self.update_cancel = None;
                    self.update_status = e;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.update_download_rx = None;
                    self.update_progress = None;
                    self.update_cancel = None;
                    self.update_status = "下载失败：后台线程已退出".to_owned();
                }
            }
        }
    }

    pub(crate) fn check_updates(&mut self, ctx: &Context, manual: bool) {
        if self.update_check_rx.is_some() || self.update_download_rx.is_some() {
            if manual {
                self.update_status = "正在检查更新…".to_owned();
            }
            return;
        }
        let urls: Vec<String> = if let Ok(u) = std::env::var("PADADA_UPDATE_FEED") {
            vec![u]
        } else {
            feed_urls(self.settings.update_source, self.settings.lang)
                .into_iter()
                .map(str::to_owned)
                .collect()
        };
        let (tx, rx) = mpsc::channel();
        self.update_check_rx = Some(rx);
        self.update_status = "正在检查更新…".to_owned();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let refs: Vec<&str> = urls.iter().map(String::as_str).collect();
            let result = padada_platform::update::check(&refs, padada_core::update::UPDATE_PUBLIC_KEY).and_then(|(m, used)| {
                // 平台/架构由 platform 层给出，app 不写任何平台判断。
                let (os, arch) = padada_platform::update::target_platform();
                Ok((available_for(&m, env!("CARGO_PKG_VERSION"), os, arch)?, used))
            });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }

    pub(crate) fn start_update_download(&mut self, ctx: &Context) {
        let Some(info) = self.update_info.clone() else {
            return;
        };
        if self.update_download_rx.is_some() {
            return;
        }
        // 暂存位置由平台决定：Windows 仍是数据目录（阶段 1 行为），
        // macOS 放系统临时目录，替换完成后删除。
        let dir = padada_platform::update::staging_dir(&info.version);
        // 文件名由资产格式决定（macOS 可能是 .dmg）；Windows 仍是 zip。
        let archive = dir.join(padada_core::update::asset_file_name(&info.asset));
        let staging = dir.join("staging");
        let cancel = Arc::new(AtomicBool::new(false));
        self.update_cancel = Some(cancel.clone());
        self.update_progress = Some((0, info.asset.size));
        self.update_status = format!("正在下载 v{}…", info.version);
        let (tx, rx) = mpsc::channel();
        self.update_download_rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let result = padada_platform::update::download(
                &info.asset,
                &archive,
                &cancel,
                |got, total| {
                    let _ = progress_tx.send(DownloadEvent::Progress(got, total));
                },
            )
            .and_then(|()| padada_platform::update::extract(&archive, &staging));
            match result {
                // Windows 返回 padada.exe，macOS 返回 Padada.app；交给 launch_install 判断。
                Ok(installed) => {
                    let _ = tx.send(DownloadEvent::Ready(installed));
                }
                Err(e) => {
                    let _ = tx.send(DownloadEvent::Failed(if cancel.load(Ordering::Relaxed) {
                        "已取消更新".to_owned()
                    } else {
                        e
                    }));
                }
            }
            let _ = std::fs::remove_file(&archive);
            ctx.request_repaint();
        });
    }

    pub(crate) fn cancel_update_download(&mut self) {
        if let Some(c) = &self.update_cancel {
            c.store(true, Ordering::Relaxed);
            self.update_status = "正在取消…".to_owned();
        }
    }

    pub(crate) fn set_update_source(
        &mut self,
        ctx: &Context,
        source: padada_core::update::UpdateSource,
    ) {
        self.settings.update_source = source;
        self.persist_settings();
        self.update_status = "更新源已切换".to_owned();
        self.check_updates(ctx, true);
    }

    pub(crate) fn set_update_check(&mut self, on: bool) {
        self.settings.update_check = on;
        self.persist_settings();
    }
}

fn source_name(url: &str) -> &'static str {
    if url.contains("gitee.com") { "Gitee" } else if url.contains("github") { "GitHub" } else { "自定义" }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
