//! 修饰键边沿、虚拟键码、轮询回退用的按键状态。
//!
//! 和消息循环分开，避免热键线程那一个文件把“怎么认一次按下”和“怎么等消息”缠在一起。

use windows_sys::Win32::Foundation::LPARAM;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MOD_ALT as W_MOD_ALT, MOD_CONTROL as W_MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT as W_MOD_SHIFT, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUTHEADER, RAWKEYBOARD, RID_INPUT, RIM_TYPEKEYBOARD,
};

use padada_core::shortcut::{Key, MOD_ALT, MOD_CTRL, MOD_META, MOD_SHIFT};

use super::RI_KEY_BREAK;

/// 左右键各占一位。逻辑修饰键从“全松开”变成“至少一侧按下”才算一次点按。
#[derive(Clone, Copy, Default)]
pub(super) struct ModBits {
    bits: [u8; 4],
}

impl ModBits {
    pub(super) fn down(&self, index: usize) -> bool {
        self.bits.get(index).copied().unwrap_or(0) != 0
    }

    /// `lparam` 是 `WM_INPUT` 的 `HRAWINPUT`。返回刚被按下的逻辑修饰键下标。
    pub(super) fn on_input(&mut self, lparam: LPARAM) -> Option<usize> {
        let Some((vkey, flags)) = read_vkey(lparam) else {
            return None;
        };
        let (index, bit) = mod_bit(vkey)?;
        let was = self.bits[index] != 0;
        if flags & RI_KEY_BREAK != 0 {
            self.bits[index] &= !bit;
        } else {
            self.bits[index] |= bit;
        }
        if !was && self.bits[index] != 0 {
            Some(index)
        } else {
            None
        }
    }
}

fn read_vkey(lparam: LPARAM) -> Option<(u16, u16)> {
    let handle = lparam as HRAWINPUT;
    let mut size = 0u32;
    let header = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    unsafe {
        GetRawInputData(handle, RID_INPUT, std::ptr::null_mut(), &mut size, header);
    }
    let need = header as usize + std::mem::size_of::<RAWKEYBOARD>();
    if (size as usize) < need || size > 2048 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let got = unsafe {
        GetRawInputData(handle, RID_INPUT, buf.as_mut_ptr().cast(), &mut size, header)
    };
    if got == u32::MAX || (got as usize) < need {
        return None;
    }
    let kind = u32::from_le_bytes(buf.get(0..4)?.try_into().ok()?);
    if kind != RIM_TYPEKEYBOARD {
        return None;
    }
    // RAWKEYBOARD 紧跟 RAWINPUTHEADER。用结构体读，避免把 Flags 和 VKey 的偏移写错。
    let kb = unsafe { buf.as_ptr().add(header as usize).cast::<RAWKEYBOARD>().read_unaligned() };
    Some((kb.VKey, kb.Flags))
}

/// 左右键的虚拟键码 → (逻辑修饰键下标, 位)。
///
/// 0 Ctrl，1 Alt，2 Shift，3 Win。通用 VK_CONTROL 不在这里：
/// Raw Input 给出的是左/右具体键，通用码再计一次会把一次按下算成两下。
fn mod_bit(vk: u16) -> Option<(usize, u8)> {
    Some(match vk as u32 {
        0xA2 => (0, 1),
        0xA3 => (0, 2),
        0xA4 => (1, 1),
        0xA5 => (1, 2),
        0xA0 => (2, 1),
        0xA1 => (2, 2),
        0x5B => (3, 1),
        0x5C => (3, 2),
        _ => return None,
    })
}

/// 四个逻辑修饰键：Ctrl / Alt / Shift / Win。Windows 上把 ⌘ 当作 Ctrl。
pub(super) fn logical_mod(m: u8) -> usize {
    if m & MOD_META != 0 {
        0
    } else if m & MOD_ALT != 0 {
        1
    } else if m & MOD_SHIFT != 0 {
        2
    } else {
        0
    }
}

pub(super) fn mod_down(i: usize) -> bool {
    let vk = match i {
        0 => VK_CONTROL,
        1 => VK_MENU,
        2 => VK_SHIFT,
        _ => VK_LWIN,
    };
    if unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 } {
        return true;
    }
    i == 3 && unsafe { (GetAsyncKeyState(VK_RWIN as i32) as u16 & 0x8000) != 0 }
}

pub(super) fn alt_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0 }
}

pub(super) fn win_mods(mods: u8) -> u32 {
    let mut out = MOD_NOREPEAT;
    if mods & MOD_ALT != 0 {
        out |= W_MOD_ALT;
    }
    if mods & MOD_CTRL != 0 {
        out |= W_MOD_CONTROL;
    }
    if mods & MOD_SHIFT != 0 {
        out |= W_MOD_SHIFT;
    }
    // MOD_META 在 macOS 是 ⌘；Windows 没有 ⌘，映射成 Ctrl，
    // 否则默认的「⌘S」会被注册成 Win+S，与系统搜索冲突。
    if mods & MOD_META != 0 {
        out |= W_MOD_CONTROL;
    }
    out
}

pub(super) fn vk_for(key: Key) -> Option<u32> {
    Some(match key {
        Key::Char(c) => match c.to_ascii_uppercase() {
            'A'..='Z' | '0'..='9' => c.to_ascii_uppercase() as u32,
            ',' => 0xBC,
            '.' => 0xBE,
            '/' => 0xBF,
            ';' => 0xBA,
            '\'' => 0xDE,
            '[' => 0xDB,
            ']' => 0xDD,
            '\\' => 0xDC,
            '-' => 0xBD,
            '=' => 0xBB,
            '`' => 0xC0,
            _ => return None,
        },
        Key::F(n) if (1..=12).contains(&n) => 0x70 + (n as u32 - 1),
        Key::Left => 0x25,
        Key::Up => 0x26,
        Key::Right => 0x27,
        Key::Down => 0x28,
        Key::Space => 0x20,
        Key::Enter => 0x0D,
        Key::Escape => 0x1B,
        Key::Tab => 0x09,
        Key::Backspace => 0x08,
        Key::Delete => 0x2E,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_edge_counts_once_per_logical_press() {
        let mut mods = ModBits::default();
        assert_eq!(mods.note_for_test(0xA2, false), Some(0));
        assert_eq!(mods.note_for_test(0xA2, false), None);
        assert_eq!(mods.note_for_test(0xA3, false), None);
        assert_eq!(mods.note_for_test(0xA2, true), None);
        assert_eq!(mods.note_for_test(0xA3, true), None);
        assert_eq!(mods.note_for_test(0xA3, false), Some(0));
        assert_eq!(mods.note_for_test(0xA4, false), Some(1));
    }

    impl ModBits {
        fn note_for_test(&mut self, vk: u16, up: bool) -> Option<usize> {
            let (index, bit) = mod_bit(vk)?;
            let was = self.bits[index] != 0;
            if up {
                self.bits[index] &= !bit;
            } else {
                self.bits[index] |= bit;
            }
            if !was && self.bits[index] != 0 {
                Some(index)
            } else {
                None
            }
        }
    }
}
