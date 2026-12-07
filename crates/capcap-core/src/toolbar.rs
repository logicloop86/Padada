//! 编辑器工具栏的**数据模型**（唯一真源）。
//!
//! # 这一层管什么
//!
//! - 有哪些工具（`ToolbarItem`，30 项，与 capcap 1.7.27 实测一致）
//! - 每个工具归哪条工具栏（`ToolbarLayout`：主 / 侧 / 隐藏）
//! - 默认快捷键的**描述**（`Trigger`，不含任何平台 API）
//!
//! 不管怎么画、不管怎么拖、不碰 egui —— 所以能被单测直接驱动，
//! 也能被以后的 Windows/Linux 前端共用同一份定义。
//!
//! # 为什么要有 `normalized()`
//!
//! 布局会落盘。旧版本存的布局可能缺新工具、或多出已删的工具。
//! `normalized()` 保证「每个工具恰好出现一次」，缺的按邻居位置补进去，
//! 而不是丢到末尾 —— 后者会让升级后的工具栏顺序莫名其妙。

use std::fmt;

use crate::i18n::{tr, Lang};
use crate::shortcut::{Key, Trigger, MOD_META};

/// 工具条上的一个按钮。
///
/// `id()` 的字符串是**落盘格式**，一旦发布就不能改（只能新增）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ToolbarItem {
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Pen,
    Marker,
    Spotlight,
    Mosaic,
    Eraser,
    Numbered,
    Text,
    Emoji,
    InsertImage,
    ColorPicker,
    Magnifier,
    Rotate,
    Beautify,
    Crop,
    Ocr,
    ScreenshotTranslate,
    Undo,
    Redo,
    MoveSelection,
    ScrollCapture,
    Upload,
    Save,
    Pin,
    Record,
    Close,
    Confirm,
}

/// 按钮的行为类别 —— 决定选中态与点击语义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    /// 标注工具：点击切换 `EditTool`，有持久选中态
    ToggleTool,
    /// 有开关态但不是标注工具（滚动截图、美化）
    ToggleAction,
    /// 点一下就完事，没有选中态
    Momentary,
    /// 按住拖动的手柄（移动选区），不可点击
    DragHandle,
}

/// 工具栏的三个分区。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Primary,
    Side,
    Hidden,
}

impl Section {
    pub const ALL: [Section; 3] = [Section::Primary, Section::Side, Section::Hidden];

    /// 落盘 key（与 capcap 的 UserDefaults 字典一致）
    pub fn key(self) -> &'static str {
        match self {
            Section::Primary => "primary",
            Section::Side => "side",
            Section::Hidden => "hidden",
        }
    }

    pub fn from_key(key: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.key() == key)
    }

    /// 分区标题（设置页的小节标题）
    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            Section::Primary => tr(lang, "主工具栏", "Primary toolbar"),
            Section::Side => tr(lang, "侧工具栏", "Side toolbar"),
            Section::Hidden => tr(lang, "隐藏的工具", "Hidden tools"),
        }
    }

    /// 分区下方的一行说明
    pub fn hint(self, lang: Lang) -> &'static str {
        match self {
            Section::Primary => tr(
                lang,
                "工具会在选区上方或下方显示，拖拽调整位置，点击设置快捷键",
                "Tools appear above or below the selection. Drag to reorder, click to set a shortcut",
            ),
            Section::Side => tr(
                lang,
                "工具会在选区左侧或右侧显示，拖拽调整位置，点击设置快捷键",
                "Tools appear left or right of the selection. Drag to reorder, click to set a shortcut",
            ),
            Section::Hidden => tr(
                lang,
                "拖到这里的工具不会出现在任何工具栏中",
                "Tools dragged here appear in no toolbar",
            ),
        }
    }
}

impl ToolbarItem {
    /// 规范顺序（也是落盘的稳定顺序）。新增工具只能往这里加。
    pub const ALL: [ToolbarItem; 30] = [
        ToolbarItem::Rectangle,
        ToolbarItem::Ellipse,
        ToolbarItem::Line,
        ToolbarItem::Arrow,
        ToolbarItem::Pen,
        ToolbarItem::Marker,
        ToolbarItem::Spotlight,
        ToolbarItem::Mosaic,
        ToolbarItem::Eraser,
        ToolbarItem::Numbered,
        ToolbarItem::Text,
        ToolbarItem::Emoji,
        ToolbarItem::InsertImage,
        ToolbarItem::ColorPicker,
        ToolbarItem::Magnifier,
        ToolbarItem::Rotate,
        ToolbarItem::Beautify,
        ToolbarItem::Crop,
        ToolbarItem::Ocr,
        ToolbarItem::ScreenshotTranslate,
        ToolbarItem::Undo,
        ToolbarItem::Redo,
        ToolbarItem::MoveSelection,
        ToolbarItem::ScrollCapture,
        ToolbarItem::Upload,
        ToolbarItem::Save,
        ToolbarItem::Pin,
        ToolbarItem::Record,
        ToolbarItem::Close,
        ToolbarItem::Confirm,
    ];

    /// 落盘 / 配置里的稳定标识。
    pub fn id(self) -> &'static str {
        match self {
            ToolbarItem::Rectangle => "rectangle",
            ToolbarItem::Ellipse => "ellipse",
            ToolbarItem::Line => "line",
            ToolbarItem::Arrow => "arrow",
            ToolbarItem::Pen => "pen",
            ToolbarItem::Marker => "marker",
            ToolbarItem::Spotlight => "spotlight",
            ToolbarItem::Mosaic => "mosaic",
            ToolbarItem::Eraser => "eraser",
            ToolbarItem::Numbered => "numbered",
            ToolbarItem::Text => "text",
            ToolbarItem::Emoji => "emoji",
            ToolbarItem::InsertImage => "insertImage",
            ToolbarItem::ColorPicker => "colorPicker",
            ToolbarItem::Magnifier => "magnifier",
            ToolbarItem::Rotate => "rotate",
            ToolbarItem::Beautify => "beautify",
            ToolbarItem::Crop => "crop",
            ToolbarItem::Ocr => "ocr",
            ToolbarItem::ScreenshotTranslate => "screenshotTranslate",
            ToolbarItem::Undo => "undo",
            ToolbarItem::Redo => "redo",
            ToolbarItem::MoveSelection => "moveSelection",
            ToolbarItem::ScrollCapture => "scrollCapture",
            ToolbarItem::Upload => "upload",
            ToolbarItem::Save => "save",
            ToolbarItem::Pin => "pin",
            ToolbarItem::Record => "record",
            ToolbarItem::Close => "close",
            ToolbarItem::Confirm => "confirm",
        }
    }

    pub fn from_id(id: &str) -> Option<ToolbarItem> {
        ToolbarItem::ALL.into_iter().find(|i| i.id() == id)
    }

    /// 悬停提示里的名字。
    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            ToolbarItem::Rectangle => tr(lang, "矩形", "Rectangle"),
            ToolbarItem::Ellipse => tr(lang, "椭圆", "Ellipse"),
            ToolbarItem::Line => tr(lang, "直线", "Line"),
            ToolbarItem::Arrow => tr(lang, "箭头", "Arrow"),
            ToolbarItem::Pen => tr(lang, "画笔", "Pen"),
            ToolbarItem::Marker => tr(lang, "荧光笔", "Highlighter"),
            ToolbarItem::Spotlight => tr(lang, "聚光灯", "Spotlight"),
            ToolbarItem::Mosaic => tr(lang, "马赛克", "Mosaic"),
            ToolbarItem::Eraser => tr(lang, "橡皮擦", "Eraser"),
            ToolbarItem::Numbered => tr(lang, "序号", "Numbered"),
            ToolbarItem::Text => tr(lang, "文字", "Text"),
            ToolbarItem::Emoji => tr(lang, "表情", "Emoji"),
            ToolbarItem::InsertImage => tr(lang, "插入图片", "Insert image"),
            ToolbarItem::ColorPicker => tr(lang, "取色器", "Color picker"),
            ToolbarItem::Magnifier => tr(lang, "放大镜", "Magnifier"),
            ToolbarItem::Rotate => tr(lang, "旋转", "Rotate"),
            ToolbarItem::Beautify => tr(lang, "美化", "Beautify"),
            ToolbarItem::Crop => tr(lang, "裁剪", "Crop"),
            ToolbarItem::Ocr => tr(lang, "文字识别", "Text recognition"),
            ToolbarItem::ScreenshotTranslate => tr(lang, "截图翻译", "Translate"),
            ToolbarItem::Undo => tr(lang, "撤销", "Undo"),
            ToolbarItem::Redo => tr(lang, "重做", "Redo"),
            ToolbarItem::MoveSelection => tr(lang, "移动选区", "Move selection"),
            ToolbarItem::ScrollCapture => tr(lang, "滚动截图", "Scrolling capture"),
            ToolbarItem::Upload => tr(lang, "上传", "Upload"),
            ToolbarItem::Save => tr(lang, "保存", "Save"),
            ToolbarItem::Pin => tr(lang, "钉图", "Pin"),
            ToolbarItem::Record => tr(lang, "录制", "Record"),
            ToolbarItem::Close => tr(lang, "取消", "Cancel"),
            ToolbarItem::Confirm => tr(lang, "确认", "Confirm"),
        }
    }

    pub fn kind(self) -> ItemKind {
        use ToolbarItem::*;
        match self {
            Rectangle | Ellipse | Arrow | Line | Pen | Marker | Spotlight | Mosaic | Eraser
            | Magnifier | Numbered | Text | Emoji => ItemKind::ToggleTool,
            ScrollCapture | Crop | Rotate | Beautify => ItemKind::ToggleAction,
            MoveSelection => ItemKind::DragHandle,
            InsertImage | ColorPicker | Undo | Redo | Ocr | ScreenshotTranslate | Save | Upload
            | Pin | Record | Close | Confirm => ItemKind::Momentary,
        }
    }

    /// 默认快捷键。`None` 就是界面上显示的 “N/A”。
    pub fn default_shortcut(self) -> Option<Trigger> {
        let key = |c: char| Some(Trigger::Key { mods: 0, key: Key::Char(c) });
        match self {
            ToolbarItem::Rectangle => key('R'),
            ToolbarItem::Ellipse => key('O'),
            ToolbarItem::Line => key('L'),
            ToolbarItem::Arrow => key('A'),
            ToolbarItem::Pen => key('D'),
            ToolbarItem::Marker => key('H'),
            ToolbarItem::Mosaic => key('M'),
            ToolbarItem::Eraser => key('E'),
            ToolbarItem::Numbered => key('N'),
            ToolbarItem::Text => key('T'),
            ToolbarItem::Undo => Some(Trigger::Key { mods: MOD_META, key: Key::Char('Z') }),
            ToolbarItem::Redo => key('Z'),
            ToolbarItem::Pin => key('P'),
            ToolbarItem::Save => Some(Trigger::Key { mods: MOD_META, key: Key::Char('S') }),
            ToolbarItem::Close => key('X'),
            ToolbarItem::Confirm => Some(Trigger::DoubleMod(MOD_META)),
            _ => None,
        }
    }

    /// 图标是否用危险色（取消）/ 强调色（确认）。
    pub fn tint_role(self) -> IconRole {
        match self {
            ToolbarItem::Close => IconRole::Danger,
            ToolbarItem::Confirm => IconRole::Accent,
            _ => IconRole::Normal,
        }
    }
}

/// 工具当前的生效绑定：覆盖表优先，缺项回落默认。
///
/// 覆盖表里存空串表示**显式清除**（用户按了退格）——
/// 与「没有这条记录」区分开，否则清掉之后又会回到默认快捷键。
pub fn effective_shortcut(
    item: ToolbarItem,
    overrides: &std::collections::BTreeMap<String, String>,
) -> Option<Trigger> {
    match overrides.get(item.id()) {
        Some(s) if s.is_empty() => None,
        Some(s) => Trigger::parse(s),
        None => item.default_shortcut(),
    }
}

/// 图标着色角色（颜色由 theme 决定，这里只表达“哪一类”）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconRole {
    Normal,
    Accent,
    Danger,
}

impl fmt::Display for ToolbarItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 出厂布局覆盖每个工具且不重复() {
        let l = ToolbarLayout::default_layout();
        let mut all: Vec<ToolbarItem> = Vec::new();
        for s in Section::ALL {
            all.extend(l.bucket(s).iter().copied());
        }
        assert_eq!(all.len(), ToolbarItem::ALL.len(), "每个工具必须恰好出现一次");
        for item in ToolbarItem::ALL {
            assert_eq!(all.iter().filter(|x| **x == item).count(), 1, "{item} 重复或缺失");
        }
    }

    #[test]
    fn 出厂布局的数量与_capcap_实测一致() {
        let l = ToolbarLayout::default_layout();
        assert_eq!(l.primary.len(), 23, "主工具栏 9+9+5");
        assert_eq!(l.side.len(), 7, "侧工具栏 7");
        assert!(l.hidden.is_empty(), "隐藏区出厂为空");
    }

    #[test]
    fn 规范化会补回缺失的工具并且不重复() {
        // 故意丢掉 rotate / beautify，并复制一个 rectangle
        let broken = ToolbarLayout {
            primary: vec![
                ToolbarItem::Rectangle,
                ToolbarItem::Rectangle,
                ToolbarItem::Crop,
            ],
            side: vec![ToolbarItem::Save],
            hidden: vec![],
        };
        let fixed = broken.normalized();
        let mut all: Vec<ToolbarItem> = Vec::new();
        for s in Section::ALL {
            all.extend(fixed.bucket(s).iter().copied());
        }
        assert_eq!(all.len(), ToolbarItem::ALL.len());
        // rotate 应该插在 magnifier/crop 附近的 primary 里，而不是丢到末尾
        assert!(fixed.primary.contains(&ToolbarItem::Rotate));
        assert!(fixed.primary.contains(&ToolbarItem::Beautify));
    }

    #[test]
    fn 拖拽移动同分区向后拖不差一位() {
        let mut l = ToolbarLayout::default_layout();
        // Circle 在 0 号位，拖到 0 号位之后（落点按"移除后"的列表算）
        let item = l.primary[0];
        assert!(!l.move_to(item, Section::Primary, 0), "位置没变就不该报成功");
        assert_eq!(l.primary[0], item, "插回 0 号位应保持原样");

        // 把 0 号拖到第 3 位：移除后列表前 3 个是原 1/2/3
        let first = l.primary[0];
        let expect = l.primary[3];
        assert!(l.move_to(first, Section::Primary, 3));
        assert_eq!(l.primary[3], first, "应落在第 3 位");
        assert_eq!(l.primary[2], expect, "原第 3 位前移到第 2 位");
        assert_eq!(l.primary.len(), 23, "数量不能变");
    }

    #[test]
    fn 拖拽移动跨分区且总量守恒() {
        let mut l = ToolbarLayout::default_layout();
        let item = l.primary[5];
        assert!(l.move_to(item, Section::Side, 0));
        assert_eq!(l.side[0], item);
        assert_eq!(l.primary.len(), 22);
        assert_eq!(l.side.len(), 8);

        // 再拖进隐藏区
        assert!(l.move_to(item, Section::Hidden, 0));
        assert_eq!(l.hidden, vec![item]);
        assert!(l.section_of(item) == Some(Section::Hidden));

        // 全量仍然不重不漏
        let mut all: Vec<ToolbarItem> = Vec::new();
        for s in Section::ALL {
            all.extend(l.bucket(s).iter().copied());
        }
        assert_eq!(all.len(), ToolbarItem::ALL.len());
    }

    #[test]
    fn 落盘往返不丢信息() {
        let l = ToolbarLayout::default_layout();
        let back = ToolbarLayout::from_json(&l.to_json());
        assert_eq!(back, l);
    }

    #[test]
    fn 未知_id_被忽略() {
        let v = serde_json::json!({
            "primary": ["rectangle", "not-a-tool", "ellipse"],
            "side": [], "hidden": []
        });
        let l = ToolbarLayout::from_json(&v);
        assert!(l.primary.starts_with(&[ToolbarItem::Rectangle, ToolbarItem::Ellipse]));
        assert_eq!(l.primary.len(), ToolbarItem::ALL.len() - l.side.len() - l.hidden.len());
    }

    #[test]
    fn 摘出与插入保持唯一() {
        let mut l = ToolbarLayout::default_layout();
        l.insert(Section::Hidden, 0, ToolbarItem::Save);
        assert!(l.hidden.contains(&ToolbarItem::Save));
        assert!(!l.side.contains(&ToolbarItem::Save), "同一个工具不能同时出现在两条工具栏");
    }

    #[test]
    fn 每个工具的_id_可反查() {
        for item in ToolbarItem::ALL {
            assert_eq!(ToolbarItem::from_id(item.id()), Some(item));
        }
    }
}

// ===================== 落盘（serde）=====================
//
// 落盘格式刻意用「id 字符串数组」而不是枚举名：
// 枚举改了名字、加了变体，老配置文件依然能读，未知 id 直接丢弃后重新规范化。

impl serde::Serialize for ToolbarLayout {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = serializer.serialize_struct("ToolbarLayout", 3)?;
        let ids = |v: &Vec<ToolbarItem>| v.iter().map(|i| i.id().to_string()).collect::<Vec<_>>();
        st.serialize_field("primary", &ids(&self.primary))?;
        st.serialize_field("side", &ids(&self.side))?;
        st.serialize_field("hidden", &ids(&self.hidden))?;
        st.end()
    }
}

impl<'de> serde::Deserialize<'de> for ToolbarLayout {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        struct Raw {
            #[serde(default)]
            primary: Vec<String>,
            #[serde(default)]
            side: Vec<String>,
            #[serde(default)]
            hidden: Vec<String>,
        }
        let raw = Raw::deserialize(deserializer)?;
        let conv = |v: Vec<String>| -> Vec<ToolbarItem> {
            v.iter().filter_map(|s| ToolbarItem::from_id(s)).collect()
        };
        // 老配置缺项时 normalized() 会补全，保证「每个工具恰好一次」
        Ok(ToolbarLayout {
            primary: conv(raw.primary),
            side: conv(raw.side),
            hidden: conv(raw.hidden),
        }
        .normalized())
    }
}
