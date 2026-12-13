//! 文件管理器集成的接口契约（零 cfg）。
//!
//! 打开目录、在文件管理器中定位一个文件，两个系统的命令与语义都不同：
//! macOS 是 open / open -R，Windows 是 explorer，Linux 是 xdg-open。
//! 上层（app）只表达「打开」或「定位」的意图，不拼命令行。

use std::path::Path;

use super::PlatformError;

pub trait ShellBackend: Send + Sync {
    /// 用系统文件管理器打开一个目录（或文件的所在目录）。
    fn open_path(&self, path: &Path) -> Result<(), PlatformError>;

    /// 在文件管理器里选中这个文件。
    fn reveal_path(&self, path: &Path) -> Result<(), PlatformError>;

    /// 用系统默认浏览器打开 URL（上传链接的「打开」按钮）。
    fn open_url(&self, url: &str) -> Result<(), PlatformError>;
}
