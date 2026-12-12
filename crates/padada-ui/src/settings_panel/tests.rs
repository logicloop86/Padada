//! 设置侧栏的顺序与 id 反查。

use super::SettingsTab;

#[test]
fn 侧栏十二项与_原版_顺序一致() {
    assert_eq!(SettingsTab::ALL.len(), 12);
    assert_eq!(
        SettingsTab::ALL,
        [
            SettingsTab::General,
            SettingsTab::Shortcuts,
            SettingsTab::Toolbar,
            SettingsTab::Capture,
            SettingsTab::Recording,
            SettingsTab::History,
            SettingsTab::Files,
            SettingsTab::ImageHost,
            SettingsTab::Ocr,
            SettingsTab::Translate,
            SettingsTab::Permission,
            SettingsTab::About,
        ]
    );
    // 四组：基础 / 捕捉与录制 / 历史与输出 / 扩展与系统。
    assert!(SettingsTab::General.starts_group());
    assert!(SettingsTab::Capture.starts_group());
    assert!(SettingsTab::History.starts_group());
    assert!(SettingsTab::Ocr.starts_group());
    assert!(!SettingsTab::Recording.starts_group());
    assert!(!SettingsTab::ImageHost.starts_group());
    assert!(!SettingsTab::Permission.starts_group());
    assert_eq!(SettingsTab::ALL.iter().filter(|t| t.starts_group()).count(), 4);
}

#[test]
fn 每个页面的_id_都能反查() {
    for t in SettingsTab::ALL {
        assert_eq!(SettingsTab::from_id(t.id()), Some(t));
    }
    assert_eq!(SettingsTab::from_id("nope"), None);
}
