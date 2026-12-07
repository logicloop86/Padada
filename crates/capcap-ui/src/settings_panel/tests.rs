//! 设置侧栏的顺序与 id 反查。

use super::SettingsTab;

#[test]
fn 侧栏只列出已经能用的页面() {
    assert_eq!(
        SettingsTab::MENU,
        [
            SettingsTab::General,
            SettingsTab::Shortcuts,
            SettingsTab::Toolbar,
            SettingsTab::Capture,
            SettingsTab::History,
            SettingsTab::Files,
            SettingsTab::About,
        ]
    );
    for hidden in [
        SettingsTab::Recording,
        SettingsTab::ImageHost,
        SettingsTab::Ocr,
        SettingsTab::Translate,
        SettingsTab::Permission,
    ] {
        assert!(!SettingsTab::MENU.contains(&hidden));
    }
    assert!(SettingsTab::Capture.starts_group());
    assert!(SettingsTab::About.starts_group());
    assert!(!SettingsTab::ImageHost.starts_group());
}

#[test]
fn 每个页面的_id_都能反查() {
    for t in SettingsTab::ALL {
        assert_eq!(SettingsTab::from_id(t.id()), Some(t));
    }
    assert_eq!(SettingsTab::from_id("nope"), None);
}
