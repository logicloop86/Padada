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
//!
//! # 调试入口（仅开发期使用，正常启动不带参数）
//!
//! ```text
//! ccwin --settings            直接打开设置窗口
//! ccwin --settings --tab=shortcuts   打开设置并定位到指定页
//! ccwin --capture             直接进入框选态
//! ```
//!
//! 存在的理由：macOS 的全局热键需要单独接入，在热键尚未实现、或热键权限未授予时，
//! 没有这两个开关就无法对界面做验收。它只决定「启动后进入哪个模式」，
//! 不改变任何业务行为。

use capcap_core::export;
use capcap_platform::hotkey;
use egui::ViewportBuilder;

mod app;

/// 解析调试入口参数。无参数即正常隐藏态启动。
/// 解析 `--tab=<id>`，用于界面对比/截图时直接落到某一页。
fn initial_tab() -> Option<capcap_ui::SettingsTab> {
    for arg in std::env::args().skip(1) {
        if let Some(id) = arg.strip_prefix("--tab=") {
            return capcap_ui::SettingsTab::from_id(id);
        }
    }
    None
}

/// 解析 `--scroll=<px>`：打开设置后把内容区滚到指定偏移（截图/测量用）。
fn initial_scroll() -> Option<f32> {
    for arg in std::env::args().skip(1) {
        if let Some(v) = arg.strip_prefix("--scroll=") {
            return v.parse::<f32>().ok();
        }
    }
    None
}

fn initial_mode() -> Option<app::Mode> {
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--settings" | "-s" => return Some(app::Mode::Settings),
            "--capture" | "-c" => return Some(app::Mode::Capture),
            _ => {}
        }
    }
    None
}

fn main() -> eframe::Result<()> {
    // 字体必须在创建窗口前就绪：核心层导出用同一套字体，保证「预览 = 导出」。
    // 字体文件位置是平台差异，统一由平台层提供，core 只接收字节。
    export::init_fonts(capcap_platform::cjk_font().map(|(b, _)| b));

    // 换肤：`--skin=light` / `--skin=/path/theme.json`，或环境变量 CCWIN_SKIN，
    // 或 <数据目录>/theme.json（有就用）。失败只提示，不阻止启动。
    let skin_spec = std::env::args()
        .find_map(|a| a.strip_prefix("--skin=").map(str::to_owned))
        .or_else(|| std::env::var("CCWIN_SKIN").ok())
        .or_else(|| {
            let p = capcap_platform::storage::data_dir().join("theme.json");
            p.exists().then(|| p.display().to_string())
        });
    if let Some(spec) = skin_spec {
        match capcap_ui::theme::apply_skin(&spec) {
            Ok(how) => eprintln!("[ccwin] 皮肤已应用（{how}）：{spec}"),
            Err(e) => eprintln!("[ccwin] 皮肤未应用：{e}（继续用默认深色）"),
        }
    }

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("ccWin")
            .with_inner_size([220.0, 120.0])
            .with_position([-4000.0, -4000.0])
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            // 圆角靠自绘，窗口本身必须透明，否则四角会露出发黑的方角
            .with_transparent(true)
            .with_always_on_top(),
        ..Default::default()
    };

    let initial = initial_mode();
    let initial_tab = initial_tab();
    let initial_scroll = initial_scroll();
    eframe::run_native(
        "ccWin",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::App::new(
                cc,
                hotkey::spawn_double_ctrl(),
                initial,
                initial_tab,
                initial_scroll,
            )))
        }),
    )
}