//! 可绑定动作与默认绑定表。

use std::collections::BTreeMap;

use crate::i18n::{tr, Lang};

use super::{Key, Trigger, MOD_META, MOD_SHIFT};

/// 可绑定快捷键的动作。顺序即为设置页的行顺序，必须与 padada 一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Capture,
    CopyToClipboard,
    SaveToFile,
    PrevCapture,
    NextCapture,
    HistoryPanel,
    CaptureFullScreen,
    Eyedropper,
    EditSelectedImage,
    UploadFile,
    EditClipboardImage,
    QuickPin,
    PinSelectedImage,
    PinCurrentOrClipboard,
    Ocr,
    CopyImageText,
    TranslateCapture,
    Record,
    MergeImages,
    PinClipboardText,
    Undo,
    Redo,
    DeleteSelected,
}

impl Action {
    pub const ALL: [Action; 23] = [
        Action::Capture,
        Action::CopyToClipboard,
        Action::SaveToFile,
        Action::PrevCapture,
        Action::NextCapture,
        Action::HistoryPanel,
        Action::CaptureFullScreen,
        Action::Eyedropper,
        Action::EditSelectedImage,
        Action::UploadFile,
        Action::EditClipboardImage,
        Action::QuickPin,
        Action::PinSelectedImage,
        Action::PinCurrentOrClipboard,
        Action::Ocr,
        Action::CopyImageText,
        Action::TranslateCapture,
        Action::Record,
        Action::MergeImages,
        Action::PinClipboardText,
        Action::Undo,
        Action::Redo,
        Action::DeleteSelected,
    ];

    /// 是否值得注册成**系统级**热键。
    ///
    /// 编辑器里的动作（复制 / 保存 / 上一张 / 下一张）不能注册成系统热键：
    /// 默认的上一张/下一张是裸逗号、裸句号，一旦全局注册，用户在任何程序里
    /// 都打不出逗号。它们只在编辑窗口有焦点时由 egui 事件匹配。
    pub fn is_global(self) -> bool {
        !matches!(
            self,
            Action::CopyToClipboard
                | Action::SaveToFile
                | Action::PrevCapture
                | Action::NextCapture
                | Action::Eyedropper
                | Action::PinSelectedImage
                | Action::Undo
                | Action::Redo
                | Action::DeleteSelected
        )
    }

    /// 落盘键名，改动等于破坏用户配置，禁止随手改。
    pub fn id(self) -> &'static str {
        match self {
            Action::Capture => "capture",
            Action::CopyToClipboard => "copy_to_clipboard",
            Action::SaveToFile => "save_to_file",
            Action::PrevCapture => "prev_capture",
            Action::NextCapture => "next_capture",
            Action::HistoryPanel => "history_panel",
            Action::CaptureFullScreen => "capture_full_screen",
            Action::Eyedropper => "eyedropper",
            Action::EditSelectedImage => "edit_selected_image",
            Action::UploadFile => "upload_file",
            Action::EditClipboardImage => "edit_clipboard_image",
            Action::QuickPin => "quick_pin",
            Action::PinSelectedImage => "pin_selected_image",
            Action::PinCurrentOrClipboard => "pin_current_or_clipboard",
            Action::Ocr => "ocr",
            Action::CopyImageText => "copy_image_text",
            Action::TranslateCapture => "translate_capture",
            Action::Record => "record",
            Action::MergeImages => "merge_images",
            Action::PinClipboardText => "pin_clipboard_text",
            Action::Undo => "undo",
            Action::Redo => "redo",
            Action::DeleteSelected => "delete_selected",
        }
    }

    pub fn name(self, lang: Lang) -> &'static str {
        match self {
            Action::Capture => tr(lang, "截图", "Capture"),
            Action::CopyToClipboard => tr(lang, "复制到剪贴板", "Copy to clipboard"),
            Action::SaveToFile => tr(lang, "保存到文件", "Save to file"),
            Action::PrevCapture => tr(lang, "上一张历史截图", "Previous capture"),
            Action::NextCapture => tr(lang, "下一张历史截图", "Next capture"),
            Action::HistoryPanel => tr(lang, "历史面板", "History panel"),
            Action::CaptureFullScreen => tr(lang, "截全屏", "Capture full screen"),
            Action::Eyedropper => tr(lang, "取色器", "Eyedropper"),
            Action::EditSelectedImage => tr(lang, "编辑选中图片", "Edit selected image"),
            Action::UploadFile => tr(lang, "上传文件", "Upload file"),
            Action::EditClipboardImage => tr(lang, "编辑剪贴板图片", "Edit clipboard image"),
            Action::QuickPin => tr(lang, "快捷钉图", "Quick pin"),
            Action::PinSelectedImage => tr(lang, "钉起选中的图片", "Pin selected image"),
            Action::PinCurrentOrClipboard => {
                tr(lang, "钉起当前或剪贴板图片", "Pin current or clipboard image")
            }
            Action::Ocr => tr(lang, "文字识别", "OCR"),
            Action::CopyImageText => tr(lang, "复制图中文字", "Copy text in image"),
            Action::TranslateCapture => tr(lang, "截图翻译", "Translate capture"),
            Action::Record => tr(lang, "录制", "Record"),
            Action::MergeImages => tr(lang, "合并图片", "Merge images"),
            Action::PinClipboardText => tr(lang, "钉起剪贴板文本", "Pin clipboard text"),
            Action::Undo => tr(lang, "撤销", "Undo"),
            Action::Redo => tr(lang, "重做", "Redo"),
            Action::DeleteSelected => tr(lang, "删除选中标注", "Delete selected"),
        }
    }
}

/// 默认绑定。
///
/// 前 5 条是 padada 出厂值（双击 ⌘ 截图/复制、⌘S、逗号/句号翻历史）；
/// 其余是 Windows 版补齐的默认值：参考 Snipaste / Flameshot / ShareX 与 macOS
/// 截图键位（⌘⇧3/4/5），统一用 Ctrl+Shift+数字 —— 浏览器/IDE 的
/// Ctrl+Shift+字母 太常用，注册成全局热键会抢别人的键。
pub fn default_bindings() -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    let dbl_cmd = Trigger::DoubleMod(MOD_META).to_id();
    let key = |mods: u8, c: char| Trigger::Key { mods, key: Key::Char(c) }.to_id();
    let cmd_shift = MOD_META | MOD_SHIFT;

    // ---- padada 出厂 ----
    m.insert(Action::Capture.id().to_string(), dbl_cmd);
    // 复制不再默认占用双击修饰键：双击 Ctrl 只负责截图。
    m.insert(Action::CopyToClipboard.id().to_string(), String::new());
    m.insert(Action::SaveToFile.id().to_string(), key(MOD_META, 's'));
    m.insert(Action::PrevCapture.id().to_string(), key(0, ','));
    m.insert(Action::NextCapture.id().to_string(), key(0, '.'));

    // ---- 全局（Ctrl+Shift+数字）----
    m.insert(Action::CaptureFullScreen.id().to_string(), key(cmd_shift, '3'));
    m.insert(Action::QuickPin.id().to_string(), key(cmd_shift, '4'));
    m.insert(Action::Record.id().to_string(), key(cmd_shift, '5'));
    m.insert(Action::HistoryPanel.id().to_string(), key(cmd_shift, '6'));
    m.insert(Action::UploadFile.id().to_string(), key(cmd_shift, '7'));
    m.insert(Action::MergeImages.id().to_string(), key(cmd_shift, '8'));
    m.insert(Action::CopyImageText.id().to_string(), key(cmd_shift, '9'));
    m.insert(Action::EditClipboardImage.id().to_string(), key(cmd_shift, '0'));
    m.insert(Action::Ocr.id().to_string(), key(cmd_shift, '1'));
    m.insert(Action::TranslateCapture.id().to_string(), key(cmd_shift, '2'));

    // ---- 仅编辑器 ----
    m.insert(Action::PinSelectedImage.id().to_string(), key(MOD_META, 'p'));
    m.insert(Action::Eyedropper.id().to_string(), key(cmd_shift, 'i'));
    m.insert(Action::Undo.id().to_string(), key(MOD_META, 'z'));
    m.insert(Action::Redo.id().to_string(), key(MOD_META | MOD_SHIFT, 'z'));
    m.insert(
        Action::DeleteSelected.id().to_string(),
        Trigger::Key { mods: 0, key: Key::Delete }.to_id(),
    );

    m
}
/// 展示某个动作当前绑定。`None` = 未设置/清空，调用方不要再回落到默认值。
/// 只有 map 里完全没有这个 id（老配置迁移前）才用默认绑定补一次。
pub fn binding_label(
    shortcuts: &BTreeMap<String, String>,
    action: Action,
    lang: Lang,
    mac: bool,
) -> Option<String> {
    let default_raw = if shortcuts.contains_key(action.id()) {
        None
    } else {
        default_bindings().remove(action.id())
    };
    let raw = match shortcuts.get(action.id()) {
        Some(raw) => raw.as_str(),
        None => default_raw.as_deref()?,
    };
    Trigger::parse(raw).map(|t| t.label_platform(lang, mac))
}
