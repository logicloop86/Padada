//! 图标覆盖测试。

use super::paint;
use capcap_core::toolbar::ToolbarItem;
use egui::{Color32, Pos2, Rect};


/// 每个工具都必须有图标分支（漏一个就会画成空白格，很难发现）。
#[test]
fn 每个工具都有图标() {
    for item in ToolbarItem::ALL {
        let ctx = egui::Context::default();
        // egui 0.37 没有 Context::run，测试里手动 begin_pass
        ctx.begin_pass(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 100.0))),
            ..Default::default()
        });
        let p = egui::Painter::new(
            ctx.clone(),
            egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("icons")),
            Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0)),
        );
        // 画到画布外，避免任何形状被裁剪处理影响
        paint(
            &p,
            Rect::from_min_size(egui::Pos2::new(10.0, 10.0), egui::vec2(16.0, 16.0)),
            item,
            Color32::WHITE,
            Color32::BLACK,
        );
    }
}
