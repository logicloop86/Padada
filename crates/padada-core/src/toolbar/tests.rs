//! 工具栏布局的不变量与存取测试。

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
fn 出厂布局手型在主栏最前() {
    let l = ToolbarLayout::default_layout();
    assert_eq!(l.primary[0], ToolbarItem::MoveSelection);
    assert_eq!(l.primary[22], ToolbarItem::Redo);
}

#[test]
fn 旧出厂顺序把手型挪到最前_改过的顺序不动() {
    let mut old = ToolbarLayout::default_layout();
    old.remove(ToolbarItem::MoveSelection);
    old.primary.push(ToolbarItem::MoveSelection);
    assert_ne!(old.primary[0], ToolbarItem::MoveSelection);
    old.migrate_hand_to_front();
    assert_eq!(old, ToolbarLayout::default_layout());

    let mut custom = ToolbarLayout::default_layout();
    assert!(custom.move_to(ToolbarItem::Rectangle, Section::Hidden, 0));
    let before = custom.clone();
    custom.migrate_hand_to_front();
    assert_eq!(custom, before);
}

#[test]
fn 出厂布局的数量与_padada_实测一致() {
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
    // 主栏第 0 格拖回原位：落点按"移除后"的列表算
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
