//! 快捷键：平台无关的按键描述、序列化文本与默认绑定。
//!
//! 这一层不依赖 egui，也不碰操作系统：只描述「哪个动作绑了哪些键」。
//! 真正把物理按键翻译成 `Trigger` 的活在 `capcap-ui::keymap`（读 egui 事件）
//! 与各平台的 `hotkey` 后端（读系统全局按键）里，两边翻译结果都收敛到这个类型，
//! 因此不存在「Windows 存一套格式、macOS 存另一套」的重复代码。

use std::collections::BTreeMap;

use crate::i18n::{tr, Lang};

pub const MOD_CTRL: u8 = 1;
pub const MOD_ALT: u8 = 2;
pub const MOD_SHIFT: u8 = 4;
/// macOS 的 ⌘ / Windows 的 Win 键
pub const MOD_META: u8 = 8;

/// 键位。只列截图工具真正用得上的键，不做全键盘枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    F(u8),
    Left,
    Right,
    Up,
    Down,
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// 修饰键 + 主键
    Key { mods: u8, key: Key },
    /// 双击某个修饰键（capcap 默认的截图/复制都是「双击 ⌘」）
    DoubleMod(u8),
}

impl Trigger {
    /// 落盘用的稳定文本：`cmd+s`、`shift+cmd+4`、`double:meta`。
    pub fn to_id(self) -> String {
        match self {
            Trigger::DoubleMod(m) => format!("double:{}", mod_token(m)),
            Trigger::Key { mods, key } => {
                let mut prefix = String::new();
                if mods & MOD_CTRL != 0 {
                    prefix.push_str("ctrl+");
                }
                if mods & MOD_ALT != 0 {
                    prefix.push_str("alt+");
                }
                if mods & MOD_SHIFT != 0 {
                    prefix.push_str("shift+");
                }
                if mods & MOD_META != 0 {
                    prefix.push_str("cmd+");
                }
                format!("{}{}", prefix, key_token(key))
            }
        }
    }

    pub fn parse(s: &str) -> Option<Trigger> {
        if let Some(rest) = s.strip_prefix("double:") {
            let m = parse_mod_token(rest)?;
            return Some(Trigger::DoubleMod(m));
        }
        let mut mods = 0u8;
        let mut key: Option<Key> = None;
        for part in s.split('+') {
            match part {
                "ctrl" => mods |= MOD_CTRL,
                "alt" => mods |= MOD_ALT,
                "shift" => mods |= MOD_SHIFT,
                "cmd" | "meta" => mods |= MOD_META,
                other => key = parse_key_token(other),
            }
        }
        key.map(|key| Trigger::Key { mods, key })
    }

    /// 界面上显示的快捷键文本（macOS 风格：⌃⌥⇧⌘）。
    pub fn label(self, lang: Lang) -> String {
        match self {
            Trigger::DoubleMod(m) => format!(
                "{} {}",
                tr(lang, "双击", "Double"),
                mod_glyphs(m, lang)
            ),
            Trigger::Key { mods, key } => {
                let mut out = String::new();
                if mods & MOD_CTRL != 0 {
                    out.push('⌃');
                }
                if mods & MOD_ALT != 0 {
                    out.push('⌥');
                }
                if mods & MOD_SHIFT != 0 {
                    out.push('⇧');
                }
                if mods & MOD_META != 0 {
                    out.push('⌘');
                }
                out.push_str(&key_glyph(key));
                out
            }
        }
    }

    /// 是否与另一个绑定冲突（同键同修饰）。
    pub fn same_chord(self, other: Trigger) -> bool {
        self == other
    }
}

fn mod_token(m: u8) -> &'static str {
    match m {
        MOD_CTRL => "ctrl",
        MOD_ALT => "alt",
        MOD_SHIFT => "shift",
        _ => "meta",
    }
}

fn parse_mod_token(s: &str) -> Option<u8> {
    Some(match s {
        "ctrl" => MOD_CTRL,
        "alt" => MOD_ALT,
        "shift" => MOD_SHIFT,
        "meta" | "cmd" => MOD_META,
        _ => return None,
    })
}

fn mod_glyphs(m: u8, _lang: Lang) -> &'static str {
    match m {
        MOD_CTRL => "⌃",
        MOD_ALT => "⌥",
        MOD_SHIFT => "⇧",
        _ => "⌘",
    }
}

fn key_token(k: Key) -> String {
    match k {
        Key::Char(c) => c.to_ascii_lowercase().to_string(),
        Key::F(n) => format!("f{}", n),
        Key::Left => "left".into(),
        Key::Right => "right".into(),
        Key::Up => "up".into(),
        Key::Down => "down".into(),
        Key::Space => "space".into(),
        Key::Enter => "enter".into(),
        Key::Escape => "esc".into(),
        Key::Tab => "tab".into(),
        Key::Backspace => "backspace".into(),
        Key::Delete => "delete".into(),
        Key::Home => "home".into(),
        Key::End => "end".into(),
        Key::PageUp => "pgup".into(),
        Key::PageDown => "pgdn".into(),
    }
}

fn parse_key_token(s: &str) -> Option<Key> {
    let mut chars = s.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_graphic() {
            return Some(Key::Char(c.to_ascii_uppercase()));
        }
    }
    if let Some(n) = s.strip_prefix('f') {
        if let Ok(v) = n.parse::<u8>() {
            if (1..=12).contains(&v) {
                return Some(Key::F(v));
            }
        }
    }
    Some(match s {
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "space" => Key::Space,
        "enter" | "return" => Key::Enter,
        "esc" | "escape" => Key::Escape,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "home" => Key::Home,
        "end" => Key::End,
        "pgup" | "pageup" => Key::PageUp,
        "pgdn" | "pagedown" => Key::PageDown,
        _ => return None,
    })
}

fn key_glyph(k: Key) -> String {
    match k {
        Key::Char(',') => "，".into(),
        Key::Char('.') => "。".into(),
        Key::Char(c) => c.to_string(),
        Key::F(n) => format!("F{}", n),
        Key::Left => "←".into(),
        Key::Right => "→".into(),
        Key::Up => "↑".into(),
        Key::Down => "↓".into(),
        Key::Space => "空格".into(),
        Key::Enter => "↩".into(),
        Key::Escape => "⎋".into(),
        Key::Tab => "⇥".into(),
        Key::Backspace => "⌫".into(),
        Key::Delete => "⌦".into(),
        Key::Home => "↖".into(),
        Key::End => "↘".into(),
        Key::PageUp => "⇞".into(),
        Key::PageDown => "⇟".into(),
    }
}

/// 可绑定快捷键的动作。顺序即为设置页的行顺序，必须与 capcap 一致。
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
}

impl Action {
    pub const ALL: [Action; 20] = [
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
    ];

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
        }
    }
}

/// 默认绑定：与 capcap 出厂状态一致（只有前 5 条有值）。
pub fn default_bindings() -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    let dbl_cmd = Trigger::DoubleMod(MOD_META).to_id();
    m.insert(Action::Capture.id().to_string(), dbl_cmd.clone());
    m.insert(Action::CopyToClipboard.id().to_string(), dbl_cmd);
    m.insert(
        Action::SaveToFile.id().to_string(),
        Trigger::Key {
            mods: MOD_META,
            key: Key::Char('S'),
        }
        .to_id(),
    );
    m.insert(
        Action::PrevCapture.id().to_string(),
        Trigger::Key {
            mods: 0,
            key: Key::Char(','),
        }
        .to_id(),
    );
    m.insert(
        Action::NextCapture.id().to_string(),
        Trigger::Key {
            mods: 0,
            key: Key::Char('.'),
        }
        .to_id(),
    );
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 动作数量与_capcap_一致() {
        assert_eq!(Action::ALL.len(), 20);
        // id 必须唯一，否则落盘会互相覆盖
        let mut ids: Vec<&str> = Action::ALL.iter().map(|a| a.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 20);
    }

    #[test]
    fn 绑定文本可以往返() {
        for t in [
            Trigger::DoubleMod(MOD_META),
            Trigger::Key { mods: MOD_META, key: Key::Char('S') },
            Trigger::Key { mods: MOD_SHIFT | MOD_META, key: Key::Char('4') },
            Trigger::Key { mods: 0, key: Key::Char(',') },
            Trigger::Key { mods: MOD_CTRL, key: Key::F(5) },
            Trigger::Key { mods: 0, key: Key::PageUp },
        ] {
            let id = t.to_id();
            assert_eq!(Trigger::parse(&id), Some(t), "往返失败: {}", id);
        }
    }

    #[test]
    fn 默认绑定与出厂一致() {
        let d = default_bindings();
        assert_eq!(d.len(), 5);
        assert_eq!(
            d.get("capture").map(|s| s.as_str()),
            Some("double:meta")
        );
        assert_eq!(d.get("save_to_file").map(|s| s.as_str()), Some("cmd+s"));
        assert_eq!(d.get("next_capture").map(|s| s.as_str()), Some("."));
    }

    #[test]
    fn 标签可读() {
        let t = Trigger::Key { mods: MOD_SHIFT | MOD_META, key: Key::Char('4') };
        assert_eq!(t.label(Lang::Zh), "⇧⌘4");
        assert_eq!(Trigger::DoubleMod(MOD_META).label(Lang::Zh), "双击 ⌘");
    }
}
