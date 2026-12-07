//! 主题校验：色值不变式与换肤解析。

use egui::Color32;

use super::*;

#[test]
fn hex_parsing() {
    assert_eq!(parse_hex("#FF453A"), Some(Color32::from_rgb(0xFF, 0x45, 0x3A)));
    assert_eq!(parse_hex("f00"), Some(Color32::from_rgb(0xFF, 0x00, 0x00)));
    assert_eq!(parse_hex("#zzzzzz"), None);
}

#[test]
fn json_overrides_base() {
    let p = palette_from_json(r##"{"base":"light","colors":{"card_bg":"#123456"}}"##).unwrap();
    assert_eq!(p.card_bg, Color32::from_rgb(0x12, 0x34, 0x56));
    // 未覆盖的字段保持 light 底子
    assert_eq!(p.window_bg, Palette::light().window_bg);
}

#[test]
fn unknown_key_is_error() {
    assert!(palette_from_json(r##"{"colors":{"nope":"#000000"}}"##).is_err());
}

#[test]
fn switching_palette_is_visible_everywhere() {
    let before = text();
    set_palette(Palette::light());
    assert_eq!(text(), Palette::light().text);
    set_palette(Palette::dark());
    assert_eq!(text(), before);
}

// ===================== 校验 =====================
//
// 这几条不变式是"证明"而不是"提醒"：任何一次改色只要破坏它们，
// `cargo test` 直接红，不需要等到截图被人看出来。



/// `Color32` 内部是**预乘**存储，任一通道不得超过 alpha。
///
/// 为什么必须测：`from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 0x1E)` 这种写法
/// 合法编译、看着像"12% 白"，实际含义是"每一通道都加满白"，
/// 画到深色底上就是一块**纯白不透明**。侧栏 hover 白底就是这么来的。
/// 这类错误肉眼在代码里几乎不可见，只能靠机器兜。
#[test]
fn premultiplied_channels_never_exceed_alpha() {
    for (name, c) in all_colors() {
        let a = c.a();
        assert!(
            c.r() <= a && c.g() <= a && c.b() <= a,
            "色值 `{name}` 的预乘通道超过 alpha：{c:?}（alpha={a}）。\
             若想要「a/255 的白色提亮」，用 from_rgba_unmultiplied。"
        );
    }
}

/// 半透明色必须真的半透明：全不透明的"hover 高亮"等于盖住底下的内容。
#[test]
fn hover_layers_are_translucent() {
    for (name, c) in [
        ("tile_hover", tile_hover()),
        ("tile_active", tile_active()),
        ("tile_chip", tile_chip()),
        ("icon_chip", icon_chip()),
    ] {
        assert!(c.a() < 255, "`{name}` 应当半透明，当前 alpha={}", c.a());
        assert!(c.a() > 0, "`{name}` 完全透明，等于没有效果");
    }
}

/// 两套内置皮肤都要满足上面两条（宏只跑当前 palette，故逐个切一遍）。
#[test]
fn both_skins_satisfy_invariants() {
    for base in ["dark", "light"] {
        apply_skin(base).expect("内置皮肤必须可应用");
        for (name, c) in all_colors() {
            let a = c.a();
            assert!(
                c.r() <= a && c.g() <= a && c.b() <= a,
                "`{base}` 皮肤里 `{name}` 预乘通道超过 alpha：{c:?}"
            );
        }
    }
    apply_skin("dark").expect("恢复深色");
}
