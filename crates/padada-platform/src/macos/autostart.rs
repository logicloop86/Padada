//! 开机自启（macOS 实现）：LaunchAgent plist + launchctl。
//!
//! 写 `~/Library/LaunchAgents/com.padada.app.plist`，ProgramArguments 指向当前
//! 可执行文件，RunAtLoad=true。启用时先 bootout 旧任务再 bootstrap；关闭时
//! bootout 并删除 plist。

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::api::{AutoStartBackend, PlatformError};

const LABEL: &str = "com.padada.app";

/// macOS 开机自启后端。
pub struct MacAutoStart;

impl AutoStartBackend for MacAutoStart {
    fn supported(&self) -> bool {
        true
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError> {
        let plist = plist_path()?;
        let uid = current_uid()?;
        let domain = format!("gui/{uid}");
        let target = format!("{domain}/{LABEL}");
        let plist_s = plist.to_string_lossy().to_string();

        if enabled {
            if let Some(dir) = plist.parent() {
                fs::create_dir_all(dir)?;
            }
            let exe = std::env::current_exe()?;
            let xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>Label</key><string>{LABEL}</string>\n\
  <key>ProgramArguments</key>\n\
  <array><string>{}</string></array>\n\
  <key>RunAtLoad</key><true/>\n\
  <key>KeepAlive</key><false/>\n\
</dict>\n\
</plist>\n",
                xml_escape(&exe.to_string_lossy())
            );
            fs::write(&plist, xml)?;
            // 已加载时 bootstrap 会失败，先尽量卸载旧任务（未加载也不算错）。
            let _ = launchctl(&["bootout", &target]);
            let _ = launchctl(&["bootout", &domain, &plist_s]);
            if !launchctl(&["bootstrap", &domain, &plist_s])? {
                let _ = fs::remove_file(&plist);
                return Err(PlatformError::Failed(anyhow::anyhow!(
                    "launchctl bootstrap 失败"
                )));
            }
        } else {
            let _ = launchctl(&["bootout", &target]);
            let _ = launchctl(&["bootout", &domain, &plist_s]);
            if plist.exists() {
                fs::remove_file(&plist)?;
            }
        }
        Ok(())
    }
}

fn plist_path() -> Result<PathBuf, PlatformError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| PlatformError::Failed(anyhow::anyhow!("HOME 未设置")))?;
    Ok(home
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{LABEL}.plist")))
}

fn current_uid() -> Result<String, PlatformError> {
    let out = Command::new("id").arg("-u").output()?;
    if !out.status.success() {
        return Err(PlatformError::Failed(anyhow::anyhow!("读取 uid 失败")));
    }
    let uid = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if uid.is_empty() {
        return Err(PlatformError::Failed(anyhow::anyhow!("uid 为空")));
    }
    Ok(uid)
}

fn launchctl(args: &[&str]) -> Result<bool, PlatformError> {
    let status = Command::new("launchctl").args(args).status()?;
    Ok(status.success())
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}
