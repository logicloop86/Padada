//! 目录约定（Windows 实现）。
//!
//! `%LOCALAPPDATA%\padada` 放配置与历史；
//! `%USERPROFILE%\Documents\screenshots` 为默认截图保存目录。

use std::path::PathBuf;

use crate::api::PathsBackend;

/// Windows 目录后端。
pub struct WinPaths;

impl PathsBackend for WinPaths {
    fn data_dir(&self) -> PathBuf {
        std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(padada_core::brand::NAME)
    }

    fn save_dir(&self) -> PathBuf {
        let base = std::env::var("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| self.data_dir());
        let pics = base.join("Documents").join("screenshots");
        if std::fs::create_dir_all(&pics).is_ok() {
            return pics;
        }
        self.data_dir()
    }
}
