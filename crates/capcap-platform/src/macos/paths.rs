//! 目录约定（macOS 实现）。
//!
//! `~/Library/Application Support/ccWin` 放配置与历史；
//! `~/Pictures/ccWin` 为默认截图保存目录。
//!
//! 这两个位置是 macOS 的平台规则，与 Windows 不同，因此必须分平台实现。

use std::path::PathBuf;

use crate::api::PathsBackend;

/// macOS 目录后端。
pub struct MacPaths;

impl PathsBackend for MacPaths {
    fn data_dir(&self) -> PathBuf {
        let base = home().join("Library").join("Application Support");
        let cur = base.join(capcap_core::brand::NAME);
        // 老名字 ccWin 的数据（设置、历史、皮肤）不能丢：首启动时整体搬过来。
        crate::storage::adopt_legacy_dir(&base.join("ccWin"), &cur);
        cur
    }

    fn save_dir(&self) -> PathBuf {
        let pics = home().join("Documents").join("screenshots");
        if std::fs::create_dir_all(&pics).is_ok() {
            return pics;
        }
        self.data_dir()
    }
}

/// 用户主目录。
///
/// 用 `HOME` 而不是引入 dirs crate：macOS 上该变量由 launchd 保证存在，
/// 且自启场景下 `HOME` 一定正确。
fn home() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}
