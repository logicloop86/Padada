//! 文件管理器集成（Linux / 兜底）：xdg-open。

use std::path::Path;
use std::process::Command;

use crate::api::{Capability, PlatformError, ShellBackend};

pub struct StubShell;

impl ShellBackend for StubShell {
    fn open_path(&self, path: &Path) -> Result<(), PlatformError> {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| PlatformError::Failed(anyhow::Error::new(e).context("打开目录失败")))
    }

    fn reveal_path(&self, path: &Path) -> Result<(), PlatformError> {
        // Linux 没有统一的「选中文件」命令；退回打开所在目录。
        self.open_path(path.parent().unwrap_or(path))
            .map_err(|_| PlatformError::Unsupported(Capability::Shell))
    }

    fn open_url(&self, url: &str) -> Result<(), PlatformError> {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| PlatformError::Failed(anyhow::Error::new(e).context("打开链接失败")))
    }
}
