//! 自动更新的对外入口：网络、校验、解包与安装脚本。
//!
//! - 下载 / SHA256 / 安装脚本文本：`portable/update.rs`，Windows 与 macOS 共用；
//! - 解包与"退出后替换"：`win/update.rs` / `macos/update.rs`，
//!   由 `assembly.rs` 按平台选择（全项目唯一出现 `cfg` 的地方）。
//!
//! 这一层只做文件与进程，不做业务判断；UI / app 层只调用这里的函数。

use std::path::{Path, PathBuf};

pub use crate::portable::update::{
    app_bundle_from_exe, check, classify_install, download, is_app_translocated,
    mac_install_script, sh_quote, target_platform, verify_sha256, InstallOutcome, MacInstallPlan,
    UPDATE_ERR_BACKUP, UPDATE_ERR_LAUNCH, UPDATE_ERR_REPLACE, UPDATE_ERR_VERIFY,
};

/// 本次更新的下载/解包暂存目录（平台各自决定位置）。
pub fn staging_dir(version: &str) -> PathBuf {
    crate::assembly::update_staging_dir(version)
}

/// 解包到暂存目录，返回可直接安装的目标（Windows 是 `padada.exe`，macOS 是 `.app`）。
pub fn extract(archive: &Path, dest: &Path) -> Result<PathBuf, String> {
    crate::assembly::update_extract(archive, dest)
}

/// 生成并分离启动替换脚本；调用方随后退出进程。
pub fn launch_install(staged: &Path) -> Result<(), String> {
    crate::assembly::update_launch_install(staged)
}

/// 上次更新失败（已回滚旧版）留下的提示；启动时读一次即可。
pub fn take_failure_note() -> Option<String> {
    crate::assembly::update_take_failure_note()
}
