//! 三条工具栏的布局模型：出厂顺序、规范化、拖拽与存取。

use super::{Section, ToolbarItem};

/// 三条工具栏各自的工具列表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolbarLayout {
    pub primary: Vec<ToolbarItem>,
    pub side: Vec<ToolbarItem>,
    pub hidden: Vec<ToolbarItem>,
}

impl Default for ToolbarLayout {
    fn default() -> Self {
        Self::default_layout()
    }
}

impl ToolbarLayout {
    /// CapCap 1.7.27 的出厂布局（实测：主 23 个、侧 7 个、隐藏 0 个）。
    pub fn default_layout() -> Self {
        use ToolbarItem::*;
        Self {
            primary: vec![
                Rectangle, Ellipse, Line, Arrow, Pen, Marker, Spotlight, Mosaic, Eraser, Numbered,
                Text, Emoji, InsertImage, ColorPicker, Magnifier, Rotate, Beautify, Crop, Ocr,
                ScreenshotTranslate, Undo, Redo, MoveSelection,
            ],
            side: vec![ScrollCapture, Upload, Save, Pin, Record, Close, Confirm],
            hidden: Vec::new(),
        }
    }

    pub fn bucket(&self, section: Section) -> &Vec<ToolbarItem> {
        match section {
            Section::Primary => &self.primary,
            Section::Side => &self.side,
            Section::Hidden => &self.hidden,
        }
    }

    pub fn bucket_mut(&mut self, section: Section) -> &mut Vec<ToolbarItem> {
        match section {
            Section::Primary => &mut self.primary,
            Section::Side => &mut self.side,
            Section::Hidden => &mut self.hidden,
        }
    }

    /// 每个工具恰好出现一次；缺的按规范顺序插到前一个兄弟旁边。
    pub fn normalized(&self) -> Self {
        let mut seen = std::collections::HashSet::new();
        let mut dedup = |ids: &[ToolbarItem]| -> Vec<ToolbarItem> {
            ids.iter().copied().filter(|i| seen.insert(*i)).collect()
        };
        let mut primary = dedup(&self.primary);
        let mut side = dedup(&self.side);
        let mut hidden = dedup(&self.hidden);

        for (canon_idx, item) in ToolbarItem::ALL.iter().copied().enumerate() {
            if seen.contains(&item) {
                continue;
            }
            // 往前找最近的、已经放好的兄弟，插到它后面
            let mut placed = false;
            for prev in ToolbarItem::ALL[..canon_idx].iter().rev().copied() {
                if let Some(i) = primary.iter().position(|x| *x == prev) {
                    primary.insert(i + 1, item);
                    placed = true;
                    break;
                }
                if let Some(i) = side.iter().position(|x| *x == prev) {
                    side.insert(i + 1, item);
                    placed = true;
                    break;
                }
                if let Some(i) = hidden.iter().position(|x| *x == prev) {
                    hidden.insert(i + 1, item);
                    placed = true;
                    break;
                }
            }
            if !placed {
                primary.insert(0, item);
            }
            seen.insert(item);
        }

        Self { primary, side, hidden }
    }

    /// 某个工具当前落在哪条工具栏。
    pub fn section_of(&self, item: ToolbarItem) -> Option<Section> {
        Section::ALL.into_iter().find(|s| self.bucket(*s).contains(&item))
    }

    /// 把工具从所有分区移除（拖拽前先摘出来）。
    pub fn remove(&mut self, item: ToolbarItem) {
        for s in Section::ALL {
            self.bucket_mut(s).retain(|x| *x != item);
        }
    }

    /// 插到某分区第 `index` 位（越界自动夹到末尾）。
    pub fn insert(&mut self, section: Section, index: usize, item: ToolbarItem) {
        self.remove(item);
        let list = self.bucket_mut(section);
        let at = index.min(list.len());
        list.insert(at, item);
    }

    /// 把 `item` 拖到 `target` 分区的第 `index` 位。
    ///
    /// `index` 指**移除 item 之后**该分区里的插入位（拖拽落点就是这样算出来的：
    /// 落点永远相对"少了被拖那一格"的列表，否则同分区往后拖会永久差一位）。
    ///
    /// 返回是否真的改变了布局 —— 拖回原位时上层不用写盘、也不用标脏。
    pub fn move_to(&mut self, item: ToolbarItem, target: Section, index: usize) -> bool {
        let before = self.clone();
        self.insert(target, index, item);
        *self != before
    }

    /// 落盘用的 `{ "primary": [...], "side": [...], "hidden": [...] }`。
    pub fn to_json(&self) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        for s in Section::ALL {
            let ids: Vec<serde_json::Value> = self
                .bucket(s)
                .iter()
                .map(|i| serde_json::Value::String(i.id().to_string()))
                .collect();
            map.insert(s.key().to_string(), serde_json::Value::Array(ids));
        }
        serde_json::Value::Object(map)
    }

    /// 从落盘格式还原；未知 id 直接跳过（旧版本残留），再跑一次规范化。
    pub fn from_json(v: &serde_json::Value) -> Self {
        let parse = |key: &str| -> Vec<ToolbarItem> {
            v.get(key)
                .and_then(|x| x.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|e| e.as_str())
                        .filter_map(ToolbarItem::from_id)
                        .collect()
                })
                .unwrap_or_default()
        };
        let layout = Self {
            primary: parse(Section::Primary.key()),
            side: parse(Section::Side.key()),
            hidden: parse(Section::Hidden.key()),
        };
        layout.normalized()
    }
}
