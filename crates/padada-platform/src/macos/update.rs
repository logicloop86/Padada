//! macOS 的更新解包与"退出后替换 .app"脚本。
//!
//! 流程：下载（`portable/update.rs`）→ SHA256 → 本文件解压/挂载 → 验签 →
//! 生成 `apply-update.sh` → 退出 → 脚本备份旧 `.app`、替换、失败回滚并重启。
//!
//! 只支持 `.app` 发行版（拖入「应用程序」的那种）。从 DMG 直接运行会被
//! AppTranslocation 变成只读随机路径，必须明确报错而不是静默失败。

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::portable::update::{
    app_bundle_from_exe, is_app_translocated, mac_install_script, MacInstallPlan,
};

/// 解压后的上限。zip 里一个 `.app` 通常 20~50MB，2GB 足够兜底。
const MAX_UNPACKED: u64 = 2 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;

fn suffix(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// 解压/挂载安装包，返回暂存目录里的 `Padada.app`。
pub fn extract(archive: &Path, dest: &Path) -> Result<PathBuf, String> {
    if !archive.is_file() {
        return Err(format!("安装包不存在：{}", archive.display()));
    }
    if dest.exists() {
        std::fs::remove_dir_all(dest).map_err(|e| format!("清理暂存目录失败：{e}"))?;
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("创建暂存目录失败：{e}"))?;

    let app = if suffix(archive) == "dmg" {
        extract_dmg(archive, dest)?
    } else {
        validate_zip(archive)?;
        ditto(archive, dest)?;
        single_app(dest)?
    };
    finish_app(&app)?;
    Ok(app)
}

/// 只允许「一个以 .app 结尾的顶层目录」，拒绝 ../、绝对路径、反斜杠、多顶层。
fn validate_zip(archive: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive).map_err(|e| format!("打开 ZIP 失败：{e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("ZIP 格式错误：{e}"))?;
    if zip.len() > MAX_ENTRIES {
        return Err("安装包文件数超过上限".into());
    }
    let mut root: Option<String> = None;
    let mut total = 0u64;
    for i in 0..zip.len() {
        let entry = zip
            .by_index(i)
            .map_err(|e| format!("读取 ZIP 条目失败：{e}"))?;
        let name = entry.name().to_owned();
        if name.is_empty()
            || name.starts_with('/')
            || name.contains(['\0', '\\'])
            || name.split('/').any(|c| c == ".." || c == ".")
        {
            return Err(format!("安装包包含非法路径：{name}"));
        }
        let first = name.split('/').next().unwrap_or("");
        // 第三方 zip 工具可能附带元数据目录/AppleDouble；它们不参与安装，
        // 但路径本身仍要经过上面的检查。
        if first == "__MACOSX" || first == ".DS_Store" || first.starts_with("._") {
            continue;
        }
        if !first.ends_with(".app") && !first.is_empty() {
            return Err(format!("安装包顶层必须是 .app：{name}"));
        }
        match &root {
            None if !first.is_empty() => root = Some(first.to_owned()),
            Some(r) if r != first => {
                return Err("安装包含多个顶层 .app".into());
            }
            _ => {}
        }
        total = total.saturating_add(entry.size());
        if total > MAX_UNPACKED {
            return Err("安装包解压后超过 2GB".into());
        }
    }
    root.ok_or_else(|| "ZIP 是空的".to_string())?;
    Ok(())
}

/// 挂载 DMG、把其中的 `.app` 拷进暂存目录、再卸载。
fn extract_dmg(archive: &Path, dest: &Path) -> Result<PathBuf, String> {
    let mount = std::env::temp_dir().join(format!(
        "padada-mnt-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&mount).map_err(|e| format!("创建挂载点失败：{e}"))?;
    let attach = Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(&mount)
        .arg(archive)
        .output()
        .map_err(|e| format!("执行 hdiutil 失败：{e}"))?;
    if !attach.status.success() {
        let _ = std::fs::remove_dir_all(&mount);
        return Err(format!(
            "挂载 DMG 失败：{}",
            String::from_utf8_lossy(&attach.stderr).trim()
        ));
    }

    let result = (|| {
        let src = single_app(&mount)?;
        let name = src
            .file_name()
            .ok_or_else(|| "DMG 里的 .app 名称非法".to_string())?;
        let out = dest.join(name);
        ditto(&src, &out)?;
        Ok(out)
    })();

    // 无论成功失败都要卸载；卸载失败最多再强制一次，不能留下挂载点。
    let detach = Command::new("/usr/bin/hdiutil")
        .args(["detach"])
        .arg(&mount)
        .output();
    if !detach.as_ref().is_ok_and(|o| o.status.success()) {
        let _ = Command::new("/usr/bin/hdiutil")
            .args(["detach", "-force"])
            .arg(&mount)
            .output();
    }
    let _ = std::fs::remove_dir_all(&mount);
    result
}

fn single_app(dir: &Path) -> Result<PathBuf, String> {
    let mut apps = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|e| format!("读取{}失败：{e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("读取目录项失败：{e}"))?;
        let path = entry.path();
        if path.is_dir() && suffix(&path) == "app" {
            apps.push(path);
        }
    }
    match apps.len() {
        1 => Ok(apps.remove(0)),
        0 => Err("安装包缺少 Padada.app".into()),
        _ => Err("安装包含多个 .app，拒绝猜测要装哪一个".into()),
    }
}

fn ditto(from: &Path, to: &Path) -> Result<(), String> {
    let out = Command::new("/usr/bin/ditto")
        .arg(from)
        .arg(to)
        .output()
        .map_err(|e| format!("执行 ditto 失败：{e}"))?;
    if !out.status.success() {
        return Err(format!(
            "复制应用失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/// 校验 bundle 结构 + 清 quarantine + 验签。任何一步不过都拒绝安装。
fn finish_app(app: &Path) -> Result<(), String> {
    let exe = app.join("Contents/MacOS/padada");
    let plist = app.join("Contents/Info.plist");
    if !exe.is_file() {
        return Err("安装包缺少 Contents/MacOS/padada".into());
    }
    if !plist.is_file() {
        return Err("安装包缺少 Contents/Info.plist".into());
    }
    // 下载来的包会带 com.apple.quarantine；ad-hoc 签名的 App 被 Gatekeeper
    // 拦下时会提示"已损坏"。更新器只处理自己校验过 SHA256 的包，先清掉标记，
    // 再用 codesign 做真正的完整性校验。清不掉不是致命错误（可能本来就没有）。
    let _ = Command::new("/usr/bin/xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(app)
        .output();
    let verify = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app)
        .output()
        .map_err(|e| format!("执行 codesign 失败：{e}"))?;
    if !verify.status.success() {
        let err = String::from_utf8_lossy(&verify.stderr);
        return Err(format!("安装包签名校验未通过：{}", err.trim()));
    }
    Ok(())
}

fn note_path() -> PathBuf {
    crate::storage::data_dir()
        .join("updates")
        .join("install-failure.txt")
}

/// 读取并清除上次更新失败留下的提示（若脚本回滚了旧版）。
pub fn take_failure_note() -> Option<String> {
    let path = note_path();
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// 生成并分离启动 `apply-update.sh`：等当前进程退出 → 备份 → 替换 → 重启。
pub fn launch_install(staged_app: &Path) -> Result<(), String> {
    if !staged_app.is_dir() || suffix(staged_app) != "app" {
        return Err(format!("暂存目录里没有 .app：{}", staged_app.display()));
    }
    // 解压阶段已经验过一次；退出前再确认一次，避免临时目录被改动。
    finish_app(staged_app)?;

    let exe = std::env::current_exe().map_err(|e| format!("找不到当前可执行文件：{e}"))?;
    let app = app_bundle_from_exe(&exe)?;
    if is_app_translocated(&app) {
        return Err(
            "当前版本是从下载镜像直接运行的（App Translocation），无法自动替换。\
             请先把 Padada 拖进「应用程序」文件夹，再检查更新。"
                .into(),
        );
    }
    let parent = app.parent().ok_or("找不到应用所在目录")?;
    let probe = parent.join(format!(".padada-write-test-{}", std::process::id()));
    std::fs::write(&probe, b"x").map_err(|_| {
        format!(
            "安装目录不可写（{}）。请把 Padada.app 移到有写权限的位置，或手动下载新版覆盖。",
            parent.display()
        )
    })?;
    let _ = std::fs::remove_file(&probe);

    let note = note_path();
    if let Some(dir) = note.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建更新目录失败：{e}"))?;
    }
    // 上次失败的提示如果还没被读走，保留内容但不阻塞本次安装。
    let _ = std::fs::remove_file(&note);

    let temp = std::env::temp_dir().join(format!("padada-update-{}", std::process::id()));
    std::fs::create_dir_all(&temp).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let name = app
        .file_name()
        .ok_or_else(|| "应用名称非法".to_string())?
        .to_owned();
    let script = temp.join("apply-update.sh");
    let plan = MacInstallPlan {
        app,
        pending: staged_app.to_path_buf(),
        backup: temp.join("backup").join(name),
        note,
        log: temp.join("apply-update.log"),
        temp: temp.clone(),
        pid: std::process::id(),
    };
    std::fs::write(&script, mac_install_script(&plan))
        .map_err(|e| format!("写入更新脚本失败：{e}"))?;
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("设置更新脚本权限失败：{e}"))?;
    }

    use std::os::unix::process::CommandExt;
    Command::new("/bin/bash")
        .arg(&script)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // 独立进程组：主进程退出时脚本不会跟着收到组信号。
        .process_group(0)
        .spawn()
        .map_err(|e| format!("启动更新脚本失败：{e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_traversal_is_rejected_before_ditto() {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        let base = std::env::temp_dir().join(format!(
            "padada-mac-zip-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        for (name, expect_ok) in [("Padada.app/Contents/Info.plist", true), ("../evil", false)] {
            let zip_path = base.join("a.zip");
            {
                let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
                w.start_file(name, SimpleFileOptions::default()).unwrap();
                w.write_all(b"x").unwrap();
                w.finish().unwrap();
            }
            assert_eq!(validate_zip(&zip_path).is_ok(), expect_ok, "{name}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
