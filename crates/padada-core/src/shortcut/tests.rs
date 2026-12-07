//! 快捷键的动作表、序列化与默认绑定测试。

use crate::i18n::Lang;

use super::*;


#[test]
fn 动作数量与_padada_一致() {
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
