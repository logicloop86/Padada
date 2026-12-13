//! 键位、触发方式与它们的中文标签 / 序列化文本。

use crate::i18n::{tr, Lang};

pub const MOD_CTRL: u8 = 1;
pub const MOD_ALT: u8 = 2;
pub const MOD_SHIFT: u8 = 4;
/// macOS 的 ⌘ / Windows 的 Win 键
pub const MOD_META: u8 = 8;
/// Windows 键（Super）。macOS 不使用。
pub const MOD_WIN: u8 = 16;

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
    /// 双击某个修饰键（padada 默认的截图/复制都是「双击 ⌘」）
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
                if mods & MOD_WIN != 0 {
                    prefix.push_str("win+");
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
                "win" | "super" => mods |= MOD_WIN,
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
                if mods & MOD_WIN != 0 {
                    out.push('⊞');
                }
                if mods & MOD_META != 0 {
                    out.push('⌘');
                }
                out.push_str(&key_glyph(key));
                out
            }
        }
    }

    /// 按平台渲染键位：macOS 用 ⌃⌥⇧⌘、Windows 用 Ctrl/Alt/Shift/Win。
    ///
    /// UI 只传「是否 macOS」（由平台层注入），core 不写平台判断。
    pub fn label_platform(self, lang: Lang, mac: bool) -> String {
        if mac {
            return self.label(lang);
        }
        match self {
            Trigger::DoubleMod(m) => format!(
                "{} {}",
                tr(lang, "双击", "Double"),
                win_mod_name(m)
            ),
            Trigger::Key { mods, key } => {
                let mut parts: Vec<&str> = Vec::new();
                // Windows 没有 ⌘：平台热键层把 MOD_META 映射为 Ctrl（见 win/hotkey），
                // 这里显示也必须一致，否则界面写 Win、实际按 Ctrl。
                if mods & (MOD_CTRL | MOD_META) != 0 {
                    parts.push("Ctrl");
                }
                if mods & MOD_ALT != 0 {
                    parts.push("Alt");
                }
                if mods & MOD_SHIFT != 0 {
                    parts.push("Shift");
                }
                if mods & MOD_WIN != 0 {
                    parts.push("Win");
                }
                let mut out = String::new();
                for p in parts {
                    out.push_str(p);
                    out.push_str(" + ");
                }
                out.push_str(&win_key_glyph(key));
                out
            }
        }
    }

    /// 紧凑键帽（工具栏角标用）：Windows 不出现 ⌘，且长度受控。
    ///
    /// macOS 沿用原 glyph；Windows 用 `^` Ctrl、`!` Alt、`+` Shift，如 `^Z`、`+^6`。
    pub fn label_compact(self, lang: Lang, mac: bool) -> String {
        if mac {
            return self.label(lang);
        }
        match self {
            Trigger::DoubleMod(m) => win_mod_name(m).to_owned(),
            Trigger::Key { mods, key } => {
                let mut out = String::new();
                if mods & (MOD_CTRL | MOD_META) != 0 {
                    out.push('^');
                }
                if mods & MOD_ALT != 0 {
                    out.push('!');
                }
                if mods & MOD_SHIFT != 0 {
                    out.push('+');
                }
                if mods & MOD_WIN != 0 {
                    out.push('⊞');
                }
                out.push_str(&win_key_glyph(key));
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
        MOD_WIN => "win",
        _ => "meta",
    }
}

fn parse_mod_token(s: &str) -> Option<u8> {
    Some(match s {
        "ctrl" => MOD_CTRL,
        "alt" => MOD_ALT,
        "shift" => MOD_SHIFT,
        "meta" | "cmd" => MOD_META,
        "win" | "super" => MOD_WIN,
        _ => return None,
    })
}

fn mod_glyphs(m: u8, _lang: Lang) -> &'static str {
    match m {
        MOD_CTRL => "⌃",
        MOD_ALT => "⌥",
        MOD_SHIFT => "⇧",
        MOD_WIN => "⊞",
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

fn win_mod_name(m: u8) -> &'static str {
    match m {
        MOD_CTRL | MOD_META => "Ctrl",
        MOD_ALT => "Alt",
        MOD_SHIFT => "Shift",
        MOD_WIN => "Win",
        _ => "Ctrl",
    }
}

fn win_key_glyph(k: Key) -> String {
    match k {
        Key::Char(',') => ",".into(),
        Key::Char('.') => ".".into(),
        Key::Char(c) => c.to_uppercase().to_string(),
        Key::F(n) => format!("F{n}"),
        Key::Left => "←".into(),
        Key::Right => "→".into(),
        Key::Up => "↑".into(),
        Key::Down => "↓".into(),
        Key::Space => "Space".into(),
        Key::Enter => "Enter".into(),
        Key::Escape => "Esc".into(),
        Key::Tab => "Tab".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Del".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PageUp".into(),
        Key::PageDown => "PageDown".into(),
    }
}

#[cfg(test)]
mod platform_label_tests {
    use super::*;

    #[test]
    fn windows_labels_use_ctrl_and_space() {
        let t = Trigger::Key { mods: MOD_CTRL, key: Key::Char('s') };
        assert_eq!(t.label_platform(Lang::En, false), "Ctrl + S");
        let space = Trigger::Key { mods: 0, key: Key::Space };
        assert_eq!(space.label_platform(Lang::En, false), "Space");
        assert!(Trigger::DoubleMod(MOD_CTRL)
            .label_platform(Lang::En, false)
            .contains("Ctrl"));
        assert_eq!(t.label_platform(Lang::En, true), "⌃s");
        assert_eq!(t.label_compact(Lang::En, false), "^S");
        assert!(!t.label_compact(Lang::En, false).contains('⌘'));
    }
}
