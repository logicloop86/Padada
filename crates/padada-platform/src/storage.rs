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
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use padada_core::history::{HistoryEntry, HistoryKind};
use padada_core::Settings;
use image::RgbaImage;

/// 应用数据目录（根目录由平台层提供）。
pub fn data_dir() -> PathBuf {
    crate::data_dir()
}

pub fn history_dir() -> PathBuf {
    data_dir().join("history")
}

fn ensure(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
}

// ---------- 设置 ----------

pub fn load_settings() -> Settings {
    let path = data_dir().join("settings.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|mut s| {
            s.clamp();
            s
        })
        .unwrap_or_default()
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
pub fn push_history_kind(
    img: &RgbaImage,
    limit: usize,
    kind: HistoryKind,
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
    let thumb = image::imageops::resize(img, thumb_w, thumb_h, image::imageops::FilterType::Triangle);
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
