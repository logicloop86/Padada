//! 工具项、分段与图标角色。

use std::fmt;

use crate::i18n::{tr, Lang};
use crate::shortcut::{Key, Trigger, MOD_META};

/// 工具条上的一个按钮。
///
/// `id()` 的字符串是**落盘格式**，一旦发布就不能改（只能新增）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ToolbarItem {
    Select,
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Pen,
    Marker,
    Spotlight,
    Mosaic,
    Blur,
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

    /// 落盘 key（与 padada 的 UserDefaults 字典一致）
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
    pub const ALL: [ToolbarItem; 32] = [
        ToolbarItem::Select,
        ToolbarItem::Rectangle,
        ToolbarItem::Ellipse,
        ToolbarItem::Line,
        ToolbarItem::Arrow,
        ToolbarItem::Pen,
        ToolbarItem::Marker,
        ToolbarItem::Spotlight,
        ToolbarItem::Mosaic,
        ToolbarItem::Blur,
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
            ToolbarItem::Select => "select",
            ToolbarItem::Rectangle => "rectangle",
            ToolbarItem::Ellipse => "ellipse",
            ToolbarItem::Line => "line",
            ToolbarItem::Arrow => "arrow",
            ToolbarItem::Pen => "pen",
            ToolbarItem::Marker => "marker",
            ToolbarItem::Spotlight => "spotlight",
            ToolbarItem::Mosaic => "mosaic",
            ToolbarItem::Blur => "blur",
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
            ToolbarItem::Select => tr(lang, "选择", "Select"),
            ToolbarItem::Rectangle => tr(lang, "矩形", "Rectangle"),
            ToolbarItem::Ellipse => tr(lang, "椭圆", "Ellipse"),
            ToolbarItem::Line => tr(lang, "直线", "Line"),
            ToolbarItem::Arrow => tr(lang, "箭头", "Arrow"),
            ToolbarItem::Pen => tr(lang, "画笔", "Pen"),
            ToolbarItem::Marker => tr(lang, "荧光笔", "Highlighter"),
            ToolbarItem::Spotlight => tr(lang, "聚光灯", "Spotlight"),
            ToolbarItem::Mosaic => tr(lang, "马赛克", "Mosaic"),
            ToolbarItem::Blur => tr(lang, "模糊", "Blur"),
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
            ToolbarItem::MoveSelection => tr(lang, "移动画布", "Move canvas"),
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
            Select | Blur | Rectangle | Ellipse | Arrow | Line | Pen | Marker | Spotlight | Mosaic
            | Eraser | Magnifier | Numbered | Text | Emoji => ItemKind::ToggleTool,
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
            ToolbarItem::Select => key('V'),
            ToolbarItem::Rectangle => key('R'),
            ToolbarItem::Ellipse => key('O'),
            ToolbarItem::Line => key('L'),
            ToolbarItem::Arrow => key('A'),
            ToolbarItem::Pen => key('D'),
            ToolbarItem::Marker => key('H'),
            ToolbarItem::Mosaic => key('M'),
            ToolbarItem::Blur => key('B'),
            ToolbarItem::Eraser => key('E'),
            ToolbarItem::Numbered => key('N'),
            ToolbarItem::Text => key('T'),
            // 主流习惯：V=移动、C=裁剪、I=取色（Photoshop / Snipaste 等）
            ToolbarItem::MoveSelection => None,
            ToolbarItem::Crop => key('C'),
            ToolbarItem::ColorPicker => key('I'),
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
