// 发行版按 GUI 子系统打包：不要控制台、不要 conhost 子进程，启动少一截。
// 调试构建保留控制台，`--bench` / 调试日志还要往 stdout 打。
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! padada 入口。
//!
//! 设计说明：进程只有一个「主窗口」，通过视口尺寸/位置/置顶属性切换四种形态：
//! - 闲置：挪到屏幕外、2×2，不置顶、无边框（等效于没有窗口，但保留事件循环）；
//! - 框选：铺满整个虚拟桌面，置顶，画冻结帧；
//! - 编辑：同一个全屏窗口，中央叠编辑面板；
//! - 设置：常规尺寸窗口，带标题栏。
//!
//! 会话结束时根窗口会真正 `Visible(false)`（避免 DWM 残留全屏旧帧）；
//! 隐藏窗口不再收到重绘回调，由 shell 在每次唤醒/定时请求重绘前先恢复可见，
//! 因此双击 Ctrl 与剪贴板事件仍能驱动下一帧。
//!
//! # 调试入口（仅开发期使用，正常启动不带参数）
//!
//! ```text
//! padada --settings            直接打开设置窗口
//! padada --settings --tab=shortcuts   打开设置并定位到指定页
//! padada --capture             直接进入框选态
//! padada --tray --perf-probe=100  自动触发 100 次截图（唤起延迟采样，见 app/perf_probe.rs）
//! padada --perf-report=<file>  离线汇总轨迹（分布 + 最慢 5 次），不建窗口
//! padada --no-elevate          本次不请求管理员权限（脚本/调试用）
//! ```
//!
//! 存在的理由：macOS 的全局热键需要单独接入，在热键尚未实现、或热键权限未授予时，
//! 没有这两个开关就无法对界面做验收。它只决定「启动后进入哪个模式」，
//! 不改变任何业务行为。

use padada_core::export;

mod app;


/// 单实例锁文件的位置：跟着数据目录走（每台机器一份）。
fn instance_lock_path() -> std::path::PathBuf {
    padada_platform::data_dir().join(padada_platform::single_instance::lock_file_name())
}

/// 第二个实例被拒后，给已有的那一个留个"露个脸"的请求。
///
/// 只是一个时间戳文件：主实例每 300ms 看一次变化，看到就切到设置窗并抢焦点。
/// 不做 IPC 管道，是因为这一件事只需一个 bit，文件最省事也最不容易卡死。
fn request_show_settings() {
    let path = padada_platform::data_dir()
        .join(padada_platform::single_instance::show_request_file_name());
    let _ = std::fs::write(&path, b"1");
    // 文件写不进去（只读/ACL/受限令牌）时，命名事件仍然能把窗口叫出来。
    padada_platform::single_instance::notify_show();
}

/// 第二个实例带着图片：请已有实例打开这张图（文件内容前缀 `open:`）。
fn request_open_image(image: &std::path::Path) {
    let path = padada_platform::data_dir()
        .join(padada_platform::single_instance::show_request_file_name());
    let body = format!("open:{}", image.display());
    let _ = std::fs::write(&path, body.as_bytes());
    // 文件写不进去（只读/ACL/受限令牌）时，命名事件仍然能把窗口叫出来。
    padada_platform::single_instance::notify_show();
}

/// 解析调试入口参数。无参数即正常隐藏态启动。
/// 解析 `--tab=<id>`，用于界面对比/截图时直接落到某一页。
fn initial_tab() -> Option<padada_ui::SettingsTab> {
    for arg in std::env::args().skip(1) {
        if let Some(id) = arg.strip_prefix("--tab=") {
            return padada_ui::SettingsTab::from_id(id);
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

/// 解析 `--capture-rect=x,y,w,h`（冻结帧像素）：抓完屏直接按这块区域进编辑器。
///
/// 只给开发期验收用：合成鼠标事件会被 Windows 的前台窗口锁定挡住，
/// 「框选 → 编辑」这条路径否则无法脚本化。
fn initial_capture_rect() -> Option<padada_core::Rect> {
    for arg in std::env::args().skip(1) {
        if let Some(v) = arg.strip_prefix("--capture-rect=") {
            let nums: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                return Some(padada_core::Rect::new(nums[0], nums[1], nums[2], nums[3]));
            }
        }
    }
    None
}

/// 解析 `--perf-report[=<file>]`：把上次采样写下的轨迹汇总成分布 + 最慢 5 次。
///
/// 这是 P0 基线的"看结果"入口：采样本身只在 `PADADA_PERF=1` 时进行，
/// 汇总则是一次性离线读文件，不在 UI 帧里做任何统计。
fn perf_report_path() -> Option<std::path::PathBuf> {
    for arg in std::env::args().skip(1) {
        if arg == "--perf-report" {
            return Some(app::timing::default_trace_path());
        }
        if let Some(path) = arg.strip_prefix("--perf-report=") {
            return Some(std::path::PathBuf::from(path));
        }
    }
    None
}

/// 解析 `--perf-probe=<n>`：开发期自动触发 n 次截图（见 app/perf_probe.rs）。
///
/// 双击 Ctrl 走 Raw Input，脚本注入的按键进不了 Raw Input，所以 100 次触发
/// 只能由进程自己按时序触发。正常启动不带这个参数，代码路径完全不生效。
fn perf_probe_count() -> Option<usize> {
    for arg in std::env::args().skip(1) {
        if let Some(v) = arg.strip_prefix("--perf-probe=") {
            return v.parse::<usize>().ok().filter(|n| *n > 0);
        }
    }
    None
}

/// 启动时是否自动请求管理员权限。
///
/// 默认开启：Windows 上 UIPI 会让非提权进程收不到提权前台窗口的按键
/// （任务管理器等），自动提权后双击 Ctrl 才能正常工作。UAC 确认框无法绕过，
/// 用户取消时按普通权限继续启动。
///
/// 以下情况不请求：
/// - `--elevated-restart`：本次就是提权重启出来的，避免循环；
/// - `--tray`：开机自启，登录时不该弹 UAC；
/// - `--bench` / `--capture` / `--capture-rect` / `--perf-*`：开发与验收脚本，
///   UAC 会挡住自动化；
/// - `--no-elevate` 或环境变量 `PADADA_NO_ELEVATE`：手动关闭。
fn auto_elevate_allowed(args: &[String], env_off: bool) -> bool {
    if env_off {
        return false;
    }
    !args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--no-elevate" | "--elevated-restart" | "--tray" | "--bench" | "--capture" | "-c" | "--components"
        ) || arg.starts_with("--perf-report")
            || arg.starts_with("--perf-probe=")
            || arg.starts_with("--capture-rect=")
    })
}

/// 资源管理器「打开方式」/命令行传入的图片：取第一个存在的图片路径，忽略所有 --flag。
fn initial_image_path() -> Option<std::path::PathBuf> {
    image_path_from_args(std::env::args().skip(1))
}

fn image_path_from_args<I: IntoIterator<Item = String>>(args: I) -> Option<std::path::PathBuf> {
    for arg in args {
        if arg.starts_with('-') {
            continue;
        }
        let path = std::path::PathBuf::from(&arg);
        let is_image = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| {
                matches!(
                    e.to_ascii_lowercase().as_str(),
                    "png" | "jpg" | "jpeg"
                )
            });
        if is_image && path.is_file() {
            return Some(path);
        }
    }
    None
}


/// 仅调试：组件总览（`--components`）。
fn gallery_mode() -> bool {
    std::env::args().skip(1).any(|a| a == "--components")
}

/// 仅调试：组件总览分页（`--gallery-page=N`，0 起）。
fn gallery_page_arg() -> Option<usize> {
    for arg in std::env::args().skip(1) {
        if let Some(v) = arg.strip_prefix("--gallery-page=") {
            return v.parse::<usize>().ok();
        }
    }
    None
}

/// 仅调试：覆盖 egui 缩放（`--ui-zoom=1.0` / `1.5`），用来出 100%/150% DPI 组件截图。
fn ui_zoom_override() -> Option<f32> {
    for arg in std::env::args().skip(1) {
        if let Some(v) = arg.strip_prefix("--ui-zoom=") {
            return v.parse::<f32>().ok().filter(|z| *z > 0.1 && *z <= 4.0);
        }
    }
    None
}
fn initial_mode() -> Option<app::Mode> {
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--settings" | "-s" => return Some(app::Mode::Settings),
            "--components" => return Some(app::Mode::Settings),
            "--capture" | "-c" => return Some(app::Mode::Capture),
            // 开机自启：只驻留托盘，不弹窗口。
            "--tray" => return Some(app::Mode::Hidden),
            _ => {}
        }
    }
    // 用户双击启动：直接打开设置窗口（关闭即隐藏到托盘）。
    // 之前默认进隐藏态，托盘图标又常被折进溢出区，体感就是“双击了没反应”。
    Some(app::Mode::Settings)
}

/// 窗口图标：品牌图解码成 RGBA8，交给外壳设到每个原生窗口上。
///
/// 不依赖 exe 资源是否被 Explorer 认出来：任务栏、Alt-Tab、窗口缩略图
/// 读的都是这张图。解码失败只是没有图标，不影响启动。
fn window_icon() -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(include_bytes!("../../padada-ui/assets/brand/app-icon.png"))
        .ok()?
        .to_rgba8();
    Some((img.width(), img.height(), img.into_raw()))
}

/// 发行版是 GUI 子系统、panic=abort：崩溃时 stderr 没人看得到。
/// 装一个 panic hook 把现场写进数据目录的 crash.log，方便事后定位。
fn install_crash_log() {
    std::panic::set_hook(Box::new(|info| {
        let dir = padada_platform::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let msg = format!("[{secs}] {info}\n");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("crash.log"))
            .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
    }));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    install_crash_log();
    // 离线汇总：不建窗口、不抢单实例锁，读完文件就退出。
    if let Some(path) = perf_report_path() {
        if app::timing::print_report(&path) {
            return Ok(());
        }
        return Err(format!("读不到性能轨迹文件：{}", path.display()).into());
    }
    // ---- 单实例：同一台机器只允许一个 padada ----
    // 必须在创建窗口、装热键之前做：否则第二个实例会先抢走全局热键、
    // 先把剪贴板轮询跑起来，再自己退出，留下一地副作用。
    //
    // 提权重启（`--elevated-restart`）时，旧进程刚被要求退出、锁可能还没放：
    // 此时不要把自己当成"第二个实例"退掉，短暂重试即可。
    let relaunched = std::env::args().any(|a| a == padada_platform::elevation::RESTART_FLAG);
    let mut acquired = None;
    let mut waited_ms = 0u32;
    loop {
        match padada_platform::single_instance::acquire(&instance_lock_path()) {
            Ok(Some(guard)) => {
                acquired = Some(guard);
                break;
            }
            Ok(None) => {
                if relaunched && waited_ms < 3000 {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    waited_ms += 100;
                    continue;
                }
                // 已经有实例在跑：带图片就请它打开图片，否则把设置窗叫到前台。
                if let Some(image) = initial_image_path() {
                    request_open_image(&image);
                } else {
                    request_show_settings();
                }
                return Ok(());
            }
            Err(e) => {
                // 锁文件写不了（只读目录/权限问题）不该让程序起不来，
                // 只是退化成"允许多开"，并把原因写进日志。
                eprintln!("{}: 单实例锁不可用（{e}），继续启动", padada_core::brand::NAME);
                break;
            }
        }
    }
    let _instance = acquired;

    // ---- 启动时自动提权（Windows）----
    // UIPI 会挡住非提权进程对提权前台窗口的按键观察，自动提权后双击 Ctrl
    // 才能在任务管理器等窗口上生效。必须放在单实例锁**之后**：已经有实例
    // 在跑时应当先把它叫出来，而不是白弹一次 UAC。
    // 新实例带 `--elevated-restart`，会在本进程释放锁之前重试取锁。
    let args: Vec<String> = std::env::args().skip(1).collect();
    if padada_platform::elevation::elevation_supported()
        && auto_elevate_allowed(&args, std::env::var_os("PADADA_NO_ELEVATE").is_some())
        && !padada_platform::elevation::is_elevated()
    {
        match padada_platform::elevation::relaunch_elevated() {
            Ok(()) => {
                // 先让出新实例正在抢的单实例锁，再退出。
                drop(_instance);
                return Ok(());
            }
            Err(e) => {
                // 用户取消 UAC 不是故障：本次按普通权限继续。
                eprintln!(
                    "{}: 未获得管理员权限（{e}），以普通权限启动",
                    padada_core::brand::NAME
                );
            }
        }
    }

    // 改名前的遗留文件（ccwin.lock / show-settings.req）：留着会让"谁是主实例"
    // 看起来有两份，顺手清掉。只删这两个固定名字，不碰用户数据。
    {
        let dir = padada_platform::data_dir();
        for legacy in ["ccwin.lock", "show-settings.req"] {
            let p = dir.join(legacy);
            if p.exists() {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    // 换肤：`--skin=light` / `--skin=/path/theme.json`，或环境变量 PADADA_SKIN，
    // 或 <数据目录>/theme.json（有就用）。失败只提示，不阻止启动。
    let skin_spec = std::env::args()
        .find_map(|a| a.strip_prefix("--skin=").map(str::to_owned))
        .or_else(|| std::env::var("PADADA_SKIN").ok())
        .or_else(|| {
            let p = padada_platform::storage::data_dir().join("theme.json");
            p.exists().then(|| p.display().to_string())
        });
    if let Some(spec) = skin_spec {
        match padada_ui::theme::apply_skin(&spec) {
            Ok(how) => eprintln!("[{}] 皮肤已应用（{how}）：{spec}", padada_core::brand::NAME),
            Err(e) => eprintln!("[{}] 皮肤未应用：{e}（继续用默认深色）", padada_core::brand::NAME),
        }
    } else {
        // 没有 --skin / 环境变量 / theme.json 时，按设置里的外观主题启动。
        let pref = padada_platform::storage::load_settings().theme;
        let spec = match pref {
            padada_core::ThemePref::Light => "light",
            padada_core::ThemePref::Dark => "dark",
            padada_core::ThemePref::System => {
                if padada_platform::system_theme_dark().unwrap_or(true) {
                    "dark"
                } else {
                    "light"
                }
            }
        };
        let _ = padada_ui::theme::apply_skin(spec);
    }

    let initial = initial_mode();
    let initial_tab = initial_tab();
    let initial_scroll = initial_scroll();

    // 以设置态启动时，窗口在创建那一刻就用目标尺寸与居中位置。
    // 先以 220×120 藏在屏幕外、首帧再挪过去的话，Windows 会先把屏幕外
    // 的窗口夹回默认位置，用户能看到一次明显的跳动（甚至先闪在屏幕角落）。
    let mut options = padada_shell::WindowOptions {
        title: padada_core::brand::NAME.to_owned(),
        inner_size: (220.0, 120.0),
        min_inner_size: None,
        position: Some((-4000.0, -4000.0)),
        decorations: false,
        resizable: false,
        always_on_top: true,
        icon: window_icon(),
    };
    if matches!(initial, Some(app::Mode::Settings)) {
        let w = padada_ui::layout::WINDOW_W;
        let h = padada_ui::layout::WINDOW_H;
        let bounds = padada_platform::monitors()
            .iter()
            .find(|m| m.primary)
            .map(|m| m.bounds)
            .unwrap_or(padada_core::Rect::new(0.0, 0.0, 1920.0, 1080.0));
        options.inner_size = (w, h);
        options.min_inner_size = Some((
            padada_ui::layout::WINDOW_MIN_W,
            padada_ui::layout::WINDOW_MIN_H,
        ));
        options.resizable = true;
        options.position = Some((
            bounds.x + bounds.w / 2.0 - w / 2.0,
            bounds.y + bounds.h / 2.0 - h / 2.0,
        ));
    }

    // 字体必须在创建窗口前就绪：核心层导出用同一套字体，保证「预览 = 导出」。
    // 字体文件位置是平台差异，统一由平台层提供，core 只接收字节。
    // 导出字体本身是懒解析的（init_fonts 只存字节），这里不会同步解析 750ms。
    export::init_fonts(
        padada_platform::cjk_font().map(|(b, _)| b),
        padada_platform::emoji_font().map(|(b, _)| b),
        padada_platform::cjk_bold_font().map(|(b, _)| b),
    );

    // 抓屏后端预热（Windows 桌面复制第一次要建设备，实测 66–94ms）。
    // 放后台线程，不挡启动；等到用户按快捷键时设备已就绪。
    // 直接用 `--capture` 启动时跳过：那一帧马上就要抓，预热只会来抢 GPU 和锁。
    if !matches!(initial, Some(app::Mode::Capture)) {
        padada_platform::prewarm_capture();
    }

    // 探针默认打开采样；但显式设了 PADADA_PERF=0 就按关闭跑（用于开销对照）。
    let probe = perf_probe_count();
    if probe.is_some() && std::env::var_os("PADADA_PERF").is_none() {
        std::env::set_var("PADADA_PERF", "1");
    }

    let ctx = egui::Context::default();
    let mut app = app::App::new(&ctx, initial, initial_tab, initial_scroll);
    app.set_dev_capture_rect(initial_capture_rect());
    app.set_gallery(gallery_mode());
    app.set_gallery_page(gallery_page_arg());
    let ui_zoom = ui_zoom_override();
    app.set_ui_zoom(ui_zoom);
    if let Some(z) = ui_zoom {
        // egui 缩放：ppp = 原生 scale × zoom。原生 200% 时 0.5→100%、0.75→150%。
        ctx.set_zoom_factor(z);
    }
    if let Some(path) = initial_image_path() {
        app.set_initial_image(path);
    }
    if let Some(count) = probe {
        app.set_perf_probe(count);
    }
    padada_shell::run_with(ctx, app, options)
}
#[cfg(test)]
mod tests {
    use super::auto_elevate_allowed;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn auto_elevation_is_on_for_interactive_launches() {
        assert!(auto_elevate_allowed(&args(&[]), false));
        assert!(auto_elevate_allowed(&args(&["--settings"]), false));
        assert!(auto_elevate_allowed(&args(&["--skin=light"]), false));
    }

    #[test]
    fn auto_elevation_skips_autostart_dev_and_explicit_off() {
        for list in [
            &["--tray"][..],
            &["--elevated-restart"][..],
            &["--bench"][..],
            &["--capture"][..],
            &["-c"][..],
            &["--capture-rect=1,2,3,4"][..],
            &["--perf-report"][..],
            &["--perf-report=x.json"][..],
            &["--perf-probe=10"][..],
            &["--no-elevate"][..],
        ] {
            assert!(!auto_elevate_allowed(&args(list), false), "{list:?}");
        }
        assert!(!auto_elevate_allowed(&args(&[]), true));
    }
}

#[cfg(test)]
mod initial_image_tests {
    use super::image_path_from_args;

    #[test]
    fn first_existing_image_wins_and_flags_are_ignored() {
        let dir = std::env::temp_dir().join(format!(
            "padada-args-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.png");
        let b = dir.join("b.JPG");
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"x").unwrap();
        let args = vec![
            "--settings".to_string(),
            dir.to_string_lossy().into_owned(),
            a.to_string_lossy().into_owned(),
            b.to_string_lossy().into_owned(),
        ];
        assert_eq!(image_path_from_args(args), Some(a));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
