//! 快捷键的动作表、序列化与默认绑定测试。

use crate::i18n::Lang;

use super::*;


#[test]
fn 动作数量与_padada_一致() {
    assert_eq!(Action::ALL.len(), 23);
    // id 必须唯一，否则落盘会互相覆盖
    let mut ids: Vec<&str> = Action::ALL.iter().map(|a| a.id()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 23);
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
    assert_eq!(d.len(), 20);
    assert_eq!(d.get("capture").map(|s| s.as_str()), Some("double:meta"));
    assert_eq!(d.get("save_to_file").map(|s| s.as_str()), Some("cmd+s"));
    assert_eq!(d.get("next_capture").map(|s| s.as_str()), Some("."));
    // 全局补充：Ctrl+Shift+数字（落盘顺序 shift+cmd）
    assert_eq!(d.get("capture_full_screen").map(|s| s.as_str()), Some("shift+cmd+3"));
    assert_eq!(d.get("ocr").map(|s| s.as_str()), Some("shift+cmd+1"));
    assert_eq!(d.get("record").map(|s| s.as_str()), Some("shift+cmd+5"));
    // 编辑器内
    assert_eq!(d.get("pin_selected_image").map(|s| s.as_str()), Some("cmd+p"));
    assert_eq!(d.get("eyedropper").map(|s| s.as_str()), Some("shift+cmd+i"));
    assert_eq!(d.get("undo").map(|s| s.as_str()), Some("cmd+z"));
    assert_eq!(d.get("redo").map(|s| s.as_str()), Some("shift+cmd+z"));
    assert_eq!(d.get("delete_selected").map(|s| s.as_str()), Some("delete"));
}

#[test]
fn 标签可读() {
    let t = Trigger::Key { mods: MOD_SHIFT | MOD_META, key: Key::Char('4') };
    assert_eq!(t.label(Lang::Zh), "⇧⌘4");
    assert_eq!(Trigger::DoubleMod(MOD_META).label(Lang::Zh), "双击 ⌘");
}

#[test]
fn win_double_modifier_round_trips() {
    use super::*;
    let trigger = Trigger::DoubleMod(MOD_WIN);
    assert_eq!(trigger.to_id(), "double:win");
    assert_eq!(Trigger::parse("double:win"), Some(trigger));
}
#[test]
fn cleared_binding_has_no_label_and_is_not_replaced_by_default() {
    let mut m = crate::shortcut::default_bindings();
    m.insert(Action::Capture.id().to_owned(), "f1".to_owned());
    assert_eq!(
        crate::shortcut::binding_label(&m, Action::Capture, Lang::Zh, false).as_deref(),
        Some("F1")
    );
    m.insert(Action::Capture.id().to_owned(), String::new());
    assert!(crate::shortcut::binding_label(&m, Action::Capture, Lang::Zh, false).is_none());
    m.remove(Action::Capture.id());
    assert_eq!(
        crate::shortcut::binding_label(&m, Action::Capture, Lang::Zh, false).as_deref(),
        Some("双击 Ctrl")
    );
}
