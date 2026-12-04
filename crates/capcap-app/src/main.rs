//! ccWin 入口。
//!
//! 设计说明：进程只有一个「主窗口」，通过视口尺寸/位置/置顶属性切换四种形态：
//! - 闲置：挪到屏幕外、2×2，不置顶、无边框（等效于没有窗口，但保留事件循环）；
//! - 框选：铺满整个虚拟桌面，置顶，画冻结帧；
//! - 编辑：同一个全屏窗口，中央叠编辑面板；
//! - 设置：常规尺寸窗口，带标题栏。
//!
//! 之所以不真的 `Visible(false)`：Windows 下隐藏窗口会停止重绘回调，
//! 双击 Ctrl 的轮询与剪贴板事件就会「睡死」，这在实践中是常见坑。

use capcap_core::export;
use capcap_platform::hotkey;
use egui::ViewportBuilder;

mod app;

fn main() -> eframe::Result<()> {
    // 字体必须在创建窗口前就绪：核心层导出用同一套字体，保证「预览 = 导出」
    export::init_fonts();

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("ccWin")
            .with_inner_size([220.0, 120.0])
            .with_position([-4000.0, -4000.0])
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top(),
        ..Default::default()
    };

    eframe::run_native(
        "ccWin",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc, hotkey::spawn_double_ctrl())))),
    )
}