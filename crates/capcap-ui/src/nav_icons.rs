//! 设置侧栏的导航图标。
//!
//! 与 `icons.rs` 分开维护：那里是编辑器工具图标（画笔/马赛克/文字…），
//! 这里是设置页导航图标。两者的复用范围完全不同，混在一起会互相牵制。
//!
//! 两条硬约束（对着 capcap 真机逐项比对出来的）：
//! 1. **每个图标有自己的颜色**（红滑杆、蓝紫选区、紫时钟、青文件、黄云、橙电源），
//!    全画成同一种灰白是错的——那会让整条侧栏"色调发平"。
//! 2. 图标画在 `layout::side::ICON_GLYPH` 的方形盒子里，笔画 1.5，
//!    颜色由 `NavIcon::tint()` 统一给出，页面层不再传色。

use egui::{pos2, Color32, Painter, Rect, Shape, Stroke, StrokeKind};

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
    pub fn tint(self) -> Color32 {
        match self {
            // 下面这批色值全部是 2026-12-05 从真机截图上按图标取最亮像素得到的，
            // 不是"看着差不多"配的：早期凭印象配的色偏紫、偏亮，整条侧栏色调不对。
            NavIcon::General => Color32::from_rgb(0xA1, 0xA8, 0xB6),
            NavIcon::Keyboard => Color32::from_rgb(0x6A, 0xA0, 0xE8),
            NavIcon::Sliders => Color32::from_rgb(0xD5, 0x89, 0x99),
            NavIcon::Capture => Color32::from_rgb(0x6C, 0xA2, 0xEB),
            NavIcon::Record => Color32::from_rgb(0xE3, 0x90, 0x9F),
            NavIcon::History => Color32::from_rgb(0xAD, 0x91, 0xEE),
            NavIcon::Output => Color32::from_rgb(0x7E, 0xCA, 0xC6),
            NavIcon::ImageHost => Color32::from_rgb(0xF2, 0xBB, 0x64),
            NavIcon::Ocr => Color32::from_rgb(0x62, 0xC8, 0xFF),
            NavIcon::Translate => Color32::from_rgb(0x7A, 0xA8, 0xFF),
            NavIcon::Shield => Color32::from_rgb(0x5A, 0xD6, 0x8A),
            NavIcon::Info => Color32::from_rgb(0xB6, 0xBD, 0xC9),
            NavIcon::Quit => Color32::from_rgb(0xEB, 0x54, 0x4D),
        }
    }
}

/// 平滑圆周点（`Painter::circle_filled` 在半径 < 4px 时会退化成 4 边形，
/// 小圆点看着像菱形；这里固定 20 边，形状稳定）。
fn smooth_circle(c: egui::Pos2, r: f32, segments: usize) -> Vec<egui::Pos2> {
    (0..segments)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / segments as f32;
            pos2(c.x + a.cos() * r, c.y + a.sin() * r)
        })
        .collect()
}

/// 以 `center` 为扇心，把一串点围成的**任意（非凸）多边形**实心填掉。
///
/// `Shape::convex_polygon` 只接受凸多边形，齿轮这种星形会被画歪；
/// 这里拆成三角形扇，绕序正确就不会有洞。
fn fan_fill(p: &Painter, center: egui::Pos2, pts: &[egui::Pos2], color: Color32) {
    let mut mesh = egui::Mesh::default();
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(center, color);
    for pt in pts {
        mesh.colored_vertex(*pt, color);
    }
    for i in 0..pts.len() {
        let a = base + 1 + i as u32;
        let b = base + 1 + ((i + 1) % pts.len()) as u32;
        mesh.add_triangle(base, a, b);
    }
    p.add(Shape::mesh(mesh));
}

/// 画图标。`rect` 是图标的方形可用区（不是底衬）。
///
/// `bg` 是图标**所在处的实际底色**（底衬叠在侧栏之后的颜色）。只有需要
/// "挖空"的图标（图床那颗云里的向上箭头）用得到；调用方传
/// `theme::icon_chip_solid(selected, hovered)`，换肤时不会露错底色。
///
/// 风格基准（2026-12-05 从真机 8 倍放大图上量的，别凭印象改）：
/// 真机侧栏图标是**细线描边**为主（1.4–1.6px），只有云、录制圆点这类是实心；
/// 早先按"实心化"猜着改过一轮，整条侧栏变糊、比真机重一档。
pub fn paint(p: &Painter, icon: NavIcon, rect: Rect, color: Color32, bg: Color32) {
    let s = Stroke::new(1.6, color);
    let thin = Stroke::new(1.4, color);
    let pt = |x: f32, y: f32| pos2(rect.min.x + x * rect.width(), rect.min.y + y * rect.height());
    let c = rect.center();
    let u = rect.width();

    match icon {
        // 齿轮（SF Symbol "gearshape.fill" 的轮廓）：**实心 8 齿星形** + 中心挖孔。
        //
        // 以前用"粗圆环 + 8 根短齿"近似，渲染出来是个同心圆（齿被 4.2px 的环盖住了），
        // 真机放大 8 倍看是方齿+实心轮体，中孔约外径的 30%。齿顶朝 12 点方向。
        NavIcon::General => {
            const TEETH: usize = 8;
            // 每齿 8 段：齿顶 5 段、齿根 3 段。
            // 齿顶必须**比齿根宽**（真机是矮胖方齿）；等宽会画成"针轮"，
            // 前面用 2:2 就是这么翻车的。
            const SEG: usize = 8;
            let steps = TEETH * SEG;
            let mut ring = Vec::with_capacity(steps);
            for i in 0..steps {
                // 让 12 点方向落在一个齿顶的正中
                let a = std::f32::consts::TAU * (i as f32) / steps as f32
                    - std::f32::consts::TAU / (steps as f32 * 2.0);
                // 真机齿轮其实是「厚圆盘 + 8 个**浅**凸齿」：像素剖面显示轮体在
                // 齿根高度上几乎连成实心块，齿只比盘面高出约 1px。齿做深了就成"针轮"。
                let r = if i % SEG < 5 { 0.44 } else { 0.38 };
                let (sin, cos) = a.sin_cos();
                ring.push(pos2(c.x + cos * u * r, c.y + sin * u * r));
            }
            fan_fill(p, c, &ring, color);
            // 中孔：用**底衬实色**抠，不能用深色，否则换肤后会露馅
            p.circle_filled(c, u * 0.14, bg);
        }
        // 键盘：细线扁框 + 上排 4 个横点 + 下排 1 条空格横（真机就是这个键盘符号）
        NavIcon::Keyboard => {
            let body = Rect::from_center_size(c, egui::vec2(u * 0.94, u * 0.50));
            p.rect_stroke(
                body,
                egui::CornerRadius::from(2),
                Stroke::new(1.2, color),
                StrokeKind::Inside,
            );
            for i in 0..4 {
                let x = 0.15 + i as f32 * 0.19;
                p.line_segment([pt(x, 0.42), pt(x + 0.10, 0.42)], Stroke::new(1.1, color));
            }
            p.line_segment([pt(0.24, 0.60), pt(0.76, 0.60)], Stroke::new(1.1, color));
        }
        // 工具栏：三行滑杆，每行一个空心圆环滑块 —— 单色，颜色只能来自调用方。
        NavIcon::Sliders => {
            for (dy, knob) in [(0.24_f32, 0.66_f32), (0.50, 0.36), (0.76, 0.62)] {
                p.line_segment([pt(0.08, dy), pt(0.92, dy)], Stroke::new(1.15, color));
                p.circle_stroke(pt(knob, dy), u * 0.045, Stroke::new(1.05, color));
            }
        }
        // 截图与贴图：一个大选框 + 右下角的选区角标（原版就是这个"框 + 角"构图）
        NavIcon::Capture => {
            // 真机是 **crop（裁剪）符号**：两条错位的 L 形线交叉出中间的方框，
            // 四条线各自伸到方框外——不是"框 + 角标"。10 倍放大图里能清楚看到
            // 方框四角都有线头伸出去。
            let st = Stroke::new(1.2, color);
            p.line_segment([pt(0.30, 0.09), pt(0.30, 0.70)], st);
            p.line_segment([pt(0.30, 0.70), pt(0.91, 0.70)], st);
            p.line_segment([pt(0.09, 0.30), pt(0.70, 0.30)], st);
            p.line_segment([pt(0.70, 0.30), pt(0.70, 0.91)], st);
        }
        // 录制：外环 + 实心点
        NavIcon::Record => {
            p.circle_stroke(c, u * 0.40, Stroke::new(1.7, color));
            p.add(Shape::convex_polygon(smooth_circle(c, u * 0.175, 20), color, Stroke::NONE));
        }
        // 历史：时钟（圆 + 指针）
        NavIcon::History => {
            p.circle_stroke(c, u * 0.40, Stroke::new(1.4, color));
            p.line_segment([pt(0.50, 0.32), pt(0.50, 0.50)], Stroke::new(1.4, color));
            p.line_segment([pt(0.50, 0.50), pt(0.64, 0.55)], Stroke::new(1.4, color));
        }
        // 文件与输出：描边文档 + 右上折角（真机内部是空的，填充会变"色块"）
        NavIcon::Output => {
            let d = 0.20;
            p.add(Shape::line(
                vec![
                    pt(0.22, 0.06),
                    pt(0.78 - d, 0.06),
                    pt(0.78, 0.06 + d),
                    pt(0.78, 0.94),
                    pt(0.22, 0.94),
                    pt(0.22, 0.06),
                ],
                Stroke::new(1.4, color),
            ));
        }
        // 图床：实心云 + **挖空**的向上箭头（箭头用底衬实色抠，不能用半透明白）
        NavIcon::ImageHost => {
            // 真机云的轮廓是「横向扁椭圆 + 中心圆顶」，**不是**矩形堆出来的：
            // 像素剖面显示最宽处在云底上方约 2px，底部又收回，且中间那条箭头缝
            // 从顶部一直贯穿到底（所以底部是左右两瓣，不是一整条）。
            // 用矩形拼会得到"帐篷/房子"，这里改椭圆。
            // Apple 风格三圆弧云：左肩低、中峰高、右肩低，底部一条平底。
            // 单主圆 + 平底会读成"房子"，单椭圆会读成"蛋" —— 只有三峰才读作云。
            p.circle_filled(pt(0.26, 0.58), u * 0.22, color);
            p.circle_filled(pt(0.50, 0.42), u * 0.20, color);
            p.circle_filled(pt(0.74, 0.58), u * 0.20, color);
            p.rect_filled(
                Rect::from_min_max(pt(0.08, 0.54), pt(0.92, 0.78)),
                egui::CornerRadius::from(2),
                color,
            );
            let cut = Stroke::new(1.2, bg);
            p.line_segment([pt(0.50, 0.76), pt(0.50, 0.44)], cut);
            p.add(Shape::line(
                vec![pt(0.45, 0.50), pt(0.50, 0.42), pt(0.55, 0.50)],
                cut,
            ));
        }
        // 文字识别：选框 + "A"
        NavIcon::Ocr => {
            p.rect_stroke(
                Rect::from_center_size(c, egui::vec2(u * 0.80, u * 0.80)),
                egui::CornerRadius::from(3),
                thin,
                StrokeKind::Middle,
            );
            p.line_segment([pt(0.36, 0.72), pt(0.50, 0.30)], s);
            p.line_segment([pt(0.50, 0.30), pt(0.64, 0.72)], s);
            p.line_segment([pt(0.41, 0.58), pt(0.59, 0.58)], thin);
        }
        // 翻译：两个方向箭头 + "A/文"
        NavIcon::Translate => {
            p.line_segment([pt(0.10, 0.32), pt(0.72, 0.32)], s);
            p.add(Shape::line(
                vec![pt(0.58, 0.18), pt(0.72, 0.32), pt(0.58, 0.46)],
                s,
            ));
            p.line_segment([pt(0.90, 0.68), pt(0.28, 0.68)], s);
            p.add(Shape::line(
                vec![pt(0.42, 0.54), pt(0.28, 0.68), pt(0.42, 0.82)],
                s,
            ));
        }
        // 权限：盾牌
        NavIcon::Shield => {
            let pts = vec![
                pt(0.50, 0.04),
                pt(0.90, 0.22),
                pt(0.90, 0.52),
                pt(0.50, 0.96),
                pt(0.10, 0.52),
                pt(0.10, 0.22),
                pt(0.50, 0.04),
            ];
            p.add(Shape::line(pts, s));
        }
        // 关于：圆圈 + i
        NavIcon::Info => {
            p.circle_stroke(c, u * 0.42, s);
            p.circle_filled(pt(0.50, 0.30), u * 0.045, color);
            p.line_segment([pt(0.50, 0.44), pt(0.50, 0.70)], s);
        }
        // 退出：电源符号（环 + 上方缺口 + 竖线）
        NavIcon::Quit => {
            let r = u * 0.40;
            let steps = 40;
            let gap = 1.00_f32; // 顶部缺口（弧度）：真机缺口很宽，不是小豁口
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = -std::f32::consts::FRAC_PI_2
                    + gap / 2.0
                    + t * (std::f32::consts::TAU - gap);
                pts.push(pos2(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            p.add(Shape::line(pts, Stroke::new(1.6, color)));
            p.line_segment([pt(0.50, 0.08), pt(0.50, 0.36)], Stroke::new(1.6, color));
        }
    }
}
