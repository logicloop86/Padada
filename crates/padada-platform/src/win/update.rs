//! Windows 的更新解包与"退出后替换"脚本。
//!
//! 网络/校验在 `portable/update.rs`（与 macOS 共用）；这里只保留 Windows
//! 特有的 zip 白名单解压与 PowerShell 替换脚本，行为与阶段 1 完全一致。

use std::path::{Path, PathBuf};

const ALLOWED_FILES: [&str; 4] = ["padada.exe", "README.txt", "LICENSE.txt", "SHA256.txt"];

fn safe_entry(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['\\', ':', '\0'])
        && !name.starts_with('/')
        && !name.split('/').any(|c| c == ".." || c == ".")
        && ALLOWED_FILES.contains(&name)
}

/// 解压到 staging；只允许白名单顶层文件，拒绝 ../、绝对路径、ADS、额外文件。
pub fn extract(zip_path: &Path, dest: &Path) -> Result<PathBuf, String> {
    if dest.exists() {
        std::fs::remove_dir_all(dest).map_err(|e| format!("清理暂存目录失败：{e}"))?;
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("创建暂存目录失败：{e}"))?;
    let file = std::fs::File::open(zip_path).map_err(|e| format!("打开 ZIP 失败：{e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("ZIP 格式错误：{e}"))?;
    if archive.len() > 4 {
        return Err("安装包文件数超过上限".into());
    }
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("读取 ZIP 条目失败：{e}"))?;
        let name = entry.name().to_owned();
        if !safe_entry(&name) {
            return Err(format!("安装包包含不允许的文件：{name}"));
        }
        if entry.is_dir() {
            continue;
        }
        total = total.saturating_add(entry.size());
        if total > 200 * 1024 * 1024 {
            return Err("安装包解压后超过 200MB".into());
        }
        let out = dest.join(&name);
        let mut f = std::fs::File::create(&out).map_err(|e| format!("写入 {name} 失败：{e}"))?;
        std::io::copy(&mut entry, &mut f).map_err(|e| format!("解压 {name} 失败：{e}"))?;
    }
    let exe = dest.join("padada.exe");
    if !exe.is_file() {
        return Err("安装包缺少 padada.exe".into());
    }
    Ok(exe)
}

fn ps_quote(p: &Path) -> String {
    format!("'{}'", p.display().to_string().replace('\'', "''"))
}

/// 生成并分离启动更新脚本：等当前进程退出 → 备份安装目录 → 覆盖 → 启动新版；
/// 失败恢复备份并启动旧版。脚本放 %TEMP%，不进入安装包。
///
/// `staged` 可以是解压出的 `padada.exe`，也可以是它所在目录（历史入口），
/// 两种写法都落到同一个 staging 目录，行为一致。
pub fn launch_install(staged: &Path) -> Result<(), String> {
    let staging = if staged.is_dir() {
        staged.to_path_buf()
    } else {
        staged
            .parent()
            .ok_or("找不到暂存目录")?
            .to_path_buf()
    };
    let exe = std::env::current_exe().map_err(|e| format!("找不到当前 exe：{e}"))?;
    let app_dir = exe.parent().ok_or("找不到安装目录")?.to_path_buf();
    let probe = app_dir.join(".padada-write-test");
    std::fs::write(&probe, b"x").map_err(|_| "安装目录不可写，请手动下载新版并覆盖".to_string())?;
    let _ = std::fs::remove_file(&probe);
    let temp = std::env::temp_dir().join(format!("padada-update-{}", std::process::id()));
    std::fs::create_dir_all(&temp).map_err(|e| format!("创建临时目录失败：{e}"))?;
    let script = temp.join("apply-update.ps1");
    let backup = temp.join("backup");
    let script_body = format!(
        r#"param([int]$AppPid)
Wait-Process -Id $AppPid -Timeout 30 -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 600
$app = {app}
$stage = {stage}
$backup = {backup}
$files = @('padada.exe','README.txt','LICENSE.txt','SHA256.txt')
try {{
  if (Test-Path $backup) {{ Remove-Item $backup -Recurse -Force }}
  Copy-Item $app $backup -Recurse -Force
  foreach ($f in $files) {{
    $src = Join-Path $stage $f
    if (Test-Path $src) {{ Copy-Item $src (Join-Path $app $f) -Force }}
  }}
  Start-Process (Join-Path $app 'padada.exe')
  Start-Sleep -Seconds 3
  Remove-Item $backup -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item $PSCommandPath -Force -ErrorAction SilentlyContinue
  Remove-Item {temp} -Recurse -Force -ErrorAction SilentlyContinue
  exit 0
}} catch {{
  Copy-Item (Join-Path $backup '*') $app -Recurse -Force -ErrorAction SilentlyContinue
  Start-Process (Join-Path $app 'padada.exe')
  exit 1
}}
"#,
        app = ps_quote(&app_dir),
        stage = ps_quote(&staging),
        backup = ps_quote(&backup),
        temp = ps_quote(&temp),
    );
    std::fs::write(&script, script_body).map_err(|e| format!("写入更新脚本失败：{e}"))?;
    let pid = std::process::id().to_string();
    let mut cmd = std::process::Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-WindowStyle",
        "Hidden",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
    ])
    .arg(&script)
    .args(["-AppPid", &pid]);
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
    cmd.spawn()
        .map_err(|e| format!("启动更新脚本失败：{e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn zip_with(files: &[(&str, &[u8])]) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "padada-update-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let zip_path = base.join("a.zip");
        {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            for (n, data) in files {
                w.start_file(*n, SimpleFileOptions::default()).unwrap();
                w.write_all(data).unwrap();
            }
            w.finish().unwrap();
        }
        (base, zip_path)
    }

    #[test]
    fn zip_whitelist_rejects_traversal_and_extra_files() {
        let (base, zip) = zip_with(&[("padada.exe", b"x")]);
        assert!(extract(&zip, &base.join("out")).is_ok());
        let _ = std::fs::remove_dir_all(&base);

        let (base, zip) = zip_with(&[("../evil.exe", b"x")]);
        assert!(extract(&zip, &base.join("out")).is_err());
        let _ = std::fs::remove_dir_all(&base);

        let (base, zip) = zip_with(&[("padada.exe", b"x"), ("tool.exe", b"x")]);
        assert!(extract(&zip, &base.join("out")).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn ps_quote_handles_spaces_and_apostrophes() {
        let p = Path::new("C:\\Users\\O'Brien\\Program Files\\padada");
        assert_eq!(
            ps_quote(p),
            "'C:\\Users\\O''Brien\\Program Files\\padada'"
        );
    }
}
