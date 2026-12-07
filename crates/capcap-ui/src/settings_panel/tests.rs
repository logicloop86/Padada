//! 设置侧栏的顺序与 id 反查。

use super::SettingsTab;

#[test]
fn 侧栏条目与_capcap_一致() {
    assert_eq!(SettingsTab::ALL.len(), 12);
    // 分组首项：截图与贴图、图床，侧栏靠这两项额外留白
    assert!(SettingsTab::Capture.starts_group());
    assert!(SettingsTab::ImageHost.starts_group());
    assert_eq!(SettingsTab::ALL[0], SettingsTab::General);
    assert_eq!(SettingsTab::ALL[11], SettingsTab::About);
}

#[test]
fn 每个页面的_id_都能反查() {
    for t in SettingsTab::ALL {
        assert_eq!(SettingsTab::from_id(t.id()), Some(t));
    }
    assert_eq!(SettingsTab::from_id("nope"), None);
}
