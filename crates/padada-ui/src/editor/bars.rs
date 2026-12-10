//! 编辑器浮动条布局：主工具栏 / 样式条 / 右侧动作栏 / 左侧竖栏 / 调色盘。
//!
//! 这四条都贴着选区浮动。横竖屏切换（把画布转 90°）之后，选区会从"宽扁"
//! 变成"窄高"，各自按"贴住选区"的规则落位就会互相压住：
//! 动作栏底沿贴选区底，工具栏在选区放不下时贴屏幕底，两者必然重叠；
//! 选区很矮时，动作栏比选区还高，又会压到选区另一侧的样式条。
//!
//! 所以位置不能各算各的，必须**一次算完并互相避让**。这里是唯一实现：
//! 纯几何、不碰 Ui，可直接单测；view 只负责按矩形画。
//!
//! 落位顺序 = 重要性：工具栏 → 动作栏 → 竖栏 → 样式条 → 调色盘。
//! 后落位的条要避开先落位的，因此"谁也不会盖住谁"。

use egui::{pos2, Rect as ERect, Vec2};

use crate::layout::editor as L;

/// 各浮动条的尺寸（先算好再进来：本模块只负责位置）。
#[derive(Clone, Copy, Debug)]
pub struct BarSizes {
    /// 主工具栏（宽度含换行后的实际行宽）。
    pub toolbar: Vec2,
    /// 样式条；当前工具是「选择」时没有样式条。
    pub style: Option<Vec2>,
    /// 右侧动作竖栏；侧栏列表为空时没有。
    pub action: Option<Vec2>,
    /// 左侧竖栏（选择 / 设置），始终存在。
    pub side: Vec2,
    /// 展开的调色盘；收起时为 None。
    pub palette: Option<Vec2>,
}

/// 算好的浮动条矩形。
#[derive(Clone, Copy, Debug)]
pub struct BarLayout {
    pub toolbar: ERect,
    pub style: Option<ERect>,
    pub action: Option<ERect>,
    pub side: ERect,
    pub palette: Option<ERect>,
}

impl BarLayout {
    /// 除工具栏外的所有已落位矩形（给"提示文字避让"这类调用方复用）。
    pub fn others(&self) -> impl Iterator<Item = ERect> + '_ {
        self.style
            .into_iter()
            .chain(self.action)
            .chain(self.palette)
            .chain(std::iter::once(self.side))
    }
}

/// 算四条浮动条的位置。`full` 是窗口矩形，`anchor` 是选区矩形。
pub fn layout_bars(full: ERect, anchor: ERect, sizes: &BarSizes) -> BarLayout {
    // 1) 主工具栏：优先贴选区下方；放不下翻上方；都放不下贴屏幕底
    //    （选区占满高度时只能压在图上，但不再随选区高度漂移）。
    let (tw, th) = (sizes.toolbar.x, sizes.toolbar.y);
    let below = anchor.max.y + L::TOOL_BAR_GAP;
    let above = anchor.min.y - L::TOOL_BAR_GAP - th;
    let ty = if below + th <= full.max.y - L::SCREEN_MARGIN {
        below
    } else if above >= full.min.y + L::SCREEN_MARGIN {
        above
    } else {
        (full.max.y - L::SCREEN_MARGIN - th).max(full.min.y + L::SCREEN_MARGIN)
    };
    let toolbar = clamp_x(
        ERect::from_min_size(pos2(anchor.center().x - tw / 2.0, ty), sizes.toolbar),
        full,
    );
    let mut placed = vec![toolbar];

    // 2) 右侧动作栏：贴选区右边、底沿与选区底对齐。撞到工具栏就整条让开
    //    （竖屏全高选区下，动作栏底沿会伸进贴底的工具栏）。
    let action = sizes.action.map(|size| {
        let x = (anchor.max.x + L::ACTION_GAP).min(full.max.x - L::SCREEN_MARGIN - size.x);
        let y = (anchor.max.y - L::ACTION_BOTTOM_INSET - size.y)
            .max(full.min.y + L::SCREEN_MARGIN);
        let r = clamp_x(ERect::from_min_size(pos2(x, y), size), full);
        settle_vertical(r, &placed, full)
    });
    placed.extend(action);

    // 3) 左侧竖栏：贴选区左边、顶沿与选区顶对齐。
    let side = {
        let x = (anchor.min.x - sizes.side.x - 12.0).max(full.min.x + L::SCREEN_MARGIN);
        let r = ERect::from_min_size(pos2(x, anchor.min.y), sizes.side);
        let r = clamp_y(clamp_x(r, full), full);
        settle_vertical(r, &placed, full)
    };
    placed.push(side);

    // 4) 样式条：放在工具栏的**对侧**（工具栏在选区下方 → 样式条在选区上方），
    //    水平与工具栏同轴，换工具时位置稳定；再对已落位的条做竖向避让。
    let style = sizes.style.map(|size| {
        let toolbar_above = toolbar.max.y <= anchor.min.y + 0.5;
        let y = if toolbar_above {
            anchor.max.y + L::BAR_GAP
        } else {
            anchor.min.y - L::BAR_GAP - size.y
        };
        let r = ERect::from_min_size(pos2(toolbar.center().x - size.x / 2.0, y), size);
        let r = clamp_y(r, full);
        settle_vertical(r, &placed, full)
    });
    placed.extend(style);

    // 5) 调色盘：贴样式条上方，放不下翻到下方；同样避让。
    let palette = sizes.palette.map(|size| {
        let y = match style {
            Some(style) => {
                let above = style.min.y - L::BAR_GAP - size.y;
                if above >= full.min.y + L::SCREEN_MARGIN {
                    above
                } else {
                    style.max.y + L::BAR_GAP
                }
            }
            // 没有样式条时不该出现调色盘；兜底放屏幕左上，至少不越界。
            None => full.min.y + L::SCREEN_MARGIN,
        };
        let x = style.map_or(full.center().x, |s| s.center().x) - size.x / 2.0;
        let r = clamp_y(ERect::from_min_size(pos2(x, y), size), full);
        settle_vertical(r, &placed, full)
    });

    BarLayout {
        toolbar,
        style,
        action,
        side,
        palette,
    }
}

/// 把矩形左右夹进 `full`（留 `SCREEN_MARGIN`）。
fn clamp_x(r: ERect, full: ERect) -> ERect {
    let lo = full.min.x + L::SCREEN_MARGIN;
    let hi = (full.max.x - L::SCREEN_MARGIN - r.width()).max(lo);
    ERect::from_min_size(pos2(r.min.x.clamp(lo, hi), r.min.y), r.size())
}

/// 把矩形上下夹进 `full`（留 `SCREEN_MARGIN`）。
fn clamp_y(r: ERect, full: ERect) -> ERect {
    let lo = full.min.y + L::SCREEN_MARGIN;
    let hi = (full.max.y - L::SCREEN_MARGIN - r.height()).max(lo);
    ERect::from_min_size(pos2(r.min.x, r.min.y.clamp(lo, hi)), r.size())
}

/// 竖直避让：与已占位矩形相交时，整条挪到离原位最近的空档里。
///
/// 只动 y、不动 x —— 动作栏/竖栏/样式条都靠"贴住选区某一边"表达归属，
/// 横向挪动会破坏这个语义。
///
/// 做法是**先列候选再挑**，不是"撞一个挪一个"：两条相邻的条之间可能只剩
/// 十几点缝，逐次挪动会把矩形推进这条缝里，结果同时压住两边
/// （实测：样式条在两行工具栏与动作栏之间来回弹）。候选 = 原位 +
/// 每个遮挡物的上沿/下沿 + 屏幕上下边，取"不碰任何一条且离原位最近"的那个。
fn settle_vertical(r: ERect, blockers: &[ERect], full: ERect) -> ERect {
    let free = |c: ERect| {
        c.min.y >= full.min.y + L::SCREEN_MARGIN - 0.01
            && c.max.y <= full.max.y - L::SCREEN_MARGIN + 0.01
            && !blockers.iter().any(|b| b.intersects(c))
    };
    let r = clamp_y(r, full);
    if free(r) {
        return r;
    }
    let top = full.min.y + L::SCREEN_MARGIN;
    let bottom = full.max.y - L::SCREEN_MARGIN - r.height();
    let mut candidates = vec![r.min.y, top, bottom];
    for b in blockers {
        candidates.push(b.min.y - L::BAR_GAP - r.height());
        candidates.push(b.max.y + L::BAR_GAP);
    }
    candidates
        .into_iter()
        .map(|y| ERect::from_min_size(pos2(r.min.x, y), r.size()))
        .filter(|c| free(*c))
        .min_by(|a, b| {
            (a.min.y - r.min.y)
                .abs()
                .partial_cmp(&(b.min.y - r.min.y).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    const FULL: ERect = ERect {
        min: egui::pos2(0.0, 0.0),
        max: egui::pos2(1536.0, 960.0),
    };

    fn sizes(two_rows: bool) -> BarSizes {
        BarSizes {
            toolbar: if two_rows {
                vec2(940.0, 104.0)
            } else {
                vec2(1200.0, 56.0)
            },
            style: Some(vec2(540.0, 36.0)),
            action: Some(vec2(40.0, 286.0)),
            side: vec2(56.0, 104.0),
            palette: None,
        }
    }

    fn assert_inside(r: ERect, what: &str) {
        assert!(
            r.min.x >= FULL.min.x + 7.9
                && r.max.x <= FULL.max.x - 7.9
                && r.min.y >= FULL.min.y + 7.9
                && r.max.y <= FULL.max.y - 7.9,
            "{what} 出屏: {r:?}"
        );
    }

    fn assert_no_overlap(b: &BarLayout) {
        let mut all: Vec<(&str, ERect)> = vec![("toolbar", b.toolbar), ("side", b.side)];
        if let Some(r) = b.style {
            all.push(("style", r));
        }
        if let Some(r) = b.action {
            all.push(("action", r));
        }
        if let Some(r) = b.palette {
            all.push(("palette", r));
        }
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                let (na, a) = all[i];
                let (nb, c) = all[j];
                assert!(!a.intersects(c), "{na} 压住了 {nb}: {a:?} / {c:?}");
            }
        }
        for (name, r) in all {
            assert_inside(r, name);
        }
    }

    /// 横屏、竖屏、矮宽、高窄、极小选区：任意两个浮动条都不许相交，也不许出屏。
    #[test]
    fn bars_never_overlap_in_any_orientation() {
        let anchors = [
            // 横屏：选区占满窗口（真机全屏截图）。
            ERect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1536.0, 960.0)),
            // 竖屏：旋转 90° 后的窄高选区（就是用户报的场景）。
            ERect::from_min_max(egui::pos2(477.0, 0.0), egui::pos2(1059.0, 960.0)),
            // 矮宽：一条横条。
            ERect::from_min_max(egui::pos2(100.0, 400.0), egui::pos2(1436.0, 560.0)),
            // 高窄且偏右。
            ERect::from_min_max(egui::pos2(1100.0, 40.0), egui::pos2(1300.0, 920.0)),
            // 极小选区：比动作栏还矮。
            ERect::from_min_max(egui::pos2(700.0, 450.0), egui::pos2(800.0, 520.0)),
            // 贴左上角的选区。
            ERect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(400.0, 300.0)),
        ];
        for anchor in anchors {
            for two_rows in [false, true] {
                let b = layout_bars(FULL, anchor, &sizes(two_rows));
                println!("anchor {anchor:?} two_rows {two_rows} -> {b:?}");
                assert_no_overlap(&b);
            }
        }
    }

    /// 竖屏显示器（窗口 960×1500，工具栏要换两行）：同样是任意两条都不许相交。
    #[test]
    fn bars_stay_apart_on_a_portrait_screen() {
        let full = ERect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(960.0, 1500.0));
        let mut s = sizes(true);
        s.style = Some(vec2(540.0, 36.0));
        for anchor in [
            // 竖屏全屏截图（旋转 90° 变成横图）。
            ERect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(960.0, 1500.0)),
            // 竖屏里再转一次，成为窄高。
            ERect::from_min_max(egui::pos2(280.0, 60.0), egui::pos2(680.0, 1440.0)),
            // 居中偏下的小选区。
            ERect::from_min_max(egui::pos2(300.0, 1100.0), egui::pos2(700.0, 1300.0)),
        ] {
            for style in [None, Some(vec2(540.0, 36.0))] {
                let mut s = s;
                s.style = style;
                let b = layout_bars(full, anchor, &s);
                println!("portrait anchor {anchor:?} style {style:?} -> {b:?}");
                let mut all: Vec<(&str, ERect)> = vec![("toolbar", b.toolbar), ("side", b.side)];
                if let Some(r) = b.style {
                    all.push(("style", r));
                }
                if let Some(r) = b.action {
                    all.push(("action", r));
                }
                for (name, r) in &all {
                    assert!(
                        r.min.x >= -0.01 && r.max.x <= full.max.x + 0.01
                            && r.min.y >= -0.01 && r.max.y <= full.max.y + 0.01,
                        "{name} 出屏: {r:?}"
                    );
                }
                for i in 0..all.len() {
                    for j in (i + 1)..all.len() {
                        assert!(
                            !all[i].1.intersects(all[j].1),
                            "{} 压住了 {}: {:?} / {:?}",
                            all[i].0,
                            all[j].0,
                            all[i].1,
                            all[j].1
                        );
                    }
                }
            }
        }
    }

    /// 展开调色盘时，它自己也不许盖住任何一条。
    #[test]
    fn palette_never_covers_other_bars() {
        let mut s = sizes(false);
        s.palette = Some(vec2(208.0, 182.0));
        for anchor in [
            ERect::from_min_max(egui::pos2(477.0, 0.0), egui::pos2(1059.0, 960.0)),
            ERect::from_min_max(egui::pos2(700.0, 450.0), egui::pos2(800.0, 520.0)),
            ERect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1536.0, 960.0)),
        ] {
            let b = layout_bars(FULL, anchor, &s);
            println!("palette anchor {anchor:?} -> {b:?}");
            assert_no_overlap(&b);
        }
    }

    /// 竖屏全高：动作栏底沿原本会伸进贴底的工具栏，现在必须整体上移。
    #[test]
    fn portrait_action_bar_moves_above_bottom_toolbar() {
        let anchor = ERect::from_min_max(egui::pos2(477.0, 0.0), egui::pos2(1059.0, 960.0));
        let b = layout_bars(FULL, anchor, &sizes(false));
        let action = b.action.expect("动作栏");
        let toolbar = b.toolbar;
        assert!(
            action.max.y <= toolbar.min.y - L::BAR_GAP + 0.01,
            "动作栏 {action:?} 应整体让到工具栏 {toolbar:?} 上方"
        );
        assert!((action.max.y - (b.toolbar.min.y - L::BAR_GAP)).abs() < 0.01);
    }

    /// 工具栏仍按原规则：选区下方放得下就在下方，放不下翻上方，都放不下贴屏幕底。
    #[test]
    fn toolbar_keeps_preferred_side() {
        let tall = ERect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1536.0, 960.0));
        let b = layout_bars(FULL, tall, &sizes(false));
        assert!((b.toolbar.max.y - (FULL.max.y - L::SCREEN_MARGIN)).abs() < 0.01);

        let mid = ERect::from_min_max(egui::pos2(200.0, 200.0), egui::pos2(1200.0, 500.0));
        let b = layout_bars(FULL, mid, &sizes(false));
        assert!((b.toolbar.min.y - (500.0 + L::TOOL_BAR_GAP)).abs() < 0.01, "下方");

        let low = ERect::from_min_max(egui::pos2(200.0, 600.0), egui::pos2(1200.0, 900.0));
        let b = layout_bars(FULL, low, &sizes(false));
        assert!(
            (b.toolbar.max.y - (600.0 - L::TOOL_BAR_GAP)).abs() < 0.01,
            "下方放不下应翻到上方: {:?}",
            b.toolbar
        );
    }
}
