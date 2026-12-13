//! 自动更新流程：检查、后台下载、校验、就绪与安装。
//!
//! 状态迁移全部交给 `padada_core::update::advance_auto_update`（纯逻辑、可单测）；
//! 本模块只负责把返回的 `AutoUpdateStep` 落成真实动作（起线程、写标记、弹提示）。
//!
//! 交互口径：
//! - 启动静默检查保留；发现新版本后按 `auto_download_update` 决定是否后台下载；
//! - 用户手动「检查更新」= 明确更新意图，发现新版本后总是后台下载；
//! - 下载不弹模态，进度在关于页显示，可取消；
//! - 下载 + SHA256 + ed25519 验签完成后标记 Ready，Toast / 托盘气泡 / 关于页徽标提示；
//! - Ready 后用户可「立即重启更新」，否则下次退出/重启时自动安装；
//! - 失败静默写错误日志，下次启动再试，也可在关于页点「重试」。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::Context;
use padada_core::i18n::tr;
use padada_core::update::{
    advance_auto_update, available_for, feed_urls, should_install_on_exit, AutoUpdateEvent,
    AutoUpdateState, AutoUpdateStep, ReadyUpdate,
};

pub(crate) enum DownloadEvent {
    Progress(u64, u64),
    Ready(PathBuf),
    Failed(String),
    Cancelled,
}

impl super::App {
    pub(crate) fn poll_update(&mut self, ctx: &Context) {
        if self.update_startup_at.is_some_and(|t| Instant::now() >= t) {
            self.update_startup_at = None;
            let now = unix_now();
            // 上次失败时即使未满 24h 也重试一次（「下次再试」）；成功后写
            // update_last_check 并清掉错误日志，恢复正常的 24h 限频。
            let due = now.saturating_sub(self.settings.update_last_check) >= 24 * 3600
                || self.update_error.is_some();
            // Ready / 安装中 / 正在下载时不重复检查；自动检查关掉时也不检查。
            if self.settings.update_check
                && due
                && self.update_check_rx.is_none()
                && !self.update_state.is_busy()
                && !self.update_state.is_ready()
            {
                self.check_updates(ctx, false);
            }
        }
        if let Some(rx) = self.update_check_rx.as_ref() {
            match rx.try_recv() {
                Ok(Ok((Some(info), used))) => {
                    self.update_check_rx = None;
                    self.update_status =
                        format!("发现新版本 v{}（来源：{}）", info.version, source_name(&used));
                    self.update_info = Some(info);
                    self.settings.update_last_check = unix_now();
                    self.persist_settings();
                    self.clear_update_error();
                    // 手动检查 = 明确更新意图；自动检查看设置。
                    let auto_download =
                        self.update_manual_check || self.settings.auto_download_update;
                    let step = advance_auto_update(
                        &mut self.update_state,
                        AutoUpdateEvent::CheckFinished {
                            found: true,
                            auto_download,
                        },
                    );
                    if step == AutoUpdateStep::StartDownload {
                        self.start_update_download(ctx);
                    }
                }
                Ok(Ok((None, used))) => {
                    self.update_check_rx = None;
                    self.update_status = format!("已是最新版本（来源：{}）", source_name(&used));
                    self.settings.update_last_check = unix_now();
                    self.persist_settings();
                    self.clear_update_error();
                    advance_auto_update(
                        &mut self.update_state,
                        AutoUpdateEvent::CheckFinished {
                            found: false,
                            auto_download: self.update_manual_check
                                || self.settings.auto_download_update,
                        },
                    );
                }
                Ok(Err(e)) => {
                    self.update_check_rx = None;
                    self.update_status = format!("检查失败：{e}");
                    // 后台静默失败：只记录，不弹窗、不打断使用。
                    self.record_update_failure(format!("检查失败：{e}"));
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.update_check_rx = None;
                    self.update_status = "检查失败：后台线程已退出".to_owned();
                    self.record_update_failure("检查失败：后台线程已退出");
                }
            }
        }
        if let Some(rx) = self.update_download_rx.as_ref() {
            match rx.try_recv() {
                Ok(DownloadEvent::Progress(got, total)) => {
                    advance_auto_update(
                        &mut self.update_state,
                        AutoUpdateEvent::Progress { got, total },
                    );
                    if let Some(pct) = self.update_state.percent() {
                        self.update_tray_progress(pct);
                    }
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                Ok(DownloadEvent::Ready(staged)) => {
                    self.update_download_rx = None;
                    self.update_progress_stop();
                    self.update_tray_pct = None;
                    let version = self
                        .update_info
                        .as_ref()
                        .map(|i| i.version.clone())
                        .unwrap_or_default();
                    let ready = ReadyUpdate {
                        version: version.clone(),
                        staged: staged.display().to_string(),
                    };
                    padada_platform::storage::save_ready_update(&ready);
                    self.update_ready = Some(ready);
                    self.update_status = format!("更新已就绪 v{version}");
                    self.clear_update_error();
                    let step = advance_auto_update(
                        &mut self.update_state,
                        AutoUpdateEvent::DownloadFinished,
                    );
                    if step == AutoUpdateStep::NotifyReady {
                        self.notify_update_ready(ctx);
                    }
                }
                Ok(DownloadEvent::Failed(e)) => {
                    self.update_download_rx = None;
                    self.update_progress_stop();
                    self.update_tray_pct = None;
                    self.update_status = format!("下载失败：{e}");
                    self.record_update_failure(format!("下载失败：{e}"));
                    // 失败静默：只记录，不弹 Toast / 托盘气泡。
                    self.tray.set_tip(padada_core::brand::NAME);
                }
                Ok(DownloadEvent::Cancelled) => {
                    self.update_download_rx = None;
                    self.update_progress_stop();
                    self.update_tray_pct = None;
                    self.update_status = "已取消更新".to_owned();
                    self.tray.set_tip(padada_core::brand::NAME);
                    advance_auto_update(&mut self.update_state, AutoUpdateEvent::Cancelled);
                    ctx.request_repaint();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.update_download_rx = None;
                    self.update_progress_stop();
                    self.update_tray_pct = None;
                    self.update_status = "下载失败：后台线程已退出".to_owned();
                    self.record_update_failure("下载失败：后台线程已退出");
                    self.tray.set_tip(padada_core::brand::NAME);
                }
            }
        }
    }

    pub(crate) fn check_updates(&mut self, ctx: &Context, manual: bool) {
        if self.update_state.is_ready() {
            self.update_status = "更新已就绪，等待安装".to_owned();
            return;
        }
        if self.update_check_rx.is_some() || self.update_download_rx.is_some() {
            if manual {
                self.update_status = "正在检查更新…".to_owned();
            }
            return;
        }
        if self.update_state.is_busy() {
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
        self.update_manual_check = manual;
        self.update_status = "正在检查更新…".to_owned();
        advance_auto_update(&mut self.update_state, AutoUpdateEvent::CheckRequested);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let refs: Vec<&str> = urls.iter().map(String::as_str).collect();
            let result = padada_platform::update::check(
                &refs,
                padada_core::update::UPDATE_PUBLIC_KEY,
            )
            .and_then(|(m, used)| {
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
        if self.update_download_rx.is_some()
            || self.update_state.is_ready()
            || matches!(self.update_state, AutoUpdateState::Installing)
        {
            return;
        }
        // 暂存位置由平台决定：Windows 仍是数据目录，macOS 放系统临时目录。
        let dir = padada_platform::update::staging_dir(&info.version);
        // 文件名由资产格式决定（macOS 可能是 .dmg）；Windows 仍是 zip。
        let archive = dir.join(padada_core::update::asset_file_name(&info.asset));
        let staging = dir.join("staging");
        let cancel = Arc::new(AtomicBool::new(false));
        self.update_cancel = Some(cancel.clone());
        advance_auto_update(
            &mut self.update_state,
            AutoUpdateEvent::DownloadStarted {
                total: info.asset.size,
            },
        );
        self.update_status = format!("正在下载 v{}…", info.version);
        let lang = self.settings.lang;
        self.update_tray_pct = Some(0);
        self.tray.set_tip(format!(
            "{} v{} 0%",
            tr(lang, "正在下载", "Downloading"),
            info.version
        ));
        self.tray.notify(
            tr(lang, "正在下载更新", "Downloading update"),
            format!(
                "{} v{}",
                tr(lang, "后台下载中", "Downloading in background"),
                info.version
            ),
        );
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
                    let _ = if cancel.load(Ordering::Relaxed) {
                        tx.send(DownloadEvent::Cancelled)
                    } else {
                        tx.send(DownloadEvent::Failed(e))
                    };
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

    /// 用户在关于页点「立即重启更新」：启动替换脚本后立刻退出进程。
    pub(crate) fn install_ready_now(&mut self, ctx: &Context) {
        let Some(ready) = self.update_ready.clone() else {
            self.update_status = "更新尚未准备好".to_owned();
            return;
        };
        let staged = PathBuf::from(&ready.staged);
        if !staged.exists() {
            self.update_ready = None;
            padada_platform::storage::clear_ready_update();
            self.record_update_failure("更新文件已丢失，请重新检查更新");
            return;
        }
        advance_auto_update(&mut self.update_state, AutoUpdateEvent::InstallStarted);
        self.update_status = format!("正在安装 v{}…", ready.version);
        match padada_platform::update::launch_install(&staged) {
            Ok(()) => {
                self.update_ready = None;
                padada_platform::storage::clear_ready_update();
                // quit_app 里不会再安装一次（状态已不是 Ready）。
                self.quit_app(ctx);
            }
            Err(e) => {
                self.update_status = format!("安装失败：{e}");
                self.record_update_failure(format!("安装失败：{e}"));
            }
        }
    }

    /// 真正退出前调用：已就绪的更新在这里启动替换脚本。
    ///
    /// 无论安装脚本是否成功启动，进程随后都会退出；脚本自己负责备份/回滚，
    /// 失败原因写在数据目录的 note 文件里，下次启动读到并显示在关于页。
    pub(crate) fn maybe_install_ready_on_exit(&mut self) {
        if !should_install_on_exit(&self.update_state) {
            return;
        }
        let Some(ready) = self.update_ready.clone() else {
            return;
        };
        let staged = PathBuf::from(&ready.staged);
        if !staged.exists() {
            self.update_ready = None;
            padada_platform::storage::clear_ready_update();
            self.record_update_failure("更新文件已丢失，未能在退出时安装");
            return;
        }
        advance_auto_update(&mut self.update_state, AutoUpdateEvent::InstallStarted);
        match padada_platform::update::launch_install(&staged) {
            Ok(()) => {
                self.update_ready = None;
                padada_platform::storage::clear_ready_update();
            }
            Err(e) => {
                self.record_update_failure(format!("退出安装失败：{e}"));
            }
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

    /// 「自动下载更新」开关。打开时如果已经有检查到的新版本，立刻开始后台下载。
    pub(crate) fn set_auto_download(&mut self, ctx: &Context, on: bool) {
        self.settings.auto_download_update = on;
        self.persist_settings();
        advance_auto_update(&mut self.update_state, AutoUpdateEvent::SetAutoDownload(on));
        let idle = matches!(
            self.update_state,
            AutoUpdateState::Idle | AutoUpdateState::Disabled
        );
        if on && idle && self.update_info.is_some() && self.update_download_rx.is_none() {
            self.start_update_download(ctx);
        }
    }

    /// 记录一次更新失败：关于页错误日志 + 状态机 + 日志文件（下次启动仍能看到）。
    pub(crate) fn record_update_failure(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        self.update_error = Some(msg.clone());
        padada_platform::storage::save_update_error(&msg);
        advance_auto_update(&mut self.update_state, AutoUpdateEvent::Failed(msg));
    }

    /// 成功路径清掉旧错误日志（错误日志卡回到「暂无错误日志」）。
    fn clear_update_error(&mut self) {
        if self.update_error.take().is_some() {
            padada_platform::storage::clear_update_error();
        }
    }

    fn update_progress_stop(&mut self) {
        self.update_cancel = None;
    }

    /// 托盘悬停提示按 10% 一档更新，避免每个进度事件都唤醒托盘线程。
    fn update_tray_progress(&mut self, pct: u32) {
        let bucket = pct / 10;
        if self.update_tray_pct == Some(bucket) {
            return;
        }
        self.update_tray_pct = Some(bucket);
        let lang = self.settings.lang;
        let version = self
            .update_info
            .as_ref()
            .map(|i| i.version.clone())
            .unwrap_or_default();
        self.tray.set_tip(format!(
            "{} v{} {pct}%",
            tr(lang, "正在下载", "Downloading"),
            version
        ));
    }

    fn notify_update_ready(&mut self, ctx: &Context) {
        let lang = self.settings.lang;
        let version = self
            .update_info
            .as_ref()
            .map(|i| i.version.clone())
            .or_else(|| self.update_ready.as_ref().map(|r| r.version.clone()))
            .unwrap_or_default();
        let message = format!(
            "{} v{version}",
            tr(lang, "更新已就绪", "Update ready")
        );
        self.toast(message);
        self.tray.set_tip(format!(
            "{} v{version}",
            tr(lang, "更新已就绪", "Update ready")
        ));
        self.tray.notify(
            tr(lang, "更新已就绪", "Update ready"),
            tr(
                lang,
                "退出应用时自动安装，或在关于页选择立即重启更新",
                "Installs on quit, or restart now from About",
            ),
        );
        ctx.request_repaint();
    }
}


fn source_name(url: &str) -> &'static str {
    if url.contains("gitee.com") {
        "Gitee"
    } else if url.contains("github") {
        "GitHub"
    } else {
        "自定义"
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_name_recognizes_feeds() {
        assert_eq!(source_name("https://gitee.com/x/latest.json"), "Gitee");
        assert_eq!(source_name("https://raw.githubusercontent.com/x"), "GitHub");
        assert_eq!(source_name("http://127.0.0.1:9/feed"), "自定义");
    }
}
