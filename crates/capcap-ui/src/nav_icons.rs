//! 设置侧栏的导航图标。
//!
//! 与 `icons.rs` 分开维护：那里是编辑器工具图标（画笔/马赛克/文字…），
//! 这里是设置页导航图标。两者的复用范围完全不同，混在一起会互相牵制。
//!
//! # 为什么是位图，不是手绘
//!
//! capcap 是原生 AppKit 应用，侧栏图标直接用 **SF Symbols**（`NSImage(systemSymbolName:)`）。
//! 早期这里按截图手绘（圆环+短线凑齿轮、矩形堆云朵），逐项 10 倍放大比对后发现
//! 手工近似在 15px 尺寸上永远差一档：齿形不对、云读成房子、crop 方向反了。
//!
//! 现在改为：**用系统的 SF Symbol 渲染成白色 alpha 蒙版 PNG**（`assets/symbols/*.png`，
//! 30×30 = 15pt @2x），运行时上传成纹理、按 `NavIcon::tint()` 着色。
//! 位图与平台无关（Windows/Linux 同样可渲染），所以不违反铁律五。
//!
//! 重新生成资源的脚本：`tools/gen_symbols.py`（仅需在 macOS 上跑一次）。

use egui::{pos2, Color32, Painter, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavIcon {
    General,
    Keyboard,
    Sliders,
    Capture,
    Record,
    History,
    Output,
    ImageHost,
    Ocr,
    Translate,
    Shield,
    Info,
    Quit,
}

impl NavIcon {
    /// 图标主色。只有"选中态图标反色"这一种例外，由调用方传入覆盖色。
    ///
    /// 色值全部按真机截图**逐图标取最亮像素**得到（2026-12-05 复测）：
    /// 通用/关于是灰白 `#A1A8B6`（不是纯白，纯白会让整条侧栏发刺），
    /// 工具栏是粉色 `#D58999`（它画的是三条滑杆，不是灰色滑块）。
    pub fn tint(self) -> Color32 {
        match self {
            NavIcon::General => Color32::from_rgb(0xA1, 0xA8, 0xB6),
            NavIcon::Keyboard => Color32::from_rgb(0x6B, 0x9F, 0xEA),
            NavIcon::Sliders => Color32::from_rgb(0xD5, 0x89, 0x99),
            NavIcon::Capture => Color32::from_rgb(0x6C, 0xA2, 0xEB),
            NavIcon::Record => Color32::from_rgb(0xE5, 0x8F, 0x9E),
            NavIcon::History => Color32::from_rgb(0xAD, 0x91, 0xEE),
            NavIcon::Output => Color32::from_rgb(0x7E, 0xCA, 0xC6),
            NavIcon::ImageHost => Color32::from_rgb(0xF3, 0xBA, 0x64),
            NavIcon::Ocr => Color32::from_rgb(0x62, 0xC8, 0xFF),
            NavIcon::Translate => Color32::from_rgb(0x7A, 0xA8, 0xFF),
            NavIcon::Shield => Color32::from_rgb(0x5A, 0xD6, 0x8A),
            NavIcon::Info => Color32::from_rgb(0xB6, 0xBD, 0xC9),
            NavIcon::Quit => Color32::from_rgb(0xEB, 0x54, 0x4D),
        }
    }

    /// 对应的 SF Symbol 名 + 预渲染的白色蒙版位图 + 缩放系数。
    ///
    /// 缩放系数几乎全是 1.0：资源已按 13pt 统一渲染，与真机 ink 尺寸一致。
    /// 只有 `keyboard` 例外——真机的键盘只有 12×8，而 SF `keyboard` 在同字号下
    /// 宽 16.5，比真机大一档（CapCap 那颗多半是别的键盘符号），单独压到 0.78。
    fn symbol(self) -> (&'static str, &'static [u8], f32) {
        macro_rules! sym {
            ($n:literal) => {
                ($n, include_bytes!(concat!("../assets/symbols/", $n, ".png")) as &'static [u8], 1.0)
            };
            ($n:literal, $k:expr) => {
                ($n, include_bytes!(concat!("../assets/symbols/", $n, ".png")) as &'static [u8], $k)
            };
        }
        match self {
            NavIcon::General => sym!("general"),   // gearshape.fill
            NavIcon::Keyboard => sym!("keyboard", 0.78), // keyboard（真机偏小）
            NavIcon::Sliders => sym!("sliders"),   // slider.horizontal.3
            NavIcon::Capture => sym!("capture"),   // crop
            NavIcon::Record => sym!("record"),     // record.circle
            NavIcon::History => sym!("history"),   // clock
            NavIcon::Output => sym!("output"),     // doc
            NavIcon::ImageHost => sym!("imagehost"), // icloud.fill
            NavIcon::Ocr => sym!("ocr"),           // text.viewfinder
            NavIcon::Translate => sym!("translate"), // character.bubble
            NavIcon::Shield => sym!("shield"),     // lock.shield
            NavIcon::Info => sym!("info"),         // info.circle
            NavIcon::Quit => sym!("quit"),         // power
        }
    }
}

/// 取（或首次创建）某张符号位图的纹理。
///
/// 缓存挂在 `Context::data` 上：换肤只换 tint，纹理可以一直复用。
/// 解码失败时返回 `None`，调用方跳过绘制 —— 资源是 `include_bytes!` 编译进二进制的，
/// 正常不会失败，所以这里不 panic（铁律四：可恢复路径禁 unwrap）。
fn texture(ctx: &egui::Context, name: &'static str, bytes: &'static [u8]) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("nav_symbol_texture").with(name);
    if let Some(h) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(h);
    }
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let handle = ctx.load_texture(format!("nav_symbol:{name}"), color, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// 画图标。`rect` 是图标的方形可用区（不是底衬），`color` 是着色。
pub fn paint(p: &Painter, icon: NavIcon, rect: Rect, color: Color32) {
    let (name, bytes, scale) = icon.symbol();
    let Some(tex) = texture(p.ctx(), name, bytes) else {
        return;
    };
    let target = if (scale - 1.0).abs() < f32::EPSILON {
        rect
    } else {
        Rect::from_center_size(rect.center(), rect.size() * scale)
    };
    p.image(
        tex.id(),
        target,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        color,
    );
}
