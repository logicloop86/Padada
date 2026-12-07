//! 文件管理器集成（Windows）：explorer。

use std::path::Path;
use std::process::Command;

use crate::api::{PlatformError, ShellBackend};

pub struct WinShell;

impl ShellBackend for WinShell {
    fn open_path(&self, path: &Path) -> Result<(), PlatformError> {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| PlatformError::Failed(anyhow::Error::new(e).context("打开目录失败")))
    }

    fn reveal_path(&self, path: &Path) -> Result<(), PlatformError> {
        // /select, 后不能带空格分隔，explorer 把它当成同一个参数。
        let arg = format!("/select,{}", path.display());
        Command::new("explorer")
            .arg(arg)
            .spawn()
            .map(|_| ())
            .map_err(|e| PlatformError::Failed(anyhow::Error::new(e).context("定位文件失败")))
    }
}
