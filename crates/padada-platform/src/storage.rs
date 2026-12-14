//! 本地存储：设置与历史记录。
//!
//! 目录布局（由平台层决定根目录，见 `PathsBackend`）：
//! ```text
//! settings.json
//! history/index.json
//! history/<id>.png
//! history/<id>.thumb.png
//! ```
//!
//! 本模块是**通用逻辑**：读写 JSON、裁剪历史、生成缩略图，全平台行为一致。
//! 唯一属于平台差异的「目录在哪」，通过 `crate::data_dir()` / `crate::save_dir()`
//! 交给装配点解析，因此这里不需要任何 `#[cfg]`，也不需要各平台各写一份。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use image::RgbaImage;
use padada_core::history::{HistoryEntry, HistoryKind};
use padada_core::update::ReadyUpdate;
use padada_core::Settings;

/// 自定义数据目录的 pointer 文件名。
///
/// 它**只放在默认数据目录**（`PathsBackend::data_dir`）里，内容是新目录的绝对路径。
/// 这样数据目录的解析不依赖设置文件本身（设置就在数据目录里，不能自指），
/// 便携版/解压即用版本也能用同一个机制。空文件或读不到时回落到默认目录。
pub const DATA_DIR_POINTER: &str = "data-dir.txt";

/// 应用数据目录（根目录由平台层提供，可能被 pointer 文件覆盖）。
pub fn data_dir() -> PathBuf {
    crate::data_dir()
}

/// 默认数据目录（平台约定，不含 pointer 覆盖）。pointer 文件落在这里；
/// 单实例锁/设置/历史则跟随解析后的 [`data_dir`]。
pub fn default_data_dir() -> PathBuf {
    crate::default_data_dir()
}

/// 解析数据目录：pointer 文件合法就返回它指向的目录，否则返回默认目录。
///
/// 指针值按 `trim()` 处理并去掉 UTF-8 BOM；相对路径以默认目录为基准。
/// 这里只做解析，不检查目标是否存在——目标盘暂时未挂载时也保留用户的选择，
/// 由后续写盘失败走错误分支，而不是悄悄切回默认目录。
pub fn resolve_data_dir(default: &Path) -> PathBuf {
    read_data_dir_pointer(default).unwrap_or_else(|| default.to_path_buf())
}

/// 读取 pointer 文件；没有、为空或不可读时返回 `None`。
pub fn read_data_dir_pointer(default: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(default.join(DATA_DIR_POINTER)).ok()?;
    let text = text.trim().trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return None;
    }
    let path = PathBuf::from(text);
    let path = if path.is_absolute() {
        path
    } else {
        default.join(path)
    };
    Some(clean_path(&path))
}

/// 更改数据目录：把当前数据安全复制到目标目录，成功后写 pointer；**需要重启生效**。
///
/// 规则：
/// - 只复制 `settings.json`、`theme.json` 与 `history/`，目标已有的同名文件一律不覆盖；
/// - 任何一步失败都回滚本次新建的文件，pointer 不写，当前目录与原始数据不变；
/// - 目标等于默认目录时删除 pointer（切回默认）；
/// - 目标不能在当前数据目录内部，也不能是当前目录的父目录（避免递归复制）。
pub fn change_data_dir(target: &Path) -> Result<PathBuf> {
    let default = default_data_dir();
    let current = data_dir();
    let target = absolute_path(target, &current);
    migrate_data_dir(&default, &current, &target)
}

/// `change_data_dir` 的纯函数实现（测试注入临时目录，不碰真实用户数据）。
pub fn migrate_data_dir(default: &Path, current: &Path, target: &Path) -> Result<PathBuf> {
    let current_abs = absolute_path(current, default);
    let target_abs = absolute_path(target, &current_abs);
    if same_path(&target_abs, &current_abs) {
        return Ok(current_abs);
    }
    if target_abs.starts_with(&current_abs) || current_abs.starts_with(&target_abs) {
        bail!("新数据目录不能位于当前数据目录内部，也不能是它的上级目录");
    }

    let target_existed = target_abs.exists();
    std::fs::create_dir_all(&target_abs)
        .with_context(|| format!("无法创建数据目录：{}", target_abs.display()))?;
    // 先探测可写：目录存在但只读时，会在复制到一半才失败。
    let probe = target_abs.join(".padada-write-test");
    std::fs::write(&probe, b"padada")
        .with_context(|| format!("数据目录不可写：{}", target_abs.display()))?;
    let _ = std::fs::remove_file(&probe);

    let mut copied = Vec::new();
    let mut created_dirs = Vec::new();
    let copy_result = copy_data_into(&current_abs, &target_abs, &mut copied, &mut created_dirs);
    if let Err(e) = copy_result {
        rollback(&copied, &created_dirs, target_existed, &target_abs);
        return Err(e);
    }

    let pointer_result = if same_path(&target_abs, &absolute_path(default, default)) {
        remove_data_dir_pointer(default)
    } else {
        write_data_dir_pointer(default, &target_abs)
    };
    if let Err(e) = pointer_result {
        rollback(&copied, &created_dirs, target_existed, &target_abs);
        return Err(e);
    }
    Ok(clean_path(&target_abs))
}

/// 写 pointer（先写临时文件再替换，避免半截文件造成启动时落回错误目录）。
fn write_data_dir_pointer(default: &Path, target: &Path) -> Result<()> {
    std::fs::create_dir_all(default)
        .with_context(|| format!("无法创建默认数据目录：{}", default.display()))?;
    let path = default.join(DATA_DIR_POINTER);
    let tmp = default.join(format!("{DATA_DIR_POINTER}.tmp"));
    // 不把 Windows 的 `\\?\` 扩展前缀写进配置：它只服务超长路径 API，
    // 显示给用户时是噪声，也会让“默认目录/自定义目录”的字符串比较对不上。
    let text = clean_path(target).to_string_lossy().into_owned();
    std::fs::write(&tmp, text.as_bytes())
        .with_context(|| format!("无法写入数据目录配置：{}", tmp.display()))?;
    // 失败时恢复旧 pointer：否则“替换 pointer 失败”会把用户原来的自定义目录配置丢掉，
    // 下次启动静默退回默认目录。
    let previous = std::fs::read(&path).ok();
    if path.exists() {
        if let Err(e) = std::fs::remove_file(&path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e)
                .with_context(|| format!("无法替换数据目录配置：{}", path.display()));
        }
    }
    if let Err(e) = std::fs::rename(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        if let Some(old) = previous {
            let _ = std::fs::write(&path, old);
        }
        return Err(e)
            .with_context(|| format!("无法保存数据目录配置：{}", path.display()));
    }
    Ok(())
}

fn remove_data_dir_pointer(default: &Path) -> Result<()> {
    let path = default.join(DATA_DIR_POINTER);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("无法删除数据目录配置：{}", path.display())),
    }
}

/// 复制数据目录里属于用户的内容；目标已有同名文件时一律跳过。
fn copy_data_into(
    current: &Path,
    target: &Path,
    copied: &mut Vec<PathBuf>,
    created_dirs: &mut Vec<PathBuf>,
) -> Result<()> {
    for name in ["settings.json", "theme.json"] {
        let src = current.join(name);
        if src.is_file() {
            copy_file_if_missing(&src, &target.join(name), copied)?;
        }
    }
    let src_history = current.join("history");
    if src_history.is_dir() {
        let dst_history = target.join("history");
        if !dst_history.exists() {
            std::fs::create_dir_all(&dst_history)
                .with_context(|| format!("无法创建历史目录：{}", dst_history.display()))?;
            created_dirs.push(dst_history.clone());
        }
        copy_dir_if_missing(&src_history, &dst_history, copied, created_dirs)?;
    }
    Ok(())
}

fn copy_dir_if_missing(
    src: &Path,
    dst: &Path,
    copied: &mut Vec<PathBuf>,
    created_dirs: &mut Vec<PathBuf>,
) -> Result<()> {
    for entry in std::fs::read_dir(src)
        .with_context(|| format!("无法读取目录：{}", src.display()))?
    {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            if !to.exists() {
                std::fs::create_dir_all(&to)
                    .with_context(|| format!("无法创建目录：{}", to.display()))?;
                created_dirs.push(to.clone());
            }
            copy_dir_if_missing(&from, &to, copied, created_dirs)?;
        } else if from.is_file() {
            copy_file_if_missing(&from, &to, copied)?;
        }
    }
    Ok(())
}

fn copy_file_if_missing(src: &Path, dst: &Path, copied: &mut Vec<PathBuf>) -> Result<()> {
    if dst.exists() {
        return Ok(());
    }
    std::fs::copy(src, dst)
        .with_context(|| format!("无法复制 {} → {}", src.display(), dst.display()))?;
    copied.push(dst.to_path_buf());
    Ok(())
}

/// 回滚本次新建的文件与目录；目标里原本就有的内容一律不动。
fn rollback(copied: &[PathBuf], created_dirs: &[PathBuf], target_existed: bool, target: &Path) {
    for path in copied {
        let _ = std::fs::remove_file(path);
    }
    for dir in created_dirs.iter().rev() {
        let _ = std::fs::remove_dir(dir); // 只删空目录，非空时失败即保留
    }
    if !target_existed {
        let _ = std::fs::remove_dir(target);
    }
}

/// 相对路径以基准目录为父；已存在时尽量 canonicalize，便于做父子关系判断。
fn absolute_path(path: &Path, base: &Path) -> PathBuf {
    let raw = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    if let Ok(p) = raw.canonicalize() {
        return p;
    }
    match (raw.parent(), raw.file_name()) {
        (Some(parent), Some(name)) if parent.exists() => match parent.canonicalize() {
            Ok(p) => p.join(name),
            Err(_) => raw,
        },
        _ => raw,
    }
}

/// 去掉 Windows canonicalize 附带的 `\\?\` / `\\?\UNC\` 前缀（其它平台原样返回）。
///
/// 内部比较仍用 canonicalize 后的路径；只有写 pointer、返回给界面/文档的路径
/// 需要人可读的形式。
fn clean_path(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path.to_path_buf()
}

/// 路径比较：canonicalize 之后仍逐字比较；Windows 大小写不敏感，
/// 先按小写字符串比较一次，避免 `D:\Data` 与 `d:\data` 被当成两个目录。
fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

pub fn history_dir() -> PathBuf {
    data_dir().join("history")
}

// ---------- 自动更新标记 / 错误日志 ----------

fn updates_dir() -> PathBuf {
    data_dir().join("updates")
}

fn ready_update_path() -> PathBuf {
    updates_dir().join("ready.json")
}

fn update_error_path() -> PathBuf {
    updates_dir().join("update-error.log")
}

/// 退出替换脚本失败时留下的提示文件（Windows PowerShell / macOS bash 共用）。
pub fn install_failure_note_path() -> PathBuf {
    updates_dir().join("install-failure.txt")
}

/// 上次已下载并校验完成、等待安装的更新（跨进程重启恢复）。
pub fn load_ready_update() -> Option<ReadyUpdate> {
    let text = std::fs::read_to_string(ready_update_path()).ok()?;
    serde_json::from_str(&text).ok()
}

/// 记下「更新已就绪」。写失败不是致命错误：进程内仍会安装，只是重启后要重新下载。
pub fn save_ready_update(ready: &ReadyUpdate) {
    ensure(&updates_dir());
    if let Ok(text) = serde_json::to_string_pretty(ready) {
        let _ = std::fs::write(ready_update_path(), text);
    }
}

pub fn clear_ready_update() {
    let _ = std::fs::remove_file(ready_update_path());
}

/// 最近一次更新失败原因（关于页错误日志 + 下次启动仍可见）。
pub fn load_update_error() -> Option<String> {
    let text = std::fs::read_to_string(update_error_path()).ok()?;
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

pub fn save_update_error(msg: &str) {
    ensure(&updates_dir());
    let _ = std::fs::write(update_error_path(), msg);
}

pub fn clear_update_error() {
    let _ = std::fs::remove_file(update_error_path());
}

fn ensure(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
}

// ---------- 设置 ----------

/// 这次读出来的设置能不能写回去。
///
/// 文件坏到修不了时是 false：不能用出厂默认覆盖用户原来的配置。
static PERSIST_LOADED: AtomicBool = AtomicBool::new(true);

pub fn load_settings() -> Settings {
    let path = data_dir().join("settings.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        // 没有文件：写出厂默认是对的。
        PERSIST_LOADED.store(true, Ordering::Release);
        return Settings::default();
    };
    if let Some(settings) = parse_settings(&text) {
        PERSIST_LOADED.store(true, Ordering::Release);
        return settings;
    }
    // 图床日志行丢了收尾引号时，换行会被当成字符串里的控制字符，整份设置作废，
    // 菜单栏图标之类的开关会全部回到出厂值。先把引号补回去再解析。
    if let Some(settings) = parse_settings(&repair_unclosed_strings(&text)) {
        PERSIST_LOADED.store(true, Ordering::Release);
        return settings;
    }
    PERSIST_LOADED.store(false, Ordering::Release);
    Settings::default()
}

/// 启动时那次回写能不能做。文件修不好时返回 false。
pub fn persist_loaded_settings() -> bool {
    PERSIST_LOADED.load(Ordering::Acquire)
}

fn parse_settings(text: &str) -> Option<Settings> {
    let mut settings = serde_json::from_str::<Settings>(text).ok()?;
    settings.clamp();
    Some(settings)
}

/// 一行 JSON 字符串少了收尾引号、又以逗号结尾时，把引号补在逗号前面。
fn repair_unclosed_strings(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for line in text.split_inclusive('\n') {
        let body_len = line.trim_end_matches(['\r', '\n']).len();
        let (body, nl) = line.split_at(body_len);
        let trimmed = body.trim_start();
        if trimmed.starts_with('"') && body.ends_with(',') && unescaped_quotes(body) % 2 == 1 {
            out.push_str(&body[..body.len() - 1]);
            out.push('"');
            out.push(',');
            out.push_str(nl);
        } else {
            out.push_str(line);
        }
    }
    out
}

fn unescaped_quotes(line: &str) -> usize {
    let bytes = line.as_bytes();
    let mut n = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'"' {
            n += 1;
        }
        i += 1;
    }
    n
}

pub fn save_settings(settings: &Settings) -> Result<()> {
    ensure(&data_dir());
    let path = data_dir().join("settings.json");
    std::fs::write(path, serde_json::to_string_pretty(settings)?)?;
    Ok(())
}

// ---------- 历史 ----------

pub fn image_path(entry: &HistoryEntry) -> PathBuf {
    history_dir().join(&entry.image)
}

pub fn thumb_path(entry: &HistoryEntry) -> PathBuf {
    history_dir().join(&entry.thumb)
}

fn index_path() -> PathBuf {
    history_dir().join("index.json")
}

pub fn list_history() -> Vec<HistoryEntry> {
    let Ok(text) = std::fs::read_to_string(index_path()) else {
        return Vec::new();
    };
    let mut list: Vec<HistoryEntry> = serde_json::from_str(&text).unwrap_or_default();
    list.sort_by(|a, b| {
        b.used_at
            .max(b.created_at)
            .cmp(&a.used_at.max(a.created_at))
            .then_with(|| b.created_at.cmp(&a.created_at))
    });
    list
}

fn write_index(list: &[HistoryEntry]) -> Result<()> {
    ensure(&history_dir());
    std::fs::write(index_path(), serde_json::to_string_pretty(list)?)?;
    Ok(())
}

/// 新增一条历史，并按图片历史上限（10–200）裁剪旧条目。
pub fn push_history(img: &RgbaImage, limit: usize) -> Result<HistoryEntry> {
    push_history_with_limit(img, limit.clamp(10, 200))
}

/// 新增一条历史，按调用方给的上限裁剪（文本历史允许到 800）。
pub fn push_history_with_limit(img: &RgbaImage, limit: usize) -> Result<HistoryEntry> {
    push_history_kind(img, limit, HistoryKind::Screenshot)
}

/// 新增一条历史并指定来源类型。
pub fn push_history_kind(img: &RgbaImage, limit: usize, kind: HistoryKind) -> Result<HistoryEntry> {
    push_history_kind_text(img, limit, kind, None)
}

pub fn push_history_kind_text(
    img: &RgbaImage,
    limit: usize,
    kind: HistoryKind,
    text: Option<&str>,
) -> Result<HistoryEntry> {
    ensure(&history_dir());
    let created_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // 同一秒内多次截图时避免同名覆盖
    let mut id = format!("{created_at}");
    let mut suffix = 1;
    while history_dir().join(format!("{id}.png")).exists() {
        id = format!("{created_at}-{suffix}");
        suffix += 1;
    }
    let image_name = format!("{id}.png");
    let thumb_name = format!("{id}.thumb.png");

    img.save_with_format(history_dir().join(&image_name), image::ImageFormat::Png)?;

    let thumb_w = 360u32.min(img.width().max(1));
    let scale = thumb_w as f32 / img.width().max(1) as f32;
    let thumb_h = ((img.height() as f32 * scale).round() as u32).max(1);
    let thumb =
        image::imageops::resize(img, thumb_w, thumb_h, image::imageops::FilterType::Triangle);
    thumb.save_with_format(history_dir().join(&thumb_name), image::ImageFormat::Png)?;

    let entry = HistoryEntry {
        id,
        created_at,
        width: img.width(),
        height: img.height(),
        image: image_name,
        thumb: thumb_name,
        starred: false,
        used_at: created_at,
        kind,
        path: None,
        text: text.map(str::to_owned),
        link: None,
    };

    let mut list = list_history();
    list.insert(0, entry.clone());
    let limit = limit.clamp(1, 800);
    // 收藏条目不参与自动淘汰；只有全部都是收藏时才允许超出上限。
    while list.len() > limit {
        let Some(pos) = list.iter().rposition(|e| !e.starred) else {
            break;
        };
        let dropped = list.remove(pos);
        let _ = std::fs::remove_file(image_path(&dropped));
        let _ = std::fs::remove_file(thumb_path(&dropped));
    }
    write_index(&list)?;
    Ok(entry)
}

pub fn load_history_image(entry: &HistoryEntry) -> Option<RgbaImage> {
    image::open(image_path(entry)).ok().map(|i| i.to_rgba8())
}

/// 新增一条文件引用历史；同一路径已存在时只提序，不重复记录。
pub fn push_file_history(path: &std::path::Path, limit: usize) -> Result<HistoryEntry> {
    let path_str = path.to_string_lossy().to_string();
    let mut list = list_history();
    if let Some(pos) = list
        .iter()
        .position(|e| e.kind == HistoryKind::File && e.path.as_deref() == Some(path_str.as_str()))
    {
        let mut entry = list.remove(pos);
        entry.used_at = now_secs();
        list.insert(0, entry.clone());
        let _ = write_index(&list);
        return Ok(entry);
    }
    let created_at = now_secs();
    let entry = HistoryEntry {
        id: format!("file-{created_at}-{}", list.len()),
        created_at,
        width: 0,
        height: 0,
        image: String::new(),
        thumb: String::new(),
        starred: false,
        used_at: created_at,
        kind: HistoryKind::File,
        path: Some(path_str),
        text: None,
        link: None,
    };
    list.insert(0, entry.clone());
    while list.len() > limit.clamp(1, 800) {
        let Some(pos) = list.iter().rposition(|e| !e.starred) else {
            break;
        };
        let dropped = list.remove(pos);
        if !dropped.image.is_empty() {
            let _ = std::fs::remove_file(image_path(&dropped));
        }
        if !dropped.thumb.is_empty() {
            let _ = std::fs::remove_file(thumb_path(&dropped));
        }
    }
    write_index(&list)?;
    Ok(entry)
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 复制/使用后把条目提到最前，返回更新后的条目。
pub fn promote_history(id: &str) -> Option<HistoryEntry> {
    let mut list = list_history();
    let pos = list.iter().position(|e| e.id == id)?;
    let mut entry = list.remove(pos);
    entry.used_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(entry.created_at);
    list.insert(0, entry.clone());
    write_index(&list).ok()?;
    Some(entry)
}

/// 切换收藏状态，返回新状态；条目不存在返回 None。
pub fn toggle_history_star(id: &str) -> Option<bool> {
    let mut list = list_history();
    let entry = list.iter_mut().find(|e| e.id == id)?;
    entry.starred = !entry.starred;
    let value = entry.starred;
    let _ = write_index(&list);
    Some(value)
}

/// 写入/清除某条历史的上传链接，返回更新后的条目（不改变排序）。
///
/// 只动 `index.json` 里的 `link` 字段：图片、缩略图、其它历史字段都不碰。
/// 因此「删除链接记录」不会丢本地历史，上传失败也不会影响任何本地文件。
pub fn set_history_link(id: &str, link: Option<String>) -> Option<HistoryEntry> {
    let mut list = list_history();
    let entry = list.iter_mut().find(|e| e.id == id)?;
    entry.link = link;
    let updated = entry.clone();
    write_index(&list).ok()?;
    Some(updated)
}

/// 删除单条历史（图片 + 缩略图 + 索引）。
pub fn delete_history(entry: &HistoryEntry) {
    if !entry.image.is_empty() {
        let _ = std::fs::remove_file(image_path(entry));
    }
    if !entry.thumb.is_empty() {
        let _ = std::fs::remove_file(thumb_path(entry));
    }
    let mut list = list_history();
    list.retain(|e| e.id != entry.id);
    let _ = write_index(&list);
}

pub fn clear_history() {
    for e in list_history() {
        let _ = std::fs::remove_file(image_path(&e));
        let _ = std::fs::remove_file(thumb_path(&e));
    }
    let _ = write_index(&[]);
}

/// 默认截图保存目录（由平台层提供）。
///
/// Windows 与 macOS 都是 `~/Documents/screenshots`。
pub fn default_save_dir() -> PathBuf {
    crate::save_dir()
}

/// 老版本目录 → 新目录的一次性迁移。
///
/// 改名（ccWin → padada）不能把用户已有的配置与历史丢掉：新目录还不存在时，
/// 把老目录整体搬过去；新目录已存在就什么都不做（说明已经是新版本在用）。
/// 放在平台层而不是各 OS 里，是因为两个系统都要做同一件事。
pub fn adopt_legacy_dir(legacy: &std::path::Path, current: &std::path::Path) {
    if current.exists() || !legacy.exists() {
        return;
    }
    if let Some(parent) = current.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // 同盘 rename 是原子的；跨盘/权限失败时退化成"下次再说"，不影响启动。
    let _ = std::fs::rename(legacy, current);
}

#[cfg(test)]
mod tests {
    use super::{
        migrate_data_dir, read_data_dir_pointer, repair_unclosed_strings, resolve_data_dir,
        DATA_DIR_POINTER,
    };
    use std::path::Path;

    fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("建目录");
        }
        std::fs::write(path, text).expect("写文件");
    }

    #[test]
    fn pointer_resolution_handles_absolute_relative_and_missing() {
        let tmp = tempfile::tempdir().expect("临时目录");
        let default = tmp.path().join("default");
        std::fs::create_dir_all(&default).expect("建默认目录");

        // 没有 pointer：回落默认目录。
        assert_eq!(resolve_data_dir(&default), default);

        // 空 pointer：仍回落默认目录。
        write(&default.join(DATA_DIR_POINTER), "  \n");
        assert_eq!(resolve_data_dir(&default), default);

        // 相对路径以默认目录为基准。
        write(&default.join(DATA_DIR_POINTER), "custom\n");
        assert_eq!(resolve_data_dir(&default), default.join("custom"));
        assert_eq!(
            read_data_dir_pointer(&default),
            Some(default.join("custom"))
        );

        // 绝对路径原样返回；BOM 与首尾空白被清掉。
        let target = tmp.path().join("elsewhere");
        write(
            &default.join(DATA_DIR_POINTER),
            &format!("\u{feff}  {}  \r\n", target.display()),
        );
        assert_eq!(resolve_data_dir(&default), target);
    }

    #[test]
    fn migration_copies_settings_and_history_then_writes_pointer() {
        let tmp = tempfile::tempdir().expect("临时目录");
        let default = tmp.path().join("default");
        let current = tmp.path().join("current");
        let target = tmp.path().join("target");
        write(&current.join("settings.json"), r#"{"lang":"En"}"#);
        write(&current.join("theme.json"), r#"{"colors":{}}"#);
        write(&current.join("history/index.json"), "[]");
        write(&current.join("history/a.png"), "png");

        let result = migrate_data_dir(&default, &current, &target).expect("迁移成功");
        // 返回的是去掉 `\\?\` 前缀的人可读绝对路径；macOS 的 /var 会被
        // canonicalize 成 /private/var，比较规范化后的实际目录。
        assert_eq!(
            result.canonicalize().unwrap(),
            target.canonicalize().unwrap()
        );
        assert_eq!(
            std::fs::read_to_string(target.join("settings.json")).unwrap(),
            r#"{"lang":"En"}"#
        );
        assert_eq!(
            std::fs::read_to_string(target.join("history/a.png")).unwrap(),
            "png"
        );
        assert_eq!(read_data_dir_pointer(&default), Some(result));
        // 「复制」而非「移动」：原目录与数据必须保留。
        assert!(current.join("settings.json").exists());
        assert!(current.join("history/a.png").exists());
    }

    #[test]
    fn migration_never_overwrites_existing_target_files() {
        let tmp = tempfile::tempdir().expect("临时目录");
        let default = tmp.path().join("default");
        let current = tmp.path().join("current");
        let target = tmp.path().join("target");
        write(&current.join("settings.json"), "source");
        write(&target.join("settings.json"), "target");

        migrate_data_dir(&default, &current, &target).expect("迁移成功");
        assert_eq!(
            std::fs::read_to_string(target.join("settings.json")).unwrap(),
            "target"
        );
    }

    #[test]
    fn switching_back_to_default_removes_pointer() {
        let tmp = tempfile::tempdir().expect("临时目录");
        let default = tmp.path().join("default");
        let current = tmp.path().join("current");
        write(&default.join(DATA_DIR_POINTER), &current.display().to_string());
        write(&current.join("settings.json"), "custom");

        migrate_data_dir(&default, &current, &default).expect("切回默认");
        assert!(read_data_dir_pointer(&default).is_none());
        // 当前数据被安全复制回默认目录（默认目录原来没有 settings.json）。
        assert_eq!(
            std::fs::read_to_string(default.join("settings.json")).unwrap(),
            "custom"
        );
        assert!(current.join("settings.json").exists());
    }

    #[test]
    fn failure_rolls_back_copies_and_keeps_pointer_untouched() {
        let tmp = tempfile::tempdir().expect("临时目录");
        // 默认目录被一个普通文件占住 → 最后写 pointer 必然失败。
        let default = tmp.path().join("default-is-a-file");
        write(&default, "not a directory");
        let current = tmp.path().join("current");
        let target = tmp.path().join("target");
        write(&current.join("settings.json"), "source");
        write(&current.join("history/a.png"), "png");

        let err = migrate_data_dir(&default, &current, &target).expect_err("应失败");
        assert!(err.to_string().contains("数据目录") || err.to_string().contains("默认数据目录"));
        // 回滚：本次新建的目标目录与其内容全部撤销，原始数据不动。
        assert!(!target.exists(), "目标目录应被回滚");
        assert_eq!(
            std::fs::read_to_string(current.join("settings.json")).unwrap(),
            "source"
        );
        assert!(current.join("history/a.png").exists());
    }

    #[test]
    fn pointer_write_failure_keeps_previous_pointer_and_rolls_back() {
        let tmp = tempfile::tempdir().expect("临时目录");
        let default = tmp.path().join("default");
        let current = tmp.path().join("current");
        let target = tmp.path().join("target");
        write(&default.join(DATA_DIR_POINTER), "old-custom");
        // 临时文件路径被目录占住 → 写 pointer 的第一步就失败。
        std::fs::create_dir_all(default.join(format!("{DATA_DIR_POINTER}.tmp"))).unwrap();
        write(&current.join("settings.json"), "source");

        migrate_data_dir(&default, &current, &target).expect_err("应失败");
        assert_eq!(read_data_dir_pointer(&default), Some(default.join("old-custom")));
        assert!(!target.exists(), "目标目录应被回滚");
        assert_eq!(
            std::fs::read_to_string(current.join("settings.json")).unwrap(),
            "source"
        );
    }

    #[test]
    fn nesting_current_and_target_is_rejected() {
        let tmp = tempfile::tempdir().expect("临时目录");
        let default = tmp.path().join("default");
        let current = tmp.path().join("current");
        write(&current.join("settings.json"), "source");

        for target in [current.join("child"), tmp.path().to_path_buf()] {
            let err = migrate_data_dir(&default, &current, &target).expect_err("应拒绝");
            assert!(err.to_string().contains("不能"));
            assert!(read_data_dir_pointer(&default).is_none());
        }
        assert!(current.join("settings.json").exists());
    }

    #[test]
    fn repair_closes_string_before_comma() {
        let mut settings = padada_core::Settings::default();
        settings.show_menu_bar_icon = true;
        let text = serde_json::to_string_pretty(&settings).expect("序列化");
        let broken = text.replacen("\",", ",", 1);
        assert!(serde_json::from_str::<padada_core::Settings>(&broken).is_err());
        let fixed = repair_unclosed_strings(&broken);
        let parsed: padada_core::Settings = serde_json::from_str(&fixed).expect("补引号后应能解析");
        assert!(parsed.show_menu_bar_icon);
        let escaped = "  \"foo \\\" bar\",\n";
        assert_eq!(repair_unclosed_strings(escaped), escaped);
    }
}
