//! 按键翻译：egui 事件 → `core::shortcut::Trigger`。
//!
//! 全项目只有这里做「egui 键位 ↔ 自有键位」的转换，别处一律用 `shortcut::Key`。
//! 平台全局热键后端（`platform::win::hotkey` / `platform::macos::hotkey`）产出的
//! 也是同一个 `Trigger`，因此快捷键的存储格式与显示逻辑不存在第二份实现。

use capcap_core::shortcut::{Key, Trigger, MOD_ALT, MOD_CTRL, MOD_META, MOD_SHIFT};
use egui::{Context, Event, Key as EKey, Modifiers};

/// 录制过程的结论。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recorded {
    /// 本帧没有可用输入
    None,
    /// Esc：放弃录制
    Cancel,
    /// Backspace / Delete：清空该动作的绑定
    Clear,
    /// 录到了
    Set(Trigger),
}

pub fn mods_of(m: Modifiers) -> u8 {
    let mut out = 0u8;
    // macOS 上 command 即为 ⌘；Windows 上对应 Win 键
    if m.command {
        out |= MOD_META;
    }
    if m.ctrl {
        out |= MOD_CTRL;
    }
    if m.alt {
        out |= MOD_ALT;
    }
    if m.shift {
        out |= MOD_SHIFT;
    }
    out
}

pub fn key_of(k: EKey) -> Option<Key> {
    Some(match k {
        EKey::ArrowLeft => Key::Left,
        EKey::ArrowRight => Key::Right,
        EKey::ArrowUp => Key::Up,
        EKey::ArrowDown => Key::Down,
        EKey::Space => Key::Space,
        EKey::Enter => Key::Enter,
        EKey::Escape => Key::Escape,
        EKey::Tab => Key::Tab,
        EKey::Backspace => Key::Backspace,
        EKey::Delete => Key::Delete,
        EKey::Home => Key::Home,
        EKey::End => Key::End,
        EKey::PageUp => Key::PageUp,
        EKey::PageDown => Key::PageDown,
        EKey::Comma => Key::Char(','),
        EKey::Period => Key::Char('.'),
        EKey::Slash => Key::Char('/'),
        EKey::Semicolon => Key::Char(';'),
        EKey::Quote => Key::Char('\''),
        EKey::Backtick => Key::Char('`'),
        EKey::Minus => Key::Char('-'),
        EKey::Equals => Key::Char('='),
        EKey::OpenBracket => Key::Char('['),
        EKey::CloseBracket => Key::Char(']'),
        EKey::Backslash => Key::Char('\\'),
        EKey::Num0 => Key::Char('0'),
        EKey::Num1 => Key::Char('1'),
        EKey::Num2 => Key::Char('2'),
        EKey::Num3 => Key::Char('3'),
        EKey::Num4 => Key::Char('4'),
        EKey::Num5 => Key::Char('5'),
        EKey::Num6 => Key::Char('6'),
        EKey::Num7 => Key::Char('7'),
        EKey::Num8 => Key::Char('8'),
        EKey::Num9 => Key::Char('9'),
        EKey::A => Key::Char('A'),
        EKey::B => Key::Char('B'),
        EKey::C => Key::Char('C'),
        EKey::D => Key::Char('D'),
        EKey::E => Key::Char('E'),
        EKey::F => Key::Char('F'),
        EKey::G => Key::Char('G'),
        EKey::H => Key::Char('H'),
        EKey::I => Key::Char('I'),
        EKey::J => Key::Char('J'),
        EKey::K => Key::Char('K'),
        EKey::L => Key::Char('L'),
        EKey::M => Key::Char('M'),
        EKey::N => Key::Char('N'),
        EKey::O => Key::Char('O'),
        EKey::P => Key::Char('P'),
        EKey::Q => Key::Char('Q'),
        EKey::R => Key::Char('R'),
        EKey::S => Key::Char('S'),
        EKey::T => Key::Char('T'),
        EKey::U => Key::Char('U'),
        EKey::V => Key::Char('V'),
        EKey::W => Key::Char('W'),
        EKey::X => Key::Char('X'),
        EKey::Y => Key::Char('Y'),
        EKey::Z => Key::Char('Z'),
        EKey::F1 => Key::F(1),
        EKey::F2 => Key::F(2),
        EKey::F3 => Key::F(3),
        EKey::F4 => Key::F(4),
        EKey::F5 => Key::F(5),
        EKey::F6 => Key::F(6),
        EKey::F7 => Key::F(7),
        EKey::F8 => Key::F(8),
        EKey::F9 => Key::F(9),
        EKey::F10 => Key::F(10),
        EKey::F11 => Key::F(11),
        EKey::F12 => Key::F(12),
        _ => return None,
    })
}

/// 本帧是否按下了某个绑定。
///
/// 只处理「修饰键 + 主键」；双击修饰键没有 egui Key 事件，由平台层全局热键负责。
/// Windows 上 egui 把 Ctrl 同时报成 command 与 ctrl，所以这里把 META 与 CTRL
/// 归一成同一个"主修饰键"，避免录出来的组合键匹配不上。
pub fn pressed(ctx: &Context, trigger: Trigger) -> bool {
    let Trigger::Key { mods, key } = trigger else {
        return false;
    };
    let events = ctx.input(|i| i.events.clone());
    events.iter().any(|ev| {
        if let Event::Key {
            key: pressed_key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = ev
        {
            key_of(*pressed_key) == Some(key) && normalize_mods(mods_of(*modifiers)) == normalize_mods(mods)
        } else {
            false
        }
    })
}

/// 主修饰键归一：Ctrl 与 ⌘ 在 Windows 上是同一个物理键。
fn normalize_mods(mods: u8) -> u8 {
    if mods & (MOD_META | MOD_CTRL) != 0 {
        (mods & !(MOD_META | MOD_CTRL)) | MOD_META
    } else {
        mods
    }
}

/// 从本帧输入里取录制结果。只在「正在录制」时调用。
pub fn recorded(ctx: &Context) -> Recorded {
    let events = ctx.input(|i| i.events.clone());
    for ev in events {
        if let Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = ev
        {
            let mods = mods_of(modifiers);
            if key == EKey::Escape && mods == 0 {
                return Recorded::Cancel;
            }
            if (key == EKey::Backspace || key == EKey::Delete) && mods == 0 {
                return Recorded::Clear;
            }
            // 单独按修饰键不会被 egui 报成 Key 事件，因此这里录到的
            // 一定是「修饰键 + 主键」组合；「双击修饰键」要靠平台按键钩子，
            // 见 docs/FEATURES.md 的待办。
            if let Some(k) = key_of(key) {
                return Recorded::Set(Trigger::Key { mods, key: k });
            }
        }
    }
    Recorded::None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 修饰键映射不串位() {
        let m = Modifiers {
            alt: true,
            ctrl: false,
            shift: true,
            mac_cmd: false,
            command: true,
        };
        assert_eq!(mods_of(m), MOD_ALT | MOD_SHIFT | MOD_META);
    }

    /// 用真实的 egui 输入通道验证录制逻辑，而不是靠手点。
    fn press(key: EKey, modifiers: Modifiers) -> Context {
        let ctx = Context::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
        // 只开一帧不结帧：结帧会要求默认纹理已上传，测试环境没有 GPU 上下文
        ctx.begin_pass(raw);
        ctx
    }

    #[test]
    fn 录制到组合键() {
        let ctx = press(EKey::S, Modifiers::COMMAND);
        assert_eq!(
            recorded(&ctx),
            Recorded::Set(Trigger::Key {
                mods: MOD_META,
                key: Key::Char('S')
            })
        );
    }

    #[test]
    fn esc_放弃_退格清空() {
        assert_eq!(recorded(&press(EKey::Escape, Modifiers::NONE)), Recorded::Cancel);
        assert_eq!(
            recorded(&press(EKey::Backspace, Modifiers::NONE)),
            Recorded::Clear
        );
    }

    #[test]
    fn 字母与大写一致() {
        assert_eq!(key_of(EKey::S), Some(Key::Char('S')));
        assert_eq!(key_of(EKey::Comma), Some(Key::Char(',')));
        assert_eq!(key_of(EKey::F5), Some(Key::F(5)));
    }
}
