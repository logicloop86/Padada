//! 开机自启（Windows 实现）：写 HKCU Run 项，不依赖任何第三方 crate。

use std::process::Command;

use crate::api::{AutoStartBackend, PlatformError};

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = padada_core::brand::NAME;

/// Windows 开机自启后端。
pub struct WinAutoStart;

impl AutoStartBackend for WinAutoStart {
    fn supported(&self) -> bool {
        true
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError> {
        let exe = std::env::current_exe()?;
        let exe = exe.display().to_string();
        let status = if enabled {
            Command::new("reg")
                .args([
                    "add",
                    RUN_KEY,
                    "/v",
                    VALUE_NAME,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &format!("\"{exe}\" --tray"),
                    "/f",
                ])
                .status()?
        } else {
            Command::new("reg")
                .args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
                .status()?
        };
        if !status.success() {
            return Err(PlatformError::Failed(anyhow::anyhow!(
                "注册表写入失败，退出码 {:?}",
                status.code()
            )));
        }
        Ok(())
    }
}