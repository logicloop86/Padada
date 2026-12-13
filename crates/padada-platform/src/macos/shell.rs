//! 文件管理器集成（macOS）：open / open -R。

use std::path::Path;
use std::process::Command;

use crate::api::{PlatformError, ShellBackend};

pub struct MacShell;

impl ShellBackend for MacShell {
    fn open_path(&self, path: &Path) -> Result<(), PlatformError> {
        Command::new("open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| PlatformError::Failed(anyhow::Error::new(e).context("打开目录失败")))
    }

    fn reveal_path(&self, path: &Path) -> Result<(), PlatformError> {
        Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| PlatformError::Failed(anyhow::Error::new(e).context("定位文件失败")))
    }

    fn open_url(&self, url: &str) -> Result<(), PlatformError> {
        Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| PlatformError::Failed(anyhow::Error::new(e).context("打开链接失败")))
    }
}
