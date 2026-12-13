//! 自动更新的网络、校验、解包与安装脚本。只在这里碰 HTTP/文件系统/进程。

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use padada_core::update::{UpdateAsset, UpdateManifest};
use sha2::{Digest, Sha256};

const MAX_BYTES: u64 = 100 * 1024 * 1024;
const ALLOWED_FILES: [&str; 4] = ["padada.exe", "README.txt", "LICENSE.txt", "SHA256.txt"];

fn url_ok(url: &str) -> bool {
    url.starts_with("https://") || (cfg!(test) && url.starts_with("http://127.0.0.1:"))
}

fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(timeout_secs))
        .build()
}

/// 依次尝试 feed，返回第一份成功解析的清单与实际使用的 URL。
pub fn check(urls: &[&str], public_key: &str) -> Result<(UpdateManifest, String), String> {
    let mut last = String::new();
    for url in urls {
        if !url_ok(url) {
            last = "更新源必须是 HTTPS".to_owned();
            continue;
        }
        let result = agent(5)
            .get(url)
            .call()
            .map_err(|e| format!("网络错误：{e}"))
            .and_then(|r| r.into_string().map_err(|e| format!("读取失败：{e}")))
            .and_then(|body| padada_core::update::parse_manifest(&body))
            .and_then(|m| {
                padada_core::update::verify_manifest(&m, public_key)?;
                Ok(m)
            });
        match result {
            Ok(m) => return Ok((m, (*url).to_owned())),
            Err(e) => last = format!("{url}: {e}"),
        }
    }
    Err(if last.is_empty() {
        "没有可用的更新源".into()
    } else {
        last
    })
}

/// 下载到目标文件并校验 SHA256；失败删除半成品。
pub fn download(
    asset: &UpdateAsset,
    dst: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let mut last = String::new();
    for url in &asset.urls {
        if !url_ok(url) {
            last = "下载地址必须是 HTTPS".into();
            continue;
        }
        match download_one(url, dst, cancel, &mut progress) {
            Ok(()) => {
                verify_sha256(dst, &asset.sha256)?;
                return Ok(());
            }
            Err(e) => {
                let _ = std::fs::remove_file(dst);
                last = e;
            }
        }
    }
    Err(if last.is_empty() {
        "没有可用的下载地址".into()
    } else {
        last
    })
}

fn download_one(
    url: &str,
    dst: &Path,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(u64, u64),
) -> Result<(), String> {
    let resp = agent(30)
        .get(url)
        .call()
        .map_err(|e| format!("下载失败：{e}"))?;
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    if total > MAX_BYTES {
        return Err("安装包超过 100MB".into());
    }
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(dst).map_err(|e| format!("创建文件失败：{e}"))?;
    let mut buf = [0u8; 64 * 1024];
    let mut got = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("已取消下载".into());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("读取失败：{e}"))?;
        if n == 0 {
            break;
        }
        got += n as u64;
        if got > MAX_BYTES {
            return Err("安装包超过 100MB".into());
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("写入失败：{e}"))?;
        progress(got, total);
    }
    Ok(())
}

pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("打开安装包失败：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("读取安装包失败：{e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let got = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if !got.eq_ignore_ascii_case(expected) {
        return Err(format!("SHA256 不匹配（期望 {expected}，实际 {got}）"));
    }
    Ok(())
}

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
pub fn launch_install(staging: &Path) -> Result<(), String> {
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
        stage = ps_quote(staging),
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
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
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

    #[test]
    fn sha_mismatch_is_rejected() {
        let base = std::env::temp_dir().join(format!("padada-sha-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let p = base.join("a.bin");
        std::fs::write(&p, b"abc").unwrap();
        assert!(verify_sha256(&p, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
        assert!(verify_sha256(&p, "00").is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    fn serve_once(body: Vec<u8>) -> (u16, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = s.read(&mut buf);
            let head = format!(
                "HTTP/1.1 200 OK
Content-Length: {}
Connection: close

",
                body.len()
            );
            s.write_all(head.as_bytes()).unwrap();
            s.write_all(&body).unwrap();
        });
        (port, handle)
    }

    #[test]
    fn download_and_extract_local_host() {
        let (base, zip_path) = zip_with(&[("padada.exe", b"hello")]);
        let bytes = std::fs::read(&zip_path).unwrap();
        let digest = Sha256::digest(&bytes);
        let sha = digest.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let (port, h) = serve_once(bytes);
        let asset = UpdateAsset {
            urls: vec![format!("http://127.0.0.1:{port}/a.zip")],
            sha256: sha,
            size: 5,
        };
        let dst = base.join("download.zip");
        let cancel = AtomicBool::new(false);
        download(&asset, &dst, &cancel, |_, _| {}).unwrap();
        h.join().unwrap();
        let exe = extract(&dst, &base.join("stage")).unwrap();
        assert_eq!(std::fs::read(exe).unwrap(), b"hello");
        let _ = std::fs::remove_dir_all(&base);
    }
}
