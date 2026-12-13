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
    /// 出厂布局：主 23 个、侧 7 个、隐藏 0 个。
    /// 手型在主栏第一格，进入编辑就能拖动画布。
    /// 其余项的相对顺序与 padada 1.7.27 一致。
    pub fn default_layout() -> Self {
        use ToolbarItem::*;
        Self {
            // 2+1：选择并入主条首位；主条 20 格一行 ≤780pt，4 组。
            primary: vec![
                Select, MoveSelection, Rectangle, Ellipse, Line, Arrow, Blur, Pen, Marker,
                Spotlight, Mosaic, Eraser, Numbered, Text, Crop, Magnifier, Undo, Redo,
            ],
            // 右侧 7 个动作：OCR 已接通，入口恢复可见。
            side: vec![
                Ocr,
                ScreenshotTranslate,
                Beautify,
                Upload,
                Save,
                Pin,
                Record,
                Close,
                Confirm,
            ],
            // 主条放不下的已实现工具 + 未实现入口统一收起，避免右侧长条。
            hidden: vec![
                InsertImage,
                Rotate,
                Emoji,
                ColorPicker,
                ScrollCapture,
            ],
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

    /// 2026-12-08 之前的出厂顺序：手型在主栏末尾。
    /// 由当前出厂布局反推，避免两份列表各写一遍以后对不齐。

    /// 仍是旧出厂顺序时，把手型挪到主栏最前。已经改过的顺序保持原样。
    pub fn migrate_hand_to_front(&mut self) {
        // 只认精确旧出厂形态；用户改过顺序/拖过工具的布局不动。
        let normalized = self.normalized();
        if normalized == Self::legacy_pre_step6().normalized()
            || normalized == Self::legacy_intermediate_10().normalized()
            || normalized == Self::legacy_intermediate_12().normalized()
        {
            *self = Self::default_layout();
        }
    }

    /// OCR 已实现：旧配置里放在 hidden 的入口挪回侧栏；已在主/侧栏的只从 hidden 去掉。
    pub fn ensure_ocr_visible(&mut self) {
        use ToolbarItem::*;
        self.hidden.retain(|i| *i != Ocr);
        if !self.primary.contains(&Ocr) && !self.side.contains(&Ocr) {
            self.side.insert(0, Ocr);
        }
    }

    /// 截图翻译已接通：旧配置 hidden 里的入口挪回侧栏。
    pub fn ensure_translate_visible(&mut self) {
        use ToolbarItem::*;
        self.hidden.retain(|i| *i != ScreenshotTranslate);
        if !self.primary.contains(&ScreenshotTranslate)
            && !self.side.contains(&ScreenshotTranslate)
        {
            let at = self
                .side
                .iter()
                .position(|i| *i == Ocr)
                .map(|i| i + 1)
                .unwrap_or(0);
            self.side.insert(at, ScreenshotTranslate);
        }
    }

    /// 美化已实现：旧配置 hidden 里的入口挪回侧栏。
    pub fn ensure_beautify_visible(&mut self) {
        use ToolbarItem::*;
        self.hidden.retain(|i| *i != Beautify);
        if !self.primary.contains(&Beautify) && !self.side.contains(&Beautify) {
            let at = self
                .side
                .iter()
                .position(|i| *i == ScreenshotTranslate)
                .map(|i| i + 1)
                .unwrap_or(0);
            self.side.insert(at, Beautify);
        }
    }

    /// 美化应在截图翻译下方、上传上方；把已在侧栏但位置不对的入口挪回去。
    pub fn reposition_beautify(&mut self) {
        use ToolbarItem::*;
        if !self.side.contains(&Beautify) {
            return;
        }
        self.side.retain(|i| *i != Beautify);
        let at = self
            .side
            .iter()
            .position(|i| *i == ScreenshotTranslate)
            .map(|i| i + 1)
            .unwrap_or(0);
        self.side.insert(at, Beautify);
    }

    fn legacy_pre_step6() -> Self {
        use ToolbarItem::*;
        Self {
            primary: vec![
                MoveSelection, Rectangle, Ellipse, Line, Arrow, Pen, Marker, Spotlight, Mosaic,
                Eraser, Numbered, Text, Emoji, InsertImage, ColorPicker, Magnifier, Rotate,
                Beautify, Crop, Ocr, ScreenshotTranslate, Undo, Redo,
            ],
            side: vec![ScrollCapture, Upload, Save, Pin, Record, Close, Confirm],
            hidden: Vec::new(),
        }
    }

    fn legacy_intermediate_10() -> Self {
        use ToolbarItem::*;
        Self {
            primary: vec![
                Select, MoveSelection, Rectangle, Ellipse, Line, Arrow, Blur, Pen, Marker,
                Spotlight, Mosaic, Eraser, Numbered, Text, Crop, Magnifier, Undo, Redo,
            ],
            side: vec![
                InsertImage, Rotate, Ocr, ScreenshotTranslate, Upload, Save, Pin, Record, Close,
                Confirm,
            ],
            hidden: vec![Beautify, ScrollCapture],
        }
    }

    fn legacy_intermediate_12() -> Self {
        use ToolbarItem::*;
        Self {
            primary: Self::legacy_intermediate_10().primary,
            side: vec![
                InsertImage, Rotate, Emoji, ColorPicker, Ocr, ScreenshotTranslate, Upload, Save,
                Pin, Record, Close, Confirm,
            ],
            hidden: vec![Beautify, ScrollCapture],
        }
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
mod migration_tests {
    use super::*;

    #[test]
    fn exact_old_factory_forms_migrate() {
        for legacy in [
            ToolbarLayout::legacy_pre_step6(),
            ToolbarLayout::legacy_intermediate_10(),
            ToolbarLayout::legacy_intermediate_12(),
        ] {
            let mut l = legacy;
            l.migrate_hand_to_front();
            assert_eq!(l, ToolbarLayout::default_layout(), "精确旧出厂应迁到 2+1");
        }
    }

    #[test]
    fn customized_layouts_are_not_reset() {
        // 18+10 改过顺序
        let mut custom = ToolbarLayout::legacy_intermediate_10();
        custom.primary.swap(2, 5);
        let before = custom.clone();
        custom.migrate_hand_to_front();
        assert_eq!(custom, before, "用户改过顺序不能重置");

        // Beautify 被用户拖回主栏
        let mut custom = ToolbarLayout::default_layout();
        custom.hidden.retain(|i| *i != ToolbarItem::Beautify);
        custom.primary.push(ToolbarItem::Beautify);
        let before = custom.clone();
        custom.migrate_hand_to_front();
        assert_eq!(custom, before, "含 Beautify 的自定义布局不能重置");

        // 无 Select、23 项的自定义布局
        let mut custom = ToolbarLayout::legacy_pre_step6();
        custom.primary.retain(|i| *i != ToolbarItem::Select);
        custom.primary.swap(0, 3);
        let before = custom.clone();
        custom.migrate_hand_to_front();
        assert_eq!(custom, before, "无 Select 的自定义布局不能重置");
    }
}
