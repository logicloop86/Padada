//! 主题校验：色值不变式、WCAG 对比度与换肤解析。

use egui::Color32;

use super::*;

/// 全局调色板是进程级状态；凡是读写它的测试串行执行，避免并行测试互相覆盖。
fn palette_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn hex_parsing() {
    assert_eq!(parse_hex("#FF453A"), Some(Color32::from_rgb(0xFF, 0x45, 0x3A)));
    assert_eq!(parse_hex("f00"), Some(Color32::from_rgb(0xFF, 0x00, 0x00)));
    assert_eq!(parse_hex("#zzzzzz"), None);
}

#[test]
fn json_overrides_base() {
    let p = palette_from_json(r##"{"base":"dark","colors":{"bg_card":"#123456"}}"##).unwrap();
    assert_eq!(p.bg_card, Color32::from_rgb(0x12, 0x34, 0x56));
    // 未覆盖的字段保持深色底子
    assert_eq!(p.bg_window, Palette::dark().bg_window);
}

#[test]
fn legacy_skin_keys_still_work() {
    let p = palette_from_json(r##"{"colors":{"card_bg":"#123456","text_dim":"#010203"}}"##).unwrap();
    assert_eq!(p.bg_card, Color32::from_rgb(0x12, 0x34, 0x56));
    assert_eq!(p.text_secondary, Color32::from_rgb(0x01, 0x02, 0x03));
}

#[test]
fn unknown_key_is_error() {
    assert!(palette_from_json(r##"{"colors":{"nope":"#000000"}}"##).is_err());
}

#[test]
fn switching_palette_is_visible_everywhere() {
    let _guard = palette_lock();
    let custom = Color32::from_rgb(0x01, 0x02, 0x03);
    let mut p = Palette::dark();
    p.text_primary = custom;
    set_palette(p);
    assert_eq!(text_primary(), custom);
    set_palette(Palette::dark());
    assert_eq!(text_primary(), Palette::dark().text_primary);
}

/// 浅色/跟随系统入口必须彻底消失：内置皮肤与 `apply_skin` 都只认深色。
#[test]
fn light_skin_is_not_available() {
    let _guard = palette_lock();
    for name in ["light", "浅色", "Light", "system", "System"] {
        assert!(builtin_palette(name).is_none(), "`{name}` 不应再有内置皮肤");
        assert!(apply_skin(name).is_err(), "`{name}` 不应能被应用");
    }
    assert!(builtin_palette("dark").is_some());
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
#[test]
fn premultiplied_channels_never_exceed_alpha() {
    let _guard = palette_lock();
    for (name, c) in all_colors() {
        let a = c.a();
        assert!(
            c.r() <= a && c.g() <= a && c.b() <= a,
            "色值 `{name}` 的预乘通道超过 alpha：{c:?}（alpha={a}）。\
             若想要「a/255 的白色提亮」，用 from_rgba_unmultiplied。"
        );
    }
}

/// 半透明 Token 必须真的半透明：全不透明的"hover 高亮"等于盖住底下的内容。
#[test]
fn hover_layers_are_translucent() {
    let _guard = palette_lock();
    for (name, c) in [
        ("tile_hover", tile_hover()),
        ("tile_active", tile_active()),
        ("accent_subtle", accent_subtle()),
        ("capture_tint", capture_tint()),
        ("bg_scrim", bg_scrim()),
        ("border_card", border_card()),
        ("scroll_thumb", scroll_thumb()),
    ] {
        assert!(c.a() < 255, "`{name}` 应当半透明，当前 alpha={}", c.a());
        assert!(c.a() > 0, "`{name}` 完全透明，等于没有效果");
    }
}

/// 深色皮肤（也是唯一皮肤）必须满足上面两条。
#[test]
fn dark_skin_satisfies_invariants() {
    let _guard = palette_lock();
    apply_skin("dark").expect("内置皮肤必须可应用");
    for (name, c) in all_colors() {
        let a = c.a();
        assert!(
            c.r() <= a && c.g() <= a && c.b() <= a,
            "深色皮肤里 `{name}` 预乘通道超过 alpha：{c:?}"
        );
    }
}

fn channel(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(c: Color32) -> f32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// 把半透明色按 alpha 叠到不透明底上，得到实际渲染色。
fn over(fg: Color32, bg: Color32) -> Color32 {
    let [r, g, b, a] = fg.to_srgba_unmultiplied();
    let t = a as f32 / 255.0;
    let f = |x: u8, y: u8| (x as f32 * t + y as f32 * (1.0 - t)).round() as u8;
    Color32::from_rgb(f(r, bg.r()), f(g, bg.g()), f(b, bg.b()))
}

/// WCAG AA：正文 ≥ 4.5:1，次要/图标/大号 ≥ 3.0:1。只跑唯一支持的深色皮肤。
///
/// 例外值集中在这里、与 `docs/ui-redesign-spec.md` 第 6 节（实现复核补充）一一对应，
/// 不得再改用更低的通用阈值：
/// - Dark `accent #3B82F6` 上的白字实测 3.68:1：Q1 锁定品牌蓝，13pt 按钮正文
///   已知低于 AA 4.5，作为正式例外按 3.6 断言（不得再降）；
/// - CapCap 钴蓝 `accent #3478F6` 上白字实测 4.07:1，品牌色不改，按 3.6 断言。
///
/// 其余组合全部按 4.5 / 3.3 / 3.0 的通用阈值断言。
#[test]
fn dark_skin_meets_wcag_aa() {
    let skin = Palette::dark();
    // 浮层底是半透明，按实际合成后的颜色测。
    let popover = over(skin.bg_popover, skin.bg_content);
    let overlay = over(skin.bg_overlay_bar, skin.bg_content);
    // 控件底在 CapCap 轻量化里是半透明叠层，按实际合成后的颜色测。
    let control = over(skin.control_bg, skin.bg_content);
    let accent_min = 3.6;
    let capture_min = 3.0;
    for (fg, bg, min, what) in [
        (skin.text_primary, skin.bg_card, 4.5, "text_primary/bg_card"),
        (skin.text_primary, skin.bg_sidebar, 4.5, "text_primary/bg_sidebar"),
        (skin.text_primary, skin.bg_content, 4.5, "text_primary/bg_content"),
        (skin.text_primary, skin.bg_input, 4.5, "text_primary/bg_input"),
        (skin.text_primary, popover, 4.5, "text_primary/bg_popover"),
        (skin.text_primary, overlay, 4.5, "text_primary/bg_overlay_bar"),
        (skin.text_primary, control, 4.5, "text_primary/control_bg"),
        (skin.text_secondary, skin.bg_card, 4.5, "text_secondary/bg_card"),
        (skin.text_secondary, skin.bg_sidebar, 4.5, "text_secondary/bg_sidebar"),
        (skin.text_secondary, popover, 4.5, "text_secondary/bg_popover"),
        (skin.text_secondary, overlay, 4.5, "text_secondary/bg_overlay_bar"),
        (skin.text_secondary, control, 4.5, "text_secondary/control_bg"),
        (skin.text_muted, skin.bg_card, 3.3, "text_muted/bg_card"),
        (skin.text_muted, control, 3.0, "text_muted/control_bg"),
        (skin.text_on_accent, skin.accent, accent_min, "text_on_accent/accent"),
        (
            skin.text_on_accent,
            skin.danger_solid,
            4.5,
            "text_on_accent/danger_solid",
        ),
        (
            skin.capture_accent,
            skin.bg_window,
            capture_min,
            "capture_accent/bg_window",
        ),
        (skin.success_fg, skin.bg_card, 3.0, "success_fg/bg_card"),
        (skin.warning_fg, skin.bg_card, 3.0, "warning_fg/bg_card"),
        (skin.danger_fg, skin.bg_card, 3.0, "danger_fg/bg_card"),
    ] {
        let got = contrast(fg, bg);
        assert!(
            got >= min,
            "`{what}` 对比度 {got:.2}:1 低于 {min}:1（fg={fg:?} bg={bg:?}）"
        );
    }
}

/// 单层表面：窗/侧栏同色、内容/卡片同色；两组之间必须有可测量的亮度差。
///
/// CapCap 轻量化刻意消灭"卡中卡"：侧栏与窗底、卡片与内容面本来就是同一层。
/// 真正要守的是"内容面与侧栏面不能糊在一起"以及"控件叠层可见"。
#[test]
fn single_surface_ladder_stays_distinct() {
    let skin = Palette::dark();
    assert_eq!(skin.bg_window, skin.bg_sidebar, "窗底与侧栏应同层");
    assert_eq!(skin.bg_card, skin.bg_content, "卡片与内容面应同层");
    let side = luminance(skin.bg_sidebar);
    let content = luminance(skin.bg_content);
    assert!(
        (side - content).abs() >= 0.0025,
        "内容面与侧栏面层级太近：{side} vs {content}"
    );
    let control = luminance(over(skin.control_bg, skin.bg_content));
    assert!(
        (control - content).abs() >= 0.0025,
        "控件叠层与内容面区分不足：{control} vs {content}"
    );
}
