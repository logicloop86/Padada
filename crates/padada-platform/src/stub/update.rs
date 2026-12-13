//! Linux / 未支持平台的更新兜底：明确返回「不支持」，不静默。
//!
//! 将来接入 Linux 时，在这里实现 `extract` / `launch_install` 即可，
//! 上层与 `assembly.rs` 之外都不需要改。

use std::path::{Path, PathBuf};

const UNSUPPORTED: &str = "当前平台暂不支持自动更新，请手动下载新版。";

pub fn extract(_archive: &Path, _dest: &Path) -> Result<PathBuf, String> {
    Err(UNSUPPORTED.into())
}

pub fn launch_install(_staged: &Path) -> Result<(), String> {
    Err(UNSUPPORTED.into())
}

pub fn take_failure_note() -> Option<String> {
    None
}
