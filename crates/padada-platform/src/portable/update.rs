//! 自动更新中与平台无关的部分：网络、SHA256、安装脚本的文本生成。
//!
//! Windows 与 macOS 共用这里的 `check` / `download` / `verify_sha256`；
//! 解包与"退出后替换"各平台差异太大，分别放在 `win/update.rs` 与
//! `macos/update.rs`，由 `assembly.rs` 选择。

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use padada_core::update::{UpdateAsset, UpdateManifest};
use sha2::{Digest, Sha256};

pub const MAX_BYTES: u64 = 100 * 1024 * 1024;

/// 当前构建目标（OS, ARCH）。调用方拿它去 `core::update::available_for`，
/// 从而不在 app/ui 层写任何平台判断。
pub fn target_platform() -> (&'static str, &'static str) {
    (std::env::consts::OS, std::env::consts::ARCH)
}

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

// ---------------------------------------------------------------------------
// macOS 安装脚本
// ---------------------------------------------------------------------------

/// 更新失败时写进数据目录、供下次启动读出的提示。
pub const UPDATE_ERR_BACKUP: &str = "更新中止：无法备份旧版本，应用未改动，请手动下载新版。";
pub const UPDATE_ERR_REPLACE: &str = "更新失败：无法写入应用目录，已恢复旧版本。";
pub const UPDATE_ERR_VERIFY: &str = "更新失败：新版本签名校验未通过，已恢复旧版本。";
pub const UPDATE_ERR_LAUNCH: &str = "更新失败：新版本无法启动，已恢复旧版本。";

/// 一次替换的结果，用于把脚本里的三个失败分支写成可测的纯逻辑。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallOutcome {
    /// 新版本已替换并校验通过。
    Replaced,
    /// 备份失败，旧版本原封不动。
    Aborted(&'static str),
    /// 替换或校验失败，已回滚旧版本。
    Restored(&'static str),
}

/// 纯函数：根据「备份 / 替换 / 验签」三个结果判定最终状态。
pub fn classify_install(backup_ok: bool, replace_ok: bool, verify_ok: bool) -> InstallOutcome {
    if !backup_ok {
        InstallOutcome::Aborted(UPDATE_ERR_BACKUP)
    } else if !replace_ok {
        InstallOutcome::Restored(UPDATE_ERR_REPLACE)
    } else if !verify_ok {
        InstallOutcome::Restored(UPDATE_ERR_VERIFY)
    } else {
        InstallOutcome::Replaced
    }
}

/// POSIX 单引号转义：空格、括号、`$`、反引号、双引号都原样保留；
/// 单引号本身用 `'\''` 拼接，保证任意路径都能安全嵌入 shell 脚本。
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r#"'\''"#))
}

/// 从 `.../Padada.app/Contents/MacOS/padada` 反推 `.app` 路径。
///
/// 开发构建（`target/release/padada`）没有 `.app` 外壳，必须明确拒绝：
/// 自动替换只对分发版有意义，不能去覆盖 cargo 的产物。
pub fn app_bundle_from_exe(exe: &Path) -> Result<PathBuf, String> {
    exe.ancestors()
        .find(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("app"))
        })
        .map(Path::to_path_buf)
        .ok_or_else(|| "当前不是 .app 发行版，无法自动更新；请手动下载新版。".to_string())
}

/// 从下载目录直接运行的 App 会被 macOS 放进 AppTranslocation，只读且路径随机。
/// 这种状态下替换必然失败，必须提前给出可操作的提示。
pub fn is_app_translocated(app: &Path) -> bool {
    app.to_string_lossy().contains("/AppTranslocation/")
}

/// macOS 替换脚本的全部输入。脚本在旧进程退出后运行，失败时回滚。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacInstallPlan {
    /// 正在运行的 `.app`（要被替换的目标）。
    pub app: PathBuf,
    /// 已解压并验签的新 `.app`（位于临时目录）。
    pub pending: PathBuf,
    /// 旧版本备份目录（临时目录内）。
    pub backup: PathBuf,
    /// 失败提示文件（数据目录内，下次启动读取后删除）。
    pub note: PathBuf,
    /// 脚本日志。
    pub log: PathBuf,
    /// 临时目录，成功后整目录删除。
    pub temp: PathBuf,
    /// 当前进程 pid，脚本先等它退出。
    pub pid: u32,
}

/// 生成 `apply-update.sh` 的正文。
///
/// 路径全部按 POSIX 单引号嵌入，因此 `/Applications/Padada App.app`
/// 这类含空格路径不会把命令拆开。脚本只认自己生成时的路径，不接受外部参数。
pub fn mac_install_script(plan: &MacInstallPlan) -> String {
    let q = |p: &Path| sh_quote(&p.display().to_string());
    format!(
        r#"#!/bin/bash
# Padada 自动更新脚本（由 padada 生成，运行结束时自删）
set -u
APP={app}
PENDING={pending}
BACKUP={backup}
NOTE={note}
LOG={log}
TEMP={temp}
STAGE_DIR="$(dirname "$PENDING")"
# 暂存目录形如 <version>/staging；连空掉的 <version> 一起清理。
STAGE_ROOT="$(dirname "$STAGE_DIR")"
PID={pid}
exec >>"$LOG" 2>&1
echo "[$(date '+%F %T')] update start pid=$PID"
i=0
while kill -0 "$PID" 2>/dev/null && [ "$i" -lt 600 ]; do
  i=$((i + 1))
  sleep 0.1
done
sleep 0.4

# 1) 备份旧 .app。失败则原封不动中止。
rm -rf "$BACKUP"
if ! mkdir -p "$(dirname "$BACKUP")" || ! ditto "$APP" "$BACKUP"; then
  printf '%s\n' {err_backup} > "$NOTE"
  rm -rf "$BACKUP" "$STAGE_DIR"
  exit 10
fi

# 2) 替换。任何一步失败都恢复备份并重启旧版。
if ! rm -rf "$APP" || ! ditto "$PENDING" "$APP"; then
  rm -rf "$APP"
  ditto "$BACKUP" "$APP" 2>/dev/null || true
  printf '%s\n' {err_replace} > "$NOTE"
  rm -rf "$STAGE_DIR" "$STAGE_ROOT"
  open -n "$APP" 2>/dev/null || true
  exit 11
fi

# 3) 下载包可能带 quarantine（ad-hoc 签名），清掉后再验签。
xattr -dr com.apple.quarantine "$APP" >/dev/null 2>&1 || true
if ! codesign --verify --deep --strict "$APP" >/dev/null 2>&1; then
  rm -rf "$APP"
  ditto "$BACKUP" "$APP" 2>/dev/null || true
  printf '%s\n' {err_verify} > "$NOTE"
  rm -rf "$STAGE_DIR" "$STAGE_ROOT"
  open -n "$APP" 2>/dev/null || true
  exit 12
fi

# 4) 先确认新版能启动，再删备份；启动失败同样回滚。
if ! open -n "$APP" 2>/dev/null; then
  rm -rf "$APP"
  ditto "$BACKUP" "$APP" 2>/dev/null || true
  printf '%s\n' {err_launch} > "$NOTE"
  rm -rf "$STAGE_DIR" "$STAGE_ROOT"
  open -n "$APP" 2>/dev/null || true
  exit 13
fi
rm -rf "$BACKUP" "$STAGE_DIR"
rm -f "$NOTE"
rm -rf "$TEMP"
exit 0
"#,
        app = q(&plan.app),
        pending = q(&plan.pending),
        backup = q(&plan.backup),
        note = q(&plan.note),
        log = q(&plan.log),
        temp = q(&plan.temp),
        pid = plan.pid,
        err_backup = sh_quote(UPDATE_ERR_BACKUP),
        err_replace = sh_quote(UPDATE_ERR_REPLACE),
        err_verify = sh_quote(UPDATE_ERR_VERIFY),
        err_launch = sh_quote(UPDATE_ERR_LAUNCH),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(app: &str) -> MacInstallPlan {
        MacInstallPlan {
            app: PathBuf::from(app),
            pending: PathBuf::from("/tmp/padada update/Padada.app"),
            backup: PathBuf::from("/tmp/padada update/backup/Padada.app"),
            note: PathBuf::from("/Users/O'Brien/Library/padada/updates/install-failure.txt"),
            log: PathBuf::from("/tmp/padada update/apply-update.log"),
            temp: PathBuf::from("/tmp/padada update"),
            pid: 4321,
        }
    }

    #[test]
    fn sh_quote_handles_spaces_quotes_and_shell_metacharacters() {
        assert_eq!(sh_quote("/Applications/Padada App.app"), "'/Applications/Padada App.app'");
        assert_eq!(sh_quote("a'b"), r#"'a'\''b'"#);
        assert_eq!(sh_quote("$HOME `whoami` \"x\""), "'$HOME `whoami` \"x\"'");
        assert_eq!(sh_quote(""), "''");
    }

    #[test]
    fn install_script_quotes_every_path_with_spaces() {
        let s = mac_install_script(&plan("/Applications/Padada App.app"));
        assert!(s.contains("APP='/Applications/Padada App.app'"), "{s}");
        assert!(s.contains("PENDING='/tmp/padada update/Padada.app'"), "{s}");
        assert!(s.contains("BACKUP='/tmp/padada update/backup/Padada.app'"), "{s}");
        assert!(s.contains("TEMP='/tmp/padada update'"), "{s}");
        // 单引号路径必须被安全拼接，不能提前闭合。
        assert!(s.contains(r#"NOTE='/Users/O'\''Brien/Library/padada/updates/install-failure.txt'"#), "{s}");
        // 变量引用一律加双引号，避免空格拆词。
        for needle in [
            "ditto \"$APP\" \"$BACKUP\"",
            "ditto \"$PENDING\" \"$APP\"",
            "open -n \"$APP\"",
            "kill -0 \"$PID\"",
        ] {
            assert!(s.contains(needle), "missing {needle}\n{s}");
        }
        // 失败必须写 note 并重启旧版，不许静默退出。
        assert!(s.contains(UPDATE_ERR_BACKUP));
        assert!(s.contains(UPDATE_ERR_REPLACE));
        assert!(s.contains(UPDATE_ERR_VERIFY));
        assert!(s.contains(UPDATE_ERR_LAUNCH));
        assert!(s.contains("codesign --verify --deep --strict"));
        assert!(s.contains("xattr -dr com.apple.quarantine"));
        // 暂存目录与版本目录在成功/失败后都要清理，避免临时文件堆积。
        assert!(s.contains(r#"STAGE_ROOT="$(dirname "$STAGE_DIR")""#), "{s}");
        assert!(s.contains(r#"rm -rf "$STAGE_DIR" "$STAGE_ROOT""#), "{s}");
    }

    #[test]
    fn rollback_logic_is_exhaustive() {
        assert_eq!(classify_install(false, true, true), InstallOutcome::Aborted(UPDATE_ERR_BACKUP));
        assert_eq!(classify_install(true, false, true), InstallOutcome::Restored(UPDATE_ERR_REPLACE));
        assert_eq!(classify_install(true, true, false), InstallOutcome::Restored(UPDATE_ERR_VERIFY));
        assert_eq!(classify_install(true, true, true), InstallOutcome::Replaced);
        // 备份成功但后续全失败：仍然是恢复旧版，而不是"已安装"。
        assert!(matches!(
            classify_install(true, false, false),
            InstallOutcome::Restored(_)
        ));
    }

    /// 用真实临时目录模拟脚本的「备份 → 替换 → 验签失败回滚」。
    /// 与 `apply-update.sh` 的步骤一一对应，只是用 Rust 便于断言。
    fn swap_with_rollback(src: &Path, dst: &Path, backup: &Path, verify: bool) -> InstallOutcome {
        use std::fs;
        let backup_ok = fs::rename(dst, backup).is_ok();
        let replace_ok = backup_ok && fs::rename(src, dst).is_ok();
        let verify_ok = replace_ok && verify;
        let outcome = classify_install(backup_ok, replace_ok, verify_ok);
        match outcome {
            InstallOutcome::Aborted(_) => {}
            InstallOutcome::Restored(_) => {
                let _ = fs::remove_dir_all(dst);
                let _ = fs::rename(backup, dst);
            }
            InstallOutcome::Replaced => {
                let _ = fs::remove_dir_all(backup);
            }
        }
        outcome
    }

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "padada-swap-{}-{}-{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn make_app(path: &Path, marker: &str) {
        std::fs::create_dir_all(path.join("Contents/MacOS")).unwrap();
        std::fs::write(path.join("Contents/MacOS/marker"), marker).unwrap();
    }

    #[test]
    fn replace_failure_restores_old_bundle_even_with_spaces() {
        let base = tmp("rollback");
        let old = base.join("Padada App.app");
        let new = base.join("staging/Padada App.app");
        let backup = base.join("backup/Padada App.app");
        std::fs::create_dir_all(backup.parent().unwrap()).unwrap();
        make_app(&old, "old");
        make_app(&new, "new");

        // 验签失败：旧版必须回来。
        let outcome = swap_with_rollback(&new, &old, &backup, false);
        assert_eq!(outcome, InstallOutcome::Restored(UPDATE_ERR_VERIFY));
        assert_eq!(std::fs::read_to_string(old.join("Contents/MacOS/marker")).unwrap(), "old");
        assert!(!backup.exists());

        // 成功后是新版，备份删除。
        make_app(&new, "new");
        let outcome = swap_with_rollback(&new, &old, &backup, true);
        assert_eq!(outcome, InstallOutcome::Replaced);
        assert_eq!(std::fs::read_to_string(old.join("Contents/MacOS/marker")).unwrap(), "new");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn target_platform_reports_supported_values() {
        let (os, arch) = target_platform();
        assert!(!os.is_empty() && !arch.is_empty());
        // Windows / macOS 必须能对上一个 asset 键；Linux 允许为空（未支持）。
        if os == "windows" || os == "macos" {
            let keys = padada_core::update::asset_keys(os, arch);
            assert!(!keys.is_empty(), "{os}/{arch}");
        }
    }

    #[test]
    fn app_bundle_is_found_from_exe_with_spaces() {
        let exe = Path::new("/Applications/Padada App.app/Contents/MacOS/padada");
        let app = app_bundle_from_exe(exe).unwrap();
        assert_eq!(app, Path::new("/Applications/Padada App.app"));
        assert!(!is_app_translocated(&app));
        assert!(app_bundle_from_exe(Path::new("/tmp/target/release/padada")).is_err());
        assert!(is_app_translocated(Path::new(
            "/private/var/folders/x/AppTranslocation/ABC-123/d/Padada.app"
        )));
    }
}
