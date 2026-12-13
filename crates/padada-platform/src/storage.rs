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

use anyhow::Result;
use image::RgbaImage;
use padada_core::history::{HistoryEntry, HistoryKind};
use padada_core::update::ReadyUpdate;
use padada_core::Settings;

/// 应用数据目录（根目录由平台层提供）。
pub fn data_dir() -> PathBuf {
    crate::data_dir()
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
    use super::repair_unclosed_strings;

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
