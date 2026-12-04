//! 本地存储：设置与历史记录。
//!
//! 目录布局（%LOCALAPPDATA%\ccWin）：
//! ```text
//! settings.json
//! history/index.json
//! history/<id>.png
//! history/<id>.thumb.png
//! ```

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use capcap_core::history::HistoryEntry;
use capcap_core::Settings;
use image::RgbaImage;

/// 应用数据目录。
pub fn data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("ccWin")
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
    list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    list
}

fn write_index(list: &[HistoryEntry]) -> Result<()> {
    ensure(&history_dir());
    std::fs::write(index_path(), serde_json::to_string_pretty(list)?)?;
    Ok(())
}

/// 新增一条历史，并按上限裁剪旧条目。
pub fn push_history(img: &RgbaImage, limit: usize) -> Result<HistoryEntry> {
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
    };

    let mut list = list_history();
    list.insert(0, entry.clone());
    let limit = limit.clamp(5, 100);
    while list.len() > limit {
        if let Some(dropped) = list.pop() {
            let _ = std::fs::remove_file(image_path(&dropped));
            let _ = std::fs::remove_file(thumb_path(&dropped));
        }
    }
    write_index(&list)?;
    Ok(entry)
}

pub fn load_history_image(entry: &HistoryEntry) -> Option<RgbaImage> {
    image::open(image_path(entry)).ok().map(|i| i.to_rgba8())
}

pub fn clear_history() {
    for e in list_history() {
        let _ = std::fs::remove_file(image_path(&e));
        let _ = std::fs::remove_file(thumb_path(&e));
    }
    let _ = write_index(&[]);
}

/// 默认截图保存目录。
pub fn default_save_dir() -> PathBuf {
    if let Ok(p) = std::env::var("USERPROFILE") {
        let pics = PathBuf::from(p).join("Pictures").join("ccWin");
        if std::fs::create_dir_all(&pics).is_ok() {
            return pics;
        }
    }
    data_dir()
}