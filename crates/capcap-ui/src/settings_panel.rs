//! 设置窗口：外壳（侧栏 + 内容区）+ 各页内容。
//!
//! 只做呈现与意图映射：状态在 app 层，这里只读 view、写 action。
//! 所有行/卡片/开关都取自 `widgets`，本文件不允许出现自绘开关或自绘卡片，
//! 否则 12 个页面迟早会出现 12 套高度和圆角。

use std::collections::HashMap;

use capcap_core::i18n::tr;
use capcap_core::shortcut::{Action, Trigger};
use capcap_core::{Lang, Settings};
use egui::{
    pos2, vec2, Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder,
};

use crate::nav_icons::{self, NavIcon};
use capcap_core::{PermissionKind, PermissionState};
use crate::theme::{self, cr};
use crate::widgets;

// 几何不在本文件定义：全部来自 `layout`（唯一真源）。
use crate::layout::content::{
    BOTTOM as CONTENT_BOTTOM, PANEL_BOTTOM, PANEL_PAD, PANEL_RADIUS, PANEL_RIGHT, PANEL_TOP,
    PANEL_X, SCROLLBAR_BOTTOM, SCROLLBAR_INSET, SCROLLBAR_W,
};
use crate::layout::side::{
    BOTTOM as SIDE_BOTTOM, GROUP_GAP, ICON_DY, ICON_LEFT, ITEM_GAP, ITEM_H, ITEM_INSET, ITEM_INSET_RIGHT,
    PAD as SIDE_PAD, QUIT_CENTER_Y, TEXT_LEFT, TOP as SIDE_TOP, W as SIDE_W,
};
use crate::layout::WINDOW_RADIUS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    General,
    Shortcuts,
    Toolbar,
    Capture,
    Recording,
    History,
    Files,
    ImageHost,
    Ocr,
    Translate,
    Permission,
    About,
}

impl SettingsTab {
    /// 全部页面 id。含尚未做成的页，只给 `--tab=` 深链接用，不进侧栏。
    pub const ALL: [SettingsTab; 12] = [
        SettingsTab::General,
        SettingsTab::Shortcuts,
        SettingsTab::Toolbar,
        SettingsTab::Capture,
        SettingsTab::Recording,
        SettingsTab::History,
        SettingsTab::Files,
        SettingsTab::ImageHost,
        SettingsTab::Ocr,
        SettingsTab::Translate,
        SettingsTab::Permission,
        SettingsTab::About,
    ];

    /// 侧栏实际列出的页面：只放已经能用的，分三组（偏好 / 截图 / 关于）。
    pub const MENU: [SettingsTab; 7] = [
        SettingsTab::General,
        SettingsTab::Shortcuts,
        SettingsTab::Toolbar,
        SettingsTab::Capture,
        SettingsTab::History,
        SettingsTab::Files,
        SettingsTab::About,
    ];

    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            SettingsTab::General => tr(lang, "通用", "General"),
            SettingsTab::Shortcuts => tr(lang, "快捷键", "Shortcuts"),
            SettingsTab::Toolbar => tr(lang, "工具栏", "Toolbar"),
            SettingsTab::Capture => tr(lang, "截图与贴图", "Capture & Pin"),
            SettingsTab::Recording => tr(lang, "录制", "Recording"),
            SettingsTab::History => tr(lang, "历史记录", "History"),
            SettingsTab::Files => tr(lang, "文件与输出", "Files & Output"),
            SettingsTab::ImageHost => tr(lang, "图床", "Image Host"),
            SettingsTab::Ocr => tr(lang, "文字识别", "OCR"),
            SettingsTab::Translate => tr(lang, "翻译", "Translate"),
            SettingsTab::Permission => tr(lang, "权限", "Permissions"),
            SettingsTab::About => tr(lang, "关于", "About"),
        }
    }

    pub fn icon(self) -> NavIcon {
        match self {
            SettingsTab::General => NavIcon::General,
            SettingsTab::Shortcuts => NavIcon::Keyboard,
            SettingsTab::Toolbar => NavIcon::Sliders,
            SettingsTab::Capture => NavIcon::Capture,
            SettingsTab::Recording => NavIcon::Record,
            SettingsTab::History => NavIcon::History,
            SettingsTab::Files => NavIcon::Output,
            SettingsTab::ImageHost => NavIcon::ImageHost,
            SettingsTab::Ocr => NavIcon::Ocr,
            SettingsTab::Translate => NavIcon::Translate,
            SettingsTab::Permission => NavIcon::Shield,
            SettingsTab::About => NavIcon::Info,
        }
    }

    /// 稳定标识，用于调试入口 `--tab=<id>` 与将来的深链接。
    pub fn id(self) -> &'static str {
        match self {
            SettingsTab::General => "general",
            SettingsTab::Shortcuts => "shortcuts",
            SettingsTab::Toolbar => "toolbar",
            SettingsTab::Capture => "capture",
            SettingsTab::Recording => "recording",
            SettingsTab::History => "history",
            SettingsTab::Files => "files",
            SettingsTab::ImageHost => "imagehost",
            SettingsTab::Ocr => "ocr",
            SettingsTab::Translate => "translate",
            SettingsTab::Permission => "permission",
            SettingsTab::About => "about",
        }
    }

    pub fn from_id(id: &str) -> Option<SettingsTab> {
        SettingsTab::ALL.into_iter().find(|t| t.id() == id)
    }

    /// 是否为新一组的首项（组前多留 GROUP_GAP）。
    fn starts_group(self) -> bool {
        matches!(self, SettingsTab::Capture | SettingsTab::About)
    }
}

/// 工具栏页拖拽过程中的瞬态状态（app 层持有，UI 每帧读）。
///
/// 只在拖动期间存在，松手即提交 `SettingsAction::ToolbarLayout` 并清空，
/// 所以它不属于任何落盘设置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarDrag {
    pub item: capcap_core::toolbar::ToolbarItem,
    pub from: capcap_core::toolbar::Section,
    /// 最后一次有效落点。松手那一帧 egui 已不再报 `dragged()`，
    /// 所以落点必须逐帧存下来，不能只在拖动帧现算。
    pub target: Option<(capcap_core::toolbar::Section, usize)>,
}

/// 右键工具格弹出的菜单状态（由 app 层持有，UI 层只读）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarMenu {
    pub item: capcap_core::toolbar::ToolbarItem,
    /// 右键落点（屏幕坐标）：菜单以它为锚弹出
    pub at: egui::Pos2,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    Close,
    ClearHistory,
    CopyHistory(String),
    EditHistory(String),
    ChooseSaveDir,
    ResetSaveDir,
    OpenSaveDir,
    Lang(Lang),
    AutoStart(bool),
    ShowMenuBarIcon(bool),
    /// 开始录制某个动作的快捷键
    ShortcutRecord(Action),
    /// 清空某个动作的快捷键
    ShortcutClear(Action),
    /// 全部恢复默认绑定
    ShortcutsReset,
    /// 工具栏布局变更（拖拽排序 / 跨栏移动后提交）
    ToolbarLayout(Box<capcap_core::toolbar::ToolbarLayout>),
    /// 工具栏布局恢复出厂
    ToolbarReset,
    /// 打开系统设置里某一项授权面板
    OpenPermission(PermissionKind),
    /// 文件与输出页：选择截图保存目录 / 在 Finder 中显示截图目录
    PickSaveDir,
    RevealSaveDir,
    /// 同上，录制目录
    PickRecordDir,
    RevealRecordDir,
    /// 「在 Finder 中显示」开关
    ShowInFinder(bool),
    /// 翻译页有改动（开关 / 收起展开 / 字段 / 清空保存）需要落盘
    TranslateChanged,
    /// 文字识别页：换了 OCR 提供商
    OcrProvider(capcap_core::ocr::OcrProvider),
    /// 图床页有改动（开关 / 字段 / 保存 / 设为默认）需要立刻落盘
    ImageHostSaved,
    /// 「询问保存位置」开关
    AskSavePath(bool),
    /// 截图质量：上传 / 保存到文件 / 复制到剪贴板
    QualityUpload(capcap_core::settings::OutputQuality),
    QualitySave(capcap_core::settings::OutputQuality),
    QualityClipboard(capcap_core::settings::OutputQuality),
    /// 文件名规则：预设 / 模板 / 变量变更（app 层直接读 settings 落盘）
    FileNaming,
    /// 历史记录页：图片 / 文本条数滑杆改动，需要立刻落盘
    HistoryLimit,
    /// 录制页：格式 / 系统音频 / 麦克风 / 输入设备
    RecordFormat(capcap_core::settings::RecordFormat),
    RecordSystemAudio(bool),
    RecordMic(bool),
    MicDevice(Option<String>),
    /// 录制某个工具的快捷键
    ToolbarShortcutRecord(capcap_core::toolbar::ToolbarItem),
    /// 清除某个工具的快捷键
    ToolbarShortcutClear(capcap_core::toolbar::ToolbarItem),
    /// 右键某个工具格：请求弹出上下文菜单
    ToolbarMenuOpen {
        item: capcap_core::toolbar::ToolbarItem,
        at: egui::Pos2,
    },
    /// 关掉上下文菜单（点别处 / Esc）
    ToolbarMenuClose,
    /// 截图与贴图页：倒计时秒数
    CountdownSecs(u32),
    /// 窗口截图阴影开关
    WindowShadow(bool),
    /// 投影大小（1 - 70）
    ShadowSize(u32),
    /// 贴图跨桌面显示
    PinAllSpaces(bool),
}

pub struct SettingsView<'a> {
    pub settings: &'a mut Settings,
    pub history: &'a [capcap_core::HistoryEntry],
    pub thumbs: &'a HashMap<String, egui::TextureHandle>,
    pub tab: &'a mut SettingsTab,
    pub version: &'a str,
    pub data_dir: &'a str,
    /// 正在录制的动作（由 app 层持有）
    pub recording: Option<Action>,
    /// 正在录制快捷键的工具栏项目（由 app 层持有）
    pub recording_tool: Option<capcap_core::toolbar::ToolbarItem>,
    /// 首帧把内容区滚到这个偏移（调试/截图用，用完由调用方清空）
    pub scroll_init: &'a mut Option<f32>,
    /// 工具栏页正在拖拽的项目（app 层持有）
    pub toolbar_drag: &'a mut Option<ToolbarDrag>,
    /// 工具栏页右键菜单（app 层持有）
    pub toolbar_menu: Option<ToolbarMenu>,
    /// 三项系统授权状态（辅助功能 / 屏幕录制 / 麦克风），由 app 层查询后注入。
    ///
    /// UI 层不查系统：`capcap-ui` 一个 OS 调用都不许有（铁律三）。
    pub permissions: [PermissionState; 3],
    /// 文件与输出页要显示的目录文案（`~/Documents/screenshots` 形式）。
    /// 由 app 层从 platform 取真实目录后注入 —— UI 层不碰路径（铁律三）。
    pub save_dir_label: &'a str,
    pub record_dir_label: &'a str,
    /// 文件名预览用的当前时刻与尺寸（app 层从平台时钟取值注入 —— UI 层不取系统时间）。
    pub naming: &'a capcap_core::naming::ExpandCtx,
    /// 「变量」按钮把变量插进哪个输入框：0 = 图片，1 = 录制（app 层持有，跨帧记住）。
    pub naming_target: &'a mut u8,
    /// 录制页「麦克风输入设备」可选设备名（app 层从平台枚举后注入 —— UI 层不碰 CoreAudio）。
    /// 空表示只有「系统默认」。
    pub mic_devices: &'a [String],
    /// 当前墙上时钟 `HH:MM:SS`，由 app 层查平台注入（UI 不碰系统时间，铁律三）。
    pub clock: &'a str,
}

pub fn show(ui: &mut Ui, view: &mut SettingsView) -> Vec<SettingsAction> {
    let mut actions = Vec::new();
    let full = ui.max_rect();
    let lang = view.settings.lang;

    // 整窗不透明、四角不挖空。以前靠透明窗口做圆角，在 Windows 上
    // 分层合成会让拖动和点击发黏，所以外壳改成铺满矩形。
    ui.painter()
        .rect_filled(full, cr(0), theme::window_bg());
    ui.painter().rect_stroke(
        full,
        cr(0),
        Stroke::new(1.0, theme::stroke_subtle()),
        StrokeKind::Inside,
    );

    // 无系统标题栏：38pt 可拖拽顶栏，左边是产品名，右边是关闭。
    let bar = Rect::from_min_size(full.min, vec2(full.width(), SIDE_TOP));
    // 顶栏底色比窗口底暗一档（真机 (31,38,51) vs (35,43,56)）：没有这层，
    // 侧栏和顶栏会糊成一整块，看着"没有标题栏"。
    let bar_in = bar.shrink(1.0);
    widgets::paint_horizontal_gradient(
        ui.painter(),
        bar_in,
        theme::titlebar_bg(),
        theme::titlebar_bg_right(),
    );
    widgets::paint_corner_arcs(ui.painter(), bar_in, WINDOW_RADIUS as f32, theme::window_bg());
    let drag = ui.interact(bar, ui.scope_id().with("settings-drag"), Sense::drag());
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if paint_title_bar(ui, full, lang) {
        actions.push(SettingsAction::Close);
    }

    // ---- 侧栏面板 ----
    let panel = Rect::from_min_size(
        full.min + vec2(SIDE_PAD, SIDE_TOP),
        vec2(SIDE_W, (full.height() - SIDE_TOP - SIDE_BOTTOM).max(240.0)),
    );
    // 侧栏底是真机 vibrancy 材质的近似：**纵向渐变**（上 (41,56,78) → 下 (35,49,69)）。
    // egui 没有"圆角渐变矩形"，所以先铺直角渐变，再用窗口底色把四个角削圆
    // —— 与侧栏图标底衬用的是同一套办法（`paint_vertical_gradient` + `paint_corner_arcs`）。
    widgets::paint_vertical_gradient(
        ui.painter(),
        panel,
        theme::panel_side_top(),
        theme::panel_side_bottom(),
    );
    widgets::paint_corner_arcs(ui.painter(), panel, 14.0, theme::window_bg());

    // 侧栏只列已实现的页面，一屏放得下；滚动区仍留着，项数变多时不用再改结构。
    // 列表底边必须停在「退出应用」上沿：否则后面几项会滚到退出按钮底下，
    // 文字互相压住（这是上次改坏的地方——看着像"文字只显示半截"）。
    let list_rect = Rect::from_min_max(
        panel.min + vec2(ITEM_INSET, crate::layout::side::LIST_TOP),
        pos2(
            panel.max.x - ITEM_INSET_RIGHT,
            crate::layout::nav_list_bottom(),
        ),
    );
    // 选中的 tab 若不在可见区，列表要滚过去——否则 `--tab=permission` 打开时
    // 高亮的「权限」压根看不见，只有标题变了（真机是滑过去露出来的）。
    // 只在 tab 变化的那一帧滚，用户手动滚列表不会被拽回去。
    // 用**全局固定 id**，不要从 `ui.scope_id()` 派生：侧栏一旦被包进别的 scope，
    // 派生 id 就会跟着变，`last_tab` 读到 None，同样退化成"每帧 reveal"。
    let nav_scan_key = egui::Id::unique("ccwin-settings-nav-last-tab");
    // **类型必须对齐**：下面 `insert_temp` 存的是 `Option<usize>`，这里读也必须是
    // `Option<usize>`。之前写成 `let last: Option<usize> = get_temp(..)`，等于向
    // 类型表要 `usize`，而存进去的是 `Option<usize>`，取不到就永远返回 None ——
    // 于是每一帧都判定成"换了 tab"，每帧都 `scroll_to_me`。
    // 表现：左侧菜单鼠标滚轮一滚，下一帧立刻被拽回选中项，一直在跳。
    let last_tab: Option<Option<usize>> = ui.ctx().data(|d| d.get_temp(nav_scan_key));
    let cur_tab = SettingsTab::MENU.iter().position(|t| *t == *view.tab);
    let need_reveal = last_tab.flatten() != cur_tab;

    ui.scope_builder(
        UiBuilder::new()
            .max_rect(list_rect)
            .layout(Layout::top_down(Align::LEFT)),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            egui::ScrollArea::vertical()
                .id_salt("settings-nav")
                // 侧栏 12 项永远放得下，原版没有滚动条；不显式隐藏会跟着全局
                // "常显滚动条"露出一条竖条，看起来像贴错位置。
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    for (i, tab) in SettingsTab::MENU.iter().enumerate() {
                        if i > 0 {
                            ui.add_space(if tab.starts_group() { GROUP_GAP } else { ITEM_GAP });
                        }
                        // 原版每组之间有一条 1px 淡线：缺了它，三组会连成一片。
                        if i > 0 && tab.starts_group() {
                            let y = ui.cursor().top() - GROUP_GAP / 2.0
                                + crate::layout::side::NAV_SEP_DY;
                            widgets::paint_nav_sep(
                                ui.painter(),
                                ui.max_rect().min.x,
                                ui.max_rect().max.x,
                                y,
                            );
                        }
                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(ui.available_width(), ITEM_H),
                            Sense::click(),
                        );
                        let selected = *view.tab == *tab;
                        paint_nav_item(ui, rect, *tab, lang, selected, resp.hovered());
                        if resp.clicked() {
                            *view.tab = *tab;
                        }
                        if selected && need_reveal {
                            // 只有**首屏装不下**的项才滚（纯算术，别用 clip_rect 判断：
                            // ScrollArea 内的 clip 在 allocate 那一帧还没更新，会误判成
                            // "看不见"，于是打开「录制」这种第 5 项时列表也被拽走，
                            // 侧栏首项从「通用」变成「录制」——整窗对比一眼就不一样。
                            let visible = (list_rect.height() / (ITEM_H + ITEM_GAP)).floor() as usize;
                            if i + 1 > visible {
                                // **最小位移**：只把项送到列表**底边**就停，不顶到列表最上面。
                                // 真机点第 11 项「权限」时，权限落在 y≈380、贴着列表底沿
                                // （最后一项「关于」甚至被底边裁掉半截）。顶到最上面会让整列
                                // 一次跳 8 个项高——这就是"左边菜单一直在跳"的观感来源。
                                resp.scroll_to_me(Some(egui::Align::Max));
                            }
                        }
                    }
                });
        },
    );

    ui.ctx().data_mut(|d| d.insert_temp(nav_scan_key, cur_tab));

    // 底部固定的「退出应用」：钉在窗口底部（实测文字中线 y=512），
    // 而不是钉在侧栏面板内——原版这一行压在面板圆角下沿上。
    let exit_rect = Rect::from_min_size(
        pos2(panel.min.x + ITEM_INSET, QUIT_CENTER_Y - ITEM_H / 2.0),
        vec2(panel.width() - ITEM_INSET - ITEM_INSET_RIGHT, ITEM_H),
    );
    let exit_resp = ui.interact(exit_rect, ui.scope_id().with("settings-exit"), Sense::click());
    paint_quit_item(ui, exit_rect, lang, exit_resp.hovered());
    if exit_resp.clicked() {
        actions.push(SettingsAction::Close);
    }

    // ---- 内容区大面板 ----
    // 原版右侧是**一整块圆角面板**（x 265→746，y 57→545），页面标题和所有卡片
    // 都画在它里面；只画标题+卡片、不给这块底，右侧会显得"散在窗口上"。
    let content_panel = Rect::from_min_max(
        pos2(panel.max.x + PANEL_X, full.min.y + PANEL_TOP),
        pos2(full.max.x - PANEL_RIGHT, full.max.y - PANEL_BOTTOM),
    );
    ui.painter().rect_filled(content_panel, cr(PANEL_RADIUS), theme::content_panel());
    ui.painter().rect_stroke(
        content_panel,
        cr(PANEL_RADIUS),
        Stroke::new(1.0, theme::stroke_subtle()),
        StrokeKind::Inside,
    );

    // 真机滚动条是 AppKit 的 **overlay scroller**：浮在内容上、**不占位**。
    // 实测八页（通用/快捷键/工具栏/截图与贴图/录制/历史记录/文件与输出/图床）
    // 卡片右描边一律 x=723，需要滚动的页也不例外。
    // 早先用"上一帧是否出现滚动条"去收窄内容区 17px，结果所有长页面的卡片
    // 都比真机窄 —— 这就是"右边大方框尺寸对不上"的根因，已彻底删除。
    let reserved = 0.0_f32;

    // 标题与卡片贴在面板内边距里（原版标题 x=272，面板左 265）。
    let content = Rect::from_min_max(
        pos2(content_panel.min.x + PANEL_PAD, full.min.y + 59.0),
        pos2(
            content_panel.max.x - PANEL_PAD - reserved,
            full.max.y - CONTENT_BOTTOM,
        ),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(content)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.spacing_mut().item_spacing = vec2(0.0, 0.0);

    widgets::page_title(&mut child, view.tab.title(lang));
    child.add_space(crate::layout::content::TITLE_GAP);

    // 滚动条拖拽产生的目标偏移（上一帧按下时算出，下一帧生效）。
    // ScrollArea 的 `State.offset` 在 egui 0.37 里是私有字段，不能直接改，
    // 只能用构建器每帧喂一个值，所以必须先把目标存在 ctx 里。
    let sb_drag_id = egui::Id::unique("ccwin-scrollbar-drag");
    let sb_target: Option<f32> = ui.ctx().data(|d| d.get_temp(sb_drag_id));

    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("settings-content")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, false]);
    // `--scroll=9999` 的含义是「滚到底」。首帧内容高度还没算出来，直接给 offset
    // 会被夹到 0；而且 `scroll_init` 只用一次，所以要把"贴底"记在 ctx 里逐帧生效。
    let stick_id = egui::Id::unique("settings-stick-bottom");
    // 只 take 一次：早先这里 take 过一次、下面又 take，第二次永远是 None，
    // 结果 `--scroll=<px>` 完全不生效（只有贴底那条分支还能跑）。
    let init_offset = view.scroll_init.take();
    if let Some(offset) = init_offset {
        ui.ctx()
            .data_mut(|d| d.insert_temp(stick_id, offset > 9000.0));
    }
    let stick = ui.ctx().data(|d| d.get_temp::<bool>(stick_id)).unwrap_or(false);
    if stick {
        scroll = scroll.stick_to_bottom(true);
    } else if let Some(offset) = init_offset {
        scroll = scroll.vertical_scroll_offset(offset);
    }
    if let Some(target) = sb_target {
        // 拖拽期间的偏移由指针位置决定，直接接管；松手后由 `scrollbar_interact`
        // 返回 None，这里就不再喂值，滚动区回归自己的滚轮/惯性逻辑。
        scroll = scroll.vertical_scroll_offset(target);
    }
    let sc = scroll.show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 12.0);
            match *view.tab {
                SettingsTab::General => general(ui, view, &mut actions),
                SettingsTab::Shortcuts => shortcuts(ui, view, &mut actions),
                SettingsTab::Toolbar => toolbar_tab(ui, view, &mut actions),
                SettingsTab::Capture => capture_tab(ui, view, &mut actions),
                SettingsTab::Recording => recording_tab(ui, view, &mut actions),
                SettingsTab::History => history_tab(ui, view, &mut actions),
                SettingsTab::Files => files_tab(ui, view, &mut actions),
                SettingsTab::ImageHost => imagehost_tab(ui, view, &mut actions),
                SettingsTab::About => about(ui, view),
                SettingsTab::Permission => permission_tab(ui, view, &mut actions),
                SettingsTab::Ocr => ocr_tab(ui, view, &mut actions),
                SettingsTab::Translate => translate_tab(ui, view, &mut actions),
            }
            // 滚动内容底部内边距：真机滚到底时最后一张卡底距视口底 14px
            // （卡3 底 523、视口底 537）。不写死在各页，统一放这里。
            ui.add_space(crate::layout::content::SCROLL_PAD_BOTTOM);
        });

    // 滚动条：纵向与**滚动视口**完全重合（track 顶 93、底 536），
    // 横向贴面板右描边内 3px（条 x 732..742）；需要滚动时**常显**（真机就是常显），
    // 但**不占位**。绘制一律走 widgets::paint_scrollbar。
    let track = Rect::from_min_max(
        pos2(
            content_panel.max.x - SCROLLBAR_INSET - SCROLLBAR_W,
            sc.inner_rect.min.y,
        ),
        pos2(
            content_panel.max.x - SCROLLBAR_INSET,
            sc.inner_rect.max.y - SCROLLBAR_BOTTOM,
        ),
    );
    let cur_off = sc.state.clamped_offset().y;
    let view_h = track.height();
    widgets::paint_scrollbar(
        ui.painter(),
        track,
        cur_off,
        sc.content_size.y,
        view_h,
    );
    // 命中区与绘制共用 `scrollbar_thumb` 的几何：画在哪就能在哪按下去。
    if let Some(target) =
        widgets::scrollbar_interact(ui, track, cur_off, sc.content_size.y, view_h)
    {
        ui.ctx().data_mut(|d| d.insert_temp(sb_drag_id, target));
        ui.ctx().request_repaint();
    } else {
        ui.ctx().data_mut(|d| d.remove_temp::<f32>(sb_drag_id));
    }

    // 右键菜单必须画在最后（Foreground 层），否则会被滚动区与卡片压住
    if let Some(menu) = view.toolbar_menu {
        let labels = [
            tr(lang, "录制快捷键", "Record Shortcut"),
            tr(lang, "清除快捷键", "Clear Shortcut"),
        ];
        match crate::context_menu::show(
            ui.ctx(),
            ui.scope_id().with("toolbar-context-menu"),
            menu.at,
            &labels,
            full,
        ) {
            crate::context_menu::Outcome::Chosen(0) => {
                actions.push(SettingsAction::ToolbarShortcutRecord(menu.item));
            }
            crate::context_menu::Outcome::Chosen(1) => {
                actions.push(SettingsAction::ToolbarShortcutClear(menu.item));
            }
            crate::context_menu::Outcome::Dismissed => {
                actions.push(SettingsAction::ToolbarMenuClose);
            }
            crate::context_menu::Outcome::Open
            | crate::context_menu::Outcome::Chosen(_) => {}
        }
    }

    actions
}

/// 顶栏：左侧产品名，右侧关闭。返回 true 表示点了关闭。
fn paint_title_bar(ui: &mut Ui, full: Rect, lang: Lang) -> bool {
    use crate::layout::side as sl;
    let close = Rect::from_min_size(
        pos2(
            full.max.x - sl::TITLE_CLOSE_INSET - sl::TITLE_CLOSE,
            full.min.y + (sl::TOP - sl::TITLE_CLOSE) / 2.0,
        ),
        vec2(sl::TITLE_CLOSE, sl::TITLE_CLOSE),
    );
    let resp = ui.interact(close, ui.scope_id().with("settings-close"), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(close, cr(sl::TITLE_CLOSE_RADIUS), theme::tile_hover());
    }
    let g = close.shrink(sl::TITLE_CLOSE_PAD);
    let mark = Stroke::new(sl::TITLE_MARK_STROKE, theme::text());
    p.line_segment([g.min, g.max], mark);
    p.line_segment([pos2(g.max.x, g.min.y), pos2(g.min.x, g.max.y)], mark);

    let name_rect = Rect::from_min_max(
        pos2(full.min.x + sl::TITLE_TEXT_X, full.min.y),
        pos2(close.min.x - sl::TITLE_TEXT_GAP, full.min.y + sl::TOP),
    );
    widgets::text_ink_left(
        p,
        name_rect,
        capcap_core::brand::display(lang),
        theme::title_font(theme::size::BODY),
        theme::text(),
        name_rect.width(),
    );
    resp.clicked()
}

/// 侧栏条目：选中为蓝色胶囊，图标 + 文字。
///
/// 图标颜色来自 `NavIcon::tint()`，底衬由 `widgets::paint_icon_chip` 统一绘制，
/// 本函数只管"这颗图标放在哪、什么状态"，不再关心色值与圆角。
fn paint_nav_item(ui: &Ui, rect: Rect, tab: SettingsTab, lang: Lang, selected: bool, hovered: bool) {
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, cr(10), theme::nav_selected());
    } else if hovered {
        p.rect_filled(rect, cr(10), theme::tile_hover());
    }
    let icon_center = pos2(rect.min.x + ICON_LEFT, rect.center().y + ICON_DY);
    let glyph = widgets::paint_icon_chip(p, icon_center, selected, hovered);
    // 选中项：底衬是「胶囊底 + 22% 白」，图标仍是白色（不是反色）；
    // 未选中才用各页自己的色调。
    let fg = if selected {
        Color32::WHITE
    } else {
        tab.icon().tint()
    };
    nav_icons::paint(p, tab.icon(), glyph, fg);
    p.text(
        pos2(rect.min.x + TEXT_LEFT, rect.center().y),
        Align2::LEFT_CENTER,
        tab.title(lang),
        theme::text_body_medium(),
        if selected { Color32::WHITE } else { theme::text() },
    );
}

/// 底部「退出应用」：图标与文字都是危险色。
fn paint_quit_item(ui: &Ui, rect: Rect, lang: Lang, hovered: bool) {
    let p = ui.painter();
    // 图标下面那个 26×20 的浅色小方块是原版常驻的（不是 hover 才出现），
    // 少了它这一行会显得"飘在面板外"，配色也和上下不一致。
    let icon_center = pos2(rect.min.x + ICON_LEFT, rect.center().y + ICON_DY);
    let glyph = widgets::paint_icon_chip(p, icon_center, false, hovered);
    nav_icons::paint(p, NavIcon::Quit, glyph, NavIcon::Quit.tint());
    // egui 的 LEFT_CENTER 按行盒居中，中文字形视觉重心比行盒高约 3.5px；
    // 按参考图要把文字压回到视觉中线（实测文字块 506..518）。
    p.text(
        pos2(rect.min.x + TEXT_LEFT, rect.center().y + 3.5),
        Align2::LEFT_CENTER,
        tr(lang, "退出应用", "Quit"),
        theme::text_body_medium(),
        theme::danger(),
    );
}

// ---------------------------------------------------------------------------
// 通用
// ---------------------------------------------------------------------------

fn general(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;

    widgets::card(ui, |ui| {
        // 语言
        let picked = view.settings.lang;
        // 卡片首行：真机首行 48 高，中间行 37（见 layout::row::FIRST_EXTRA）
        if let Some(next) = widgets::row_widget_extra(
            ui,
            tr(lang, "语言", "Language"),
            98.0,
            widgets::ROW_FIRST_EXTRA,
            |ui| {
                widgets::popup_choice(ui, "settings-lang", 98.0, &picked, &Lang::all(), |l| {
                    l.label().to_owned()
                }, None)
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.lang = next;
            actions.push(SettingsAction::Lang(next));
        }

        widgets::sep(ui);
        if widgets::row_toggle(
            ui,
            tr(lang, "显示菜单栏图标", "Show menu bar icon"),
            None,
            &mut view.settings.show_menu_bar_icon,
        ) {
            actions.push(SettingsAction::ShowMenuBarIcon(
                view.settings.show_menu_bar_icon,
            ));
        }

        widgets::sep(ui);
        if widgets::row_toggle(
            ui,
            tr(lang, "开机自动启动", "Launch at login"),
            None,
            &mut view.settings.auto_start,
        ) {
            actions.push(SettingsAction::AutoStart(view.settings.auto_start));
        }

        widgets::sep(ui);
        widgets::row_toggle(
            ui,
            tr(lang, "复制成功后显示提示", "Show toast after copying"),
            Some(tr(
                lang,
                "关闭后不再弹出已添加到剪贴板的提示，错误提示不受影响",
                "When off, the \"copied to clipboard\" toast is hidden; error toasts still show",
            )),
            &mut view.settings.copy_toast,
        );
    });
}

// ---------------------------------------------------------------------------
// 快捷键
// ---------------------------------------------------------------------------

/// 右侧「录制」按钮宽、快捷键胶囊宽、两者之间的间隙，与 capcap 实测一致。
/// 快捷键页的行更高：capcap 实测行节奏 59px（58 + 1px 分隔线）。
const SC_BLOCK_H: f32 = crate::layout::shortcuts::BLOCK_H;
const SC_BLOCK_GAP: f32 = crate::layout::shortcuts::BLOCK_GAP;
const SC_BTN_W: f32 = 44.0;
const SC_CAP_W: f32 = 108.0;
const SC_GAP: f32 = 8.0;
/// 「录制」按钮右端距卡片右沿（实测按钮 649..692，卡片右 723 → 31；早先按 12 画，按钮宽到 58 且贴到卡边）
const SC_BTN_RIGHT: f32 = 31.0;

fn shortcuts(ui: &mut Ui, view: &SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    // 本页节奏由 row_block 自带（块高 + 间隙），外层 item_spacing 必须清零，
    // 否则 47+12+8 = 67 会把每行往下推，基线全部错位。
    ui.spacing_mut().item_spacing.y = 0.0;

    // 原版快捷键页是**每行一个独立圆角块**（块高 47、间隙 12），
    // 不是"一张大卡 + 分隔线"——那是通用页的形态。容器原语共用 widgets::row_block。
    for action in Action::ALL.iter() {
        widgets::row_block(ui, SC_BLOCK_H, SC_BLOCK_GAP, |ui, rect| {
            // 行块内所有元素同一条中线：真机 47 高块里键帽 105..130（中心 117.5），
            // 块 95..141（中心 118）→ 中线 = 块中心 - 0.5。
            // 以前这里 +TEXT_OPTICAL_DY(3) 是给 `Align2::LEFT_CENTER` 补行盒偏差的，
            // 结果整行比真机低 3~4px；现在全部改墨迹居中，不再需要那个补偿。
            let cy = rect.center().y - 0.5;
            widgets::text_ink_left(
                ui.painter(),
                Rect::from_min_max(
                    pos2(rect.min.x + widgets::ROW_PAD, cy - 10.0),
                    pos2(rect.max.x - 160.0, cy + 10.0),
                ),
                action.name(lang),
                theme::text_label(),
                theme::text(),
                f32::INFINITY,
            );

            let btn = Rect::from_center_size(
                pos2(rect.max.x - SC_BTN_RIGHT - SC_BTN_W / 2.0, cy),
                vec2(SC_BTN_W, 26.0),
            );
            let cap = Rect::from_center_size(
                pos2(btn.min.x - SC_GAP - SC_CAP_W / 2.0, cy),
                vec2(SC_CAP_W, 26.0),
            );

            let recording = view.recording == Some(*action);
            let bound = view
                .settings
                .shortcuts
                .get(action.id())
                .and_then(|s| Trigger::parse(s));
            let text = if recording {
                tr(lang, "按下快捷键…", "Press keys…").to_string()
            } else {
                bound
                    .map(|t| t.label(lang))
                    .unwrap_or_else(|| tr(lang, "未设置", "Not set").to_string())
            };

            widgets::paint_key_capsule(ui.painter(), cap, &text, bound.is_none() && !recording);
            let cap_resp = ui.interact(
                cap,
                ui.scope_id().with(("sc-cap", action.id())),
                Sense::click(),
            );
            if cap_resp.clicked() {
                actions.push(SettingsAction::ShortcutRecord(*action));
            }
            if cap_resp.secondary_clicked() {
                actions.push(SettingsAction::ShortcutClear(*action));
            }

            let btn_resp = ui.interact(
                btn,
                ui.scope_id().with(("sc-btn", action.id())),
                Sense::click(),
            );
            widgets::paint_chip(
                ui.painter(),
                btn,
                tr(lang, "录制", "Record"),
                btn_resp.hovered(),
            );
            if btn_resp.clicked() {
                actions.push(SettingsAction::ShortcutRecord(*action));
            }

            // 录制中需要持续重绘，否则按键来了界面不刷新
            if recording {
                ui.ctx().request_repaint();
            }
        });
    }

    ui.add_space(12.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if widgets::chip_button(
            ui,
            tr(lang, "重置为默认", "Reset to defaults"),
            106.0,
        ) {
            actions.push(SettingsAction::ShortcutsReset);
        }
    });
}

// ---------------------------------------------------------------------------
// 工具栏
// ---------------------------------------------------------------------------

/// 工具栏页：预览卡 + 分区卡（三段网格 + 脚注 + 其他编辑操作）+ footer。
///
/// 版式来源：CapCap `ToolbarSettingsPane`（竖向 stack，spacing 8；
/// 卡片内距 16；两张卡片间距 14；标题→说明 2；说明→网格 10；网格→下一节 16）。
/// 所有数字都在 `layout::tool_grid`，本函数只负责顺序与文案。
/// 拖拽的视觉反馈与提交（工具栏页专用）。
///
/// 三件事：
/// 1. 在落点画一根 `INDICATOR_W` 宽的插入线 —— 用线而不是"挤开格子"，
///    避免每帧重排导致行高抖动；
/// 2. 在指针处画"拿起来的那一格"（Tooltip 层，压在所有内容之上）；
/// 3. 松手时用最后一帧存下的落点提交布局。
fn draw_toolbar_drag(
    ui: &Ui,
    view: &mut SettingsView,
    segments: &[(capcap_core::toolbar::Section, Rect, usize, usize)],
    dragging_item: Option<capcap_core::toolbar::ToolbarItem>,
    actions: &mut Vec<SettingsAction>,
) {
    use capcap_core::toolbar::ToolbarLayout;
    use crate::layout::tool_grid as g;

    let Some(drag) = *view.toolbar_drag else {
        return;
    };
    // 拖拽被中断（Esc / 窗口失焦 / 指针被别处吃掉）：既没按住也没松手事件，直接丢弃本次拖拽
    let (down, released) = ui.input(|i| (i.pointer.any_down(), i.pointer.any_released()));
    if !down && !released {
        *view.toolbar_drag = None;
        return;
    }

    // 插入线
    if let Some((section, index)) = drag.target {
        if let Some((_, grid, columns, len)) = segments.iter().find(|(s, _, _, _)| *s == section) {
            let cols = (*columns).max(1);
            let x = if *len > 0 && index >= *len {
                let last = len.saturating_sub(1);
                let r = crate::tool_grid::slot_rect(last, cols).translate(grid.min.to_vec2());
                r.max.x + g::GAP * 0.5
            } else {
                let r = crate::tool_grid::slot_rect(index, cols).translate(grid.min.to_vec2());
                r.min.x - g::GAP * 0.5
            };
            let line = Rect::from_min_max(
                egui::pos2(x - INDICATOR_W * 0.5, grid.min.y),
                egui::pos2(x + INDICATOR_W * 0.5, grid.max.y),
            );
            ui.painter()
                .rect_filled(line, egui::CornerRadius::same(1), theme::accent());
        }
    }

    // 浮起格
    if let Some(item) = dragging_item {
        if let Some(p) = ui.ctx().pointer_interact_pos() {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                ui.scope_id().with("toolbar-drag-ghost"),
            ));
            let slot = Rect::from_center_size(
                p,
                vec2(g::TILE_W, g::TILE_H),
            );
            widgets::paint_surface(
                &painter,
                slot,
                g::TILE_RADIUS,
                theme::tool_tile_hover(),
                Some(theme::accent()),
            );
            let icon_rect = Rect::from_center_size(
                egui::pos2(slot.center().x, slot.min.y + g::ICON_CENTER_DY),
                vec2(g::ICON_SIZE, g::ICON_SIZE),
            );
            crate::tool_icons::paint(
                &painter,
                icon_rect,
                item,
                theme::tool_icon(),
                theme::tool_tile_hover(),
            );
        }
    }

    // 松手提交
    if ui.input(|i| i.pointer.any_released()) && !ui.input(|i| i.pointer.any_down()) {
        let target = drag.target;
        *view.toolbar_drag = None;
        let Some((section, index)) = target else {
            return;
        };
        let mut next: ToolbarLayout = view.settings.toolbar.clone();
        if next.move_to(drag.item, section, index) {
            actions.push(SettingsAction::ToolbarLayout(Box::new(next)));
        }
    }
}

/// 拖拽插入线宽度（2px，与真机的细分隔条同量级）。
const INDICATOR_W: f32 = 2.0;

// ---------------------------------------------------------------------------
// 截图与贴图
// ---------------------------------------------------------------------------

/// 本页（真机 760×560）三张卡片的静态布局。
///
/// 所有纵向位置来自 `layout::capture` 的实测常量，**不放行内魔数**：
/// 上一版把 dy 写在页面里，改一处凹陷就整体错位。
fn capture_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use crate::layout::capture as c;
    let lang = view.settings.lang;
    // 真机实测：这一页卡片右沿 **706**（卡左 272 → 宽 434），比其它页（右沿 723、宽 451）
    // 窄 17。之前这里直接吃满 available_width，卡右跑到 723，与真机差 17px，
    // 连带右下角的插图也跟着溢出卡边。
    let card_w = (ui.available_width() - c::CARD_WIDTH_TRIM).max(240.0);
    ui.spacing_mut().item_spacing.y = 0.0;

    // ================= 卡片 1：倒计时秒数 =================
    let card1 = Rect::from_min_size(ui.cursor().min, vec2(card_w, c::C1_H));
    ui.allocate_rect(card1, Sense::hover());
    widgets::paint_card(ui.painter(), card1, 10);
    let inner = Rect::from_min_max(
        pos2(card1.left() + c::PAD, card1.top()),
        pos2(card1.right() - c::PAD, card1.bottom()),
    );

    let head = Rect::from_center_size(
        pos2(inner.center().x, card1.top() + c::C1_HEAD_DY),
        vec2(inner.width(), 18.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        head,
        tr(lang, "倒计时秒数", "Countdown"),
        theme::text_label_medium(),
        theme::text(),
        inner.width(),
    );
    let secs_txt = format!("{}{}", view.settings.countdown_secs, tr(lang, "秒", "s"));
    widgets::text_ink_right(
        ui.painter(),
        head,
        &secs_txt,
        theme::text_label_medium(),
        theme::text(),
        inner.width(),
    );

    let s1 = Rect::from_min_size(
        pos2(inner.left(), card1.top() + c::C1_SLIDER_DY - crate::slider::H / 2.0),
        vec2(inner.width(), crate::slider::H),
    );
    let mut secs = view.settings.countdown_secs as f32;
    let (_, secs_changed) = crate::slider::show_in(
        ui,
        "countdown-slider",
        s1,
        &mut secs,
        (3.0, 60.0),
        crate::slider::Style::Tickmarks,
    );
    if secs_changed {
        view.settings.countdown_secs = secs as u32;
        actions.push(SettingsAction::CountdownSecs(secs as u32));
    }

    let hint1 = Rect::from_center_size(
        pos2(inner.center().x, card1.top() + c::C1_HINT_DY),
        vec2(inner.width(), 14.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        hint1,
        tr(
            lang,
            "按住 ⌥ Option 后双击 ⌘ 或按截图快捷键，先弹出倒计时再截图，按 Esc 取消",
            "Hold ⌥ Option and double-press ⌥ or use the capture shortcut to start a countdown; press Esc to cancel",
        ),
        // 真机这行说明墨迹 380 宽（中文 24 字），text_sub(11.5) 会排到 401 宽
        theme::text_note(),
        theme::text_dim(),
        inner.width(),
    );

    ui.add_space(c::CARD_GAP);

    // ================= 卡片 2：窗口截图阴影 + 投影大小 =================
    let card2 = Rect::from_min_size(ui.cursor().min, vec2(card_w, c::C2_H));
    ui.allocate_rect(card2, Sense::hover());
    widgets::paint_card(ui.painter(), card2, 10);
    let inner2 = Rect::from_min_max(
        pos2(card2.left() + c::PAD, card2.top()),
        pos2(card2.right() - c::PAD, card2.bottom()),
    );

    // 标题 + 大号开关
    let h2 = Rect::from_center_size(
        pos2(inner2.center().x, card2.top() + c::C2_HEAD_DY),
        vec2(inner2.width(), 18.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        h2,
        tr(lang, "窗口截图阴影", "Window shadow"),
        theme::text_label_medium(),
        theme::text(),
        inner2.width(),
    );
    let sw2 = Rect::from_center_size(
        pos2(inner2.right() - c::TOGGLE_W / 2.0, card2.top() + c::TOGGLE_DY),
        vec2(c::TOGGLE_W, c::TOGGLE_H),
    );
    if widgets::toggle_at(ui, sw2, "window-shadow", &mut view.settings.window_shadow) {
        actions.push(SettingsAction::WindowShadow(view.settings.window_shadow));
    }

    let sub2 = Rect::from_center_size(
        pos2(inner2.center().x, card2.top() + c::C2_SUB_DY),
        vec2(inner2.width(), 14.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        sub2,
        tr(
            lang,
            "点选窗口截图时自动裁出圆角，并加上 macOS 风格的投影",
            "Rounded corners and a macOS-style drop shadow are applied to window captures",
        ),
        theme::text_sub(),
        theme::text_dim(),
        inner2.width(),
    );

    let sep_y = card2.top() + c::C2_SEP_DY;
    ui.painter().line_segment(
        [pos2(inner2.left(), sep_y), pos2(inner2.right(), sep_y)],
        Stroke::new(1.0, theme::row_sep()),
    );

    let h3 = Rect::from_center_size(
        pos2(inner2.center().x, card2.top() + c::C2_SIZE_DY),
        vec2(inner2.width(), 18.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        h3,
        tr(lang, "投影大小", "Shadow size"),
        theme::text_label_medium(),
        theme::text(),
        inner2.width(),
    );
    let size_txt = format!("{}", view.settings.shadow_size);
    widgets::text_ink_right(
        ui.painter(),
        h3,
        &size_txt,
        theme::text_label_medium(),
        theme::text(),
        inner2.width(),
    );

    let s2 = Rect::from_min_size(
        pos2(inner2.left(), card2.top() + c::C2_SLIDER_DY - crate::slider::H / 2.0),
        vec2(inner2.width(), crate::slider::H),
    );
    let mut shadow = view.settings.shadow_size as f32;
    let (_, shadow_changed) = crate::slider::show_in(
        ui,
        "shadow-slider",
        s2,
        &mut shadow,
        (1.0, 70.0),
        crate::slider::Style::Plain,
    );
    if shadow_changed {
        view.settings.shadow_size = shadow as u32;
        actions.push(SettingsAction::ShadowSize(shadow as u32));
    }

    // 预览插图
    // 插图的左右缩进是 **14**（真机 x 286..692，卡左 272/卡右 706），
    // 不是正文行用的 16；用 inner2 会让插图比真机每侧宽 2px、还溢出卡右沿。
    let pv = Rect::from_min_size(
        pos2(card2.left() + c::PREVIEW_PAD, card2.top() + c::C2_PREVIEW_TOP),
        vec2(card2.width() - c::PREVIEW_PAD * 2.0, c::C2_PREVIEW_H),
    );
    paint_shadow_preview(ui.painter(), pv, view.settings.window_shadow);

    let hint2 = Rect::from_center_size(
        pos2(inner2.center().x, card2.top() + c::C2_HINT_DY),
        vec2(inner2.width(), 14.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        hint2,
        tr(
            lang,
            "数值越大投影越柔和、扩散越远，窗口看起来悬浮得越高",
            "Higher values make the shadow softer and wider, so the window appears to float higher",
        ),
        theme::text_sub(),
        theme::text_dim(),
        inner2.width(),
    );

    ui.add_space(c::CARD_GAP);

    // ================= 卡片 3：贴图跨桌面显示 =================
    let card3 = Rect::from_min_size(ui.cursor().min, vec2(card_w, c::C3_H));
    ui.allocate_rect(card3, Sense::hover());
    widgets::paint_card(ui.painter(), card3, 10);
    let inner3 = Rect::from_min_max(
        pos2(card3.left() + c::PAD, card3.top()),
        pos2(card3.right() - c::PAD, card3.bottom()),
    );
    let h4 = Rect::from_center_size(
        pos2(inner3.center().x, card3.top() + c::C3_HEAD_DY),
        vec2(inner3.width(), 18.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        h4,
        tr(lang, "贴图跨桌面显示", "Show pins on all desktops"),
        theme::text_label_medium(),
        theme::text(),
        inner3.width(),
    );
    let sw3 = Rect::from_center_size(
        pos2(inner3.right() - c::TOGGLE_W / 2.0, card3.top() + c::TOGGLE_DY),
        vec2(c::TOGGLE_W, c::TOGGLE_H),
    );
    if widgets::toggle_at(ui, sw3, "pin-all-spaces", &mut view.settings.pin_all_spaces) {
        actions.push(SettingsAction::PinAllSpaces(view.settings.pin_all_spaces));
    }
    let sub3 = Rect::from_center_size(
        pos2(inner3.center().x, card3.top() + c::C3_SUB_DY),
        vec2(inner3.width(), 14.0),
    );
    widgets::text_ink_left(
        ui.painter(),
        sub3,
        tr(
            lang,
            "开启后新贴图会出现在所有桌面与全屏空间",
            "New pins will appear on every desktop and full-screen space",
        ),
        theme::text_sub(),
        theme::text_dim(),
        inner3.width(),
    );
}

/// 投影预览插图：浅色渐变底 + 一枚带柔和投影的小窗口。
///
/// 关掉「窗口截图阴影」时只去掉投影，圆角与标题栏保留 —— 与开关联动，这也是真机行为。
fn paint_shadow_preview(p: &egui::Painter, rect: Rect, shadow_on: bool) {
    use crate::layout::capture as c;
    let (tr_, tg, tb) = c::PREVIEW_TOP;
    let (br, bg, bb) = c::PREVIEW_BOTTOM;
    widgets::paint_vertical_gradient(
        p,
        rect,
        Color32::from_rgb(tr_, tg, tb),
        Color32::from_rgb(br, bg, bb),
    );
    // 真机插图的四个角是圆的（半径约 6），直接画渐变会得到直角块，
    // 一眼就和右边那条"贴边的方块"不同。和侧栏同一套做法：先铺直角渐变，
    // 再用卡片底色把四个角削圆。
    widgets::paint_corner_arcs(p, rect, c::PREVIEW_RADIUS as f32, theme::card_bg());
    let win = Rect::from_min_size(
        rect.min + vec2(c::WIN_X, c::WIN_Y),
        vec2(c::WIN_W, c::WIN_H),
    );
    // 注意：开关只控制**投影**，圆角与标题栏始终存在（真机实测关闭后窗口仍是圆角带红绿灯）
    let radius = c::WIN_RADIUS;

    if shadow_on {
        // 投影：由内到外 8 层渐隐纯黑，向下偏 4px。
        // 真机最暗处距窗口底 1px 时比预览底暗 60（≈ 黑 35%），往外 20px 衰减到 0。
        for k in 0..8u8 {
            let grow = 1.0 + k as f32 * 2.2;
            let alpha = 40u8.saturating_sub(k * 5);
            // 真机的投影主要**向下**扩散，两侧只有一点点：直接 expand 会在左边留下一条暗边
            let r = Rect::from_min_max(
                pos2(win.left() - grow * 0.35, win.top() + grow * 0.25),
                pos2(win.right() + grow * 0.35, win.bottom() + grow),
            );
            p.rect_filled(
                r,
                cr((radius as f32 + grow) as u8),
                Color32::from_rgba_unmultiplied(0, 0, 0, alpha),
            );
        }
    }
    p.rect_filled(win, cr(radius), Color32::from_rgb(0xFF, 0xFF, 0xFF));
    // 标题栏：只削上两角，底色比内容区灰一档（真机 #F1F1F1，没有分隔线）
    {
        let (br_, bg_, bb_) = c::WIN_BAR;
        let bar = Rect::from_min_size(win.min, vec2(win.width(), c::WIN_BAR_H));
        p.rect_filled(
            bar,
            egui::CornerRadius {
                nw: radius,
                ne: radius,
                sw: 0,
                se: 0,
            },
            Color32::from_rgb(br_, bg_, bb_),
        );
    }
    // 三个红绿灯
    let dot_r = c::DOT_D / 2.0;
    let colors = [
        // 真机是降饱和的系统色（实测圆心像素），不是纯红黄绿
        Color32::from_rgb(0xF0, 0x7E, 0x71),
        Color32::from_rgb(0xF8, 0xCA, 0x58),
        Color32::from_rgb(0x7C, 0xCD, 0x6F),
    ];
    for (i, col) in colors.into_iter().enumerate() {
        let cx = win.left() + c::DOT_LEFT + dot_r + i as f32 * (c::DOT_D + c::DOT_GAP);
        p.circle_filled(pos2(cx, win.top() + c::DOT_TOP + dot_r), dot_r, col);
    }
}

fn toolbar_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use capcap_core::toolbar::{Section, ToolbarItem};
    use crate::layout::tool_grid as g;

    let lang = view.settings.lang;
    let layout = &view.settings.toolbar;
    // 这一页的卡片比其它页窄 17px（真机 434 vs 451）：**只有本页**要减，
    // 其它页统一 451 且不因滚动条收窄。常量见 layout::tool_grid::CARD_RIGHT_INSET。
    let card_w = (ui.available_width() - g::CARD_RIGHT_INSET).max(240.0);
    ui.spacing_mut().item_spacing.y = 0.0;

    // ---- 卡片 1：布局预览 ----
    let preview_h = crate::toolbar_preview::preferred_height(layout);
    let card1 = Rect::from_min_size(
        ui.cursor().min,
        vec2(card_w, preview_h + g::PREVIEW_PAD * 2.0),
    );
    ui.allocate_rect(card1, Sense::hover());
    widgets::paint_surface(
        ui.painter(),
        card1,
        g::CARD_RADIUS,
        theme::tool_card_bg(),
        Some(theme::stroke_subtle()),
    );
    crate::toolbar_preview::show(ui, card1.shrink(g::PREVIEW_PAD), layout);

    ui.add_space(g::CARD_GAP);

    // ---- 卡片 2：三段网格 + 说明 + 其他编辑操作 ----
    let inner_w = card_w - g::CARD_PAD * 2.0;
    let cols = crate::tool_grid::columns_for(inner_w);

    // 高度必须先算出来才能画卡片底（内容高度完全由行数决定，是可算的）
    let mut content_h = 0.0;
    for section in Section::ALL {
        content_h += g::TITLE_H + g::TITLE_GAP + g::HINT_H + g::HINT_GAP;
        content_h += crate::tool_grid::grid_height(layout.bucket(section).len(), cols);
        // 隐藏段 → 脚注实测 11（比网格之间的 16 紧）
        content_h += if section == Section::Hidden { 15.0 } else { g::SECTION_GAP };
    }
    // 脚注两行（真机只有这两行），行距 22 → 块高 36
    content_h += g::HINT_H + 22.0;
    content_h += 16.0; // 脚注 → 其他编辑操作标题
    content_h += g::TITLE_H + 11.0; // 其他编辑操作标题 + 间距
    content_h += 26.0; // 两个大按钮
    content_h -= 2.0; // 与真机卡片底对平（实测补齐）

    let card2 = Rect::from_min_size(
        ui.cursor().min,
        vec2(card_w, content_h + g::CARD_PAD * 2.0),
    );
    ui.allocate_rect(card2, Sense::hover());
    widgets::paint_surface(
        ui.painter(),
        card2,
        g::CARD_RADIUS,
        theme::tool_card_bg(),
        Some(theme::stroke_subtle()),
    );

    let mut body = ui.new_child(
        UiBuilder::new()
            .max_rect(card2.shrink(g::CARD_PAD))
            .layout(Layout::top_down(Align::LEFT)),
    );
    body.spacing_mut().item_spacing = vec2(0.0, 0.0);

    let overrides = &view.settings.tool_shortcuts;
    let shortcut_of = |item: ToolbarItem| -> String {
        match capcap_core::toolbar::effective_shortcut(item, overrides) {
            Some(t) => t.label(lang),
            None => crate::tool_grid::unbound_label(lang).to_string(),
        }
    };

    let debug = std::env::var("CCWIN_DEBUG_LAYOUT").is_ok();
    if debug {
        eprintln!("card1 {:.1}..{:.1}  card2 {:.1}..{:.1}", card1.min.y, card1.max.y, card2.min.y, card2.max.y);
    }
    // 三段网格的实际矩形与列数：跨段落点由指针位置统一判定，
    // 不能只问"被按住的那一段"——否则永远拖不进别的段。
    let mut segments: Vec<(Section, Rect, usize, usize)> = Vec::new();
    let mut dragging_item: Option<ToolbarItem> = None;
    for section in Section::ALL {
        section_heading(&mut body, section.title(lang), g::TITLE_H);
        body.add_space(g::TITLE_GAP);
        section_hint(&mut body, section.hint(lang), g::HINT_H);
        body.add_space(g::HINT_GAP);
        if debug {
            eprintln!("  {:?} grid top {:.1}", section, body.cursor().min.y);
        }

        let resp = crate::tool_grid::show(
            &mut body,
            section.key(),
            layout.bucket(section),
            &shortcut_of,
            view.recording_tool,
        );
        if debug {
            eprintln!("  {:?} grid bottom {:.1}", section, body.cursor().min.y);
        }
        if let Some(item) = resp.clicked {
            actions.push(SettingsAction::ToolbarShortcutRecord(item));
        }
        if let Some(item) = resp.secondary_clicked {
            if let Some(at) = ui.ctx().pointer_interact_pos() {
                actions.push(SettingsAction::ToolbarMenuOpen { item, at });
            }
        }
        segments.push((section, resp.rect, resp.columns, layout.bucket(section).len()));
        if let Some(item) = resp.dragged {
            if view.toolbar_drag.is_none() {
                *view.toolbar_drag = Some(ToolbarDrag {
                    item,
                    from: section,
                    target: None,
                });
            }
            dragging_item = Some(item);
        }
        body.add_space(if section == Section::Hidden { 15.0 } else { g::SECTION_GAP });
    }

    // 落点：指针落在哪一段就算哪一段的插入位（段内留半行容差，接缝处不会两边都不认）
    if view.toolbar_drag.is_some() {
        let hit = ui.ctx().pointer_interact_pos().and_then(|p| {
            segments
                .iter()
                .find(|(_, r, _, _)| {
                    p.y >= r.min.y - g::GAP * 0.5 && p.y <= r.max.y + g::GAP * 0.5
                })
                .map(|seg| (p, *seg))
        });
        // 指针不在任何一段内（拖到卡片空白、侧栏或窗口外）：清掉落点 = 松手即取消
        if let Some((p, (section, rect, columns, len))) = hit {
            let index = crate::tool_grid::slot_index_at(
                (p.x - rect.min.x, p.y - rect.min.y),
                columns,
                len,
            );
            if let Some(d) = view.toolbar_drag.as_mut() {
                d.target = Some((section, index));
            }
        } else if let Some(d) = view.toolbar_drag.as_mut() {
            d.target = None;
        }
    }

    // ---- 拖拽的视觉与提交 ----
    draw_toolbar_drag(ui, &mut *view, &segments, dragging_item, actions);

    // 脚注：两条使用说明（两行之间 22，不是网格那样紧贴）
    section_hint(
        &mut body,
        tr(
            lang,
            "工具栏会根据选区位置自动切换为上下或左右布局",
            "Toolbars switch between horizontal and vertical to fit the selection",
        ),
        g::HINT_H,
    );
    body.add_space(8.0);
    section_hint(
        &mut body,
        tr(
            lang,
            "点击工具录制快捷键，拖动可调整位置，右键可清除或恢复默认",
            "Click a tool to record a shortcut, drag to reorder, right-click to clear or restore",
        ),
        g::HINT_H,
    );
    // 录制态：把第一条脚注换成「正在录制 xxx」—— 原版也只有这两行，不额外增行
    if let Some(item) = view.recording_tool {
        let _ = item;
    }
    body.add_space(16.0);

    section_heading(
        &mut body,
        tr(lang, "其他编辑操作", "Other editing actions"),
        g::TITLE_H,
    );
    body.add_space(11.0);

    let btn_w = ((inner_w - 8.0) / 2.0).max(60.0);
    body.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let v = tr(lang, "选择工具  V", "Select tool  V");
        if widgets::chip_button(ui, v, btn_w) {
            // 编辑器层的“选择工具”快捷键录制入口，与工具格同一套录制流程
        }
        let f = tr(lang, "切换形状填充  F", "Toggle shape fill  F");
        if widgets::chip_button(ui, f, btn_w) {
            // 同上
        }
    });

    // ---- footer：两个重置按钮右对齐（真机右端与卡片右沿差 6）----
    ui.add_space(g::CARD_GAP);
    ui.add_space(0.0);
    let mut footer = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                ui.cursor().min,
                vec2(card_w - 6.0, 26.0),
            ))
            .layout(Layout::right_to_left(Align::Center)),
    );
    footer.spacing_mut().item_spacing.x = 10.0;
    if widgets::chip_button_auto(&mut footer, tr(lang, "重置为默认", "Reset to defaults")) {
        actions.push(SettingsAction::ToolbarReset);
    }
    if widgets::chip_button_auto(
        &mut footer,
        tr(lang, "重置编辑器快捷键", "Reset editor shortcuts"),
    ) {
        actions.push(SettingsAction::ShortcutsReset);
    }
    if debug {
        eprintln!("  buttons done {:.1}  body end {:.1}", 0.0, ui.cursor().min.y);
    }
    // footer 占位里带上底部留白。ScrollArea 末尾的 add_space 不计入 content_size，
    // 所以必须并进这次 allocate。
    //
    // 留白 19 不是 15：滚到底时用「顶部工具行」对真机，我方比真机低 4px，说明我方
    // 内容总高矮 4px（滚到底时屏幕位置只由 content_height 决定）。真机上这 4px 落在
    // footer 之后的空白里（footer 屏幕位置由 15 决定、本来只差 1px，不能动那里），
    // 所以加在内容末尾的空档上，不影响任何可见元素。
    ui.allocate_rect(
        Rect::from_min_size(ui.cursor().min, vec2(card_w, 26.0 + 19.0)),
        Sense::hover(),
    );
}

/// 小节标题（13pt，白 92%）。
fn section_heading(ui: &mut Ui, text: &str, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().text(
        pos2(rect.min.x, rect.center().y + theme::TEXT_OPTICAL_DY),
        Align2::LEFT_CENTER,
        text,
        theme::text_label(),
        theme::text(),
    );
}

/// 小节说明（11pt，暗色）。
fn section_hint(ui: &mut Ui, text: &str, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().text(
        pos2(rect.min.x, rect.center().y + theme::TEXT_OPTICAL_DY),
        Align2::LEFT_CENTER,
        text,
        theme::text_sub(),
        theme::text_dim(),
    );
}

// ---------------------------------------------------------------------------
// 历史记录
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// 文件与输出
// ---------------------------------------------------------------------------

/// 录制页（设置第 4 项）。
///
/// 真机结构（capcap 1.7.27，760×560 实测）：**一张卡**，四行，分隔线在 140 / 217 / 294。
///   行1 46 高：录制格式 + 宽 153 的下拉
///   行2 77 高：录制系统音频 + 说明 + 开关
///   行3 77 高：录制麦克风 + 说明 + 开关
///   行4 46 高：麦克风输入设备 + 宽 153 的下拉（**麦克风关着时整行禁用**）
/// 行高与文字偏移全走 `layout::recording`，与「文件与输出」页的 41 / 57.5 不通用。
fn recording_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use capcap_core::settings::RecordFormat;
    use crate::layout::recording as rl;
    let lang = view.settings.lang;
    let fmt_label = |f: &RecordFormat| -> String {
        match f {
            RecordFormat::Manual => tr(lang, "手动选择", "Choose when saving").to_owned(),
            RecordFormat::Mp4 => "MP4".to_owned(),
            RecordFormat::Gif => "GIF".to_owned(),
        }
    };

    // 用 `card_flat`：本页按真机原始坐标摆（内容从 94 起、行高 46/77/77/46），
    // 用 `card` 会因描边内缩整体 +1px，导致开关/下拉这些居中控件偏低。
    widgets::card_flat(ui, |ui| {
        // ---- 行1：录制格式 ----
        let f = view.settings.record_format;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "录制格式", "Format"),
            rl::SELECT_W,
            rl::ROW_H1,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "rec-format",
                    rl::SELECT_W,
                    &f,
                    &RecordFormat::ALL,
                    fmt_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.record_format = next;
            actions.push(SettingsAction::RecordFormat(next));
        }
        widgets::sep_at(ui, -1.0);

        // ---- 行2：录制系统音频 ----
        if widgets::row_toggle_sub(
            ui,
            tr(lang, "录制系统音频", "Record system audio"),
            tr(
                lang,
                "录屏时捕获应用和系统声音，下次录制生效",
                "Capture app and system sound; applies to the next recording",
            ),
            rl::ROW_H2,
            rl::SUB_TITLE_DY,
            rl::SUB_TEXT_DY,
            &mut view.settings.record_system_audio,
        ) {
            actions.push(SettingsAction::RecordSystemAudio(
                view.settings.record_system_audio,
            ));
        }
        widgets::sep_at(ui, -1.0);

        // ---- 行3：录制麦克风 ----
        if widgets::row_toggle_sub(
            ui,
            tr(lang, "录制麦克风", "Record microphone"),
            tr(
                lang,
                "录屏时捕获你的声音，下次录制生效",
                "Capture your voice; applies to the next recording",
            ),
            rl::ROW_H3,
            rl::SUB_TITLE_DY,
            rl::SUB_TEXT_DY,
            &mut view.settings.record_mic,
        ) {
            actions.push(SettingsAction::RecordMic(view.settings.record_mic));
        }
        widgets::sep(ui);

        // ---- 行4：麦克风输入设备（麦克风关着时整行禁用）----
        let mic_on = view.settings.record_mic;
        let cur = view.settings.mic_device.clone();
        let cur_label = match &cur {
            None => tr(lang, "系统默认", "System default").to_owned(),
            Some(name) => name.clone(),
        };
        if mic_on {
            // 可选设备由 app 层注入（平台层枚举）；「系统默认」永远在第一项。
            let mut items: Vec<Option<String>> = vec![None];
            items.extend(view.mic_devices.iter().cloned().map(Some));
            let picked = widgets::row_widget_h(
                ui,
                tr(lang, "麦克风输入设备", "Microphone input"),
                rl::SELECT_W,
                rl::ROW_H4,
                |ui| {
                    widgets::popup_choice(
                        ui,
                        "rec-mic-device",
                        rl::SELECT_W,
                        &cur,
                        &items,
                        |o| match o {
                            None => tr(lang, "系统默认", "System default").to_owned(),
                            Some(n) => n.clone(),
                        },
                        None,
                    )
                    .and_then(|p| match p {
                        widgets::Pick::Item(v) => Some(v),
                        widgets::Pick::Footer => None,
                    })
                },
            );
            if let Some(next) = picked {
                view.settings.mic_device = next.clone();
                actions.push(SettingsAction::MicDevice(next));
            }
        } else {
            widgets::row_widget_off(
                ui,
                tr(lang, "麦克风输入设备", "Microphone input"),
                rl::SELECT_W,
                rl::ROW_H4,
                |ui| widgets::popup_choice_off(ui, rl::SELECT_W, &cur_label),
            );
        }
            });
}

/// 翻译页（真机 760×560 实测）：一张「词典模式」说明卡 + 七家提供商卡。
///
/// | 卡 | 范围（真机） | 结构 |
/// |---|---|---|
/// | 词典模式 | 94..177（84 高） | 标题 + 两行说明 + 开关（整卡居中） |
/// | Apple Translation | 189..252（64） | 标题 + 一行说明 + ∧∨ + 开关 |
/// | OpenAI / DeepL / DeepLX / 自定义 / Claude | 60 高 | 标题 + ∧∨ + 开关，标题竖直居中 |
/// | DeepSeek | 339..521（181） | 标题 + ∧∨ + 开关 + 3 字段 + 清空/保存 |
///
/// 卡右边界 706（比其它页窄 17），字段框 x 406..692、高 23、间距 5，
/// 标签右端止于框左 −10，眼睛中心 x≈682。
fn translate_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use crate::widgets::SUB_TOGGLE_H;
    use capcap_core::translate as T;

    let lang = view.settings.lang;
    // 卡间距一律由本页自己给（12），必须清掉 ScrollArea 默认的 item_spacing.y，
    // 否则实际间距会变成 12+8=20，整页越往下越比真机低。
    ui.spacing_mut().item_spacing.y = 0.0;
    let full_w = ui.available_width();
    let card_w = full_w - 17.0;
    const GAP: f32 = 12.0;
    const PAD_X: f32 = 13.0;

    // 一张卡的骨架：分配高度 + 画面，返回卡矩形与 painter。
    let card = |ui: &mut Ui, h: f32| -> (Rect, egui::Painter) {
        let (slot, _) = ui.allocate_exact_size(vec2(full_w, h), Sense::hover());
        let rect = Rect::from_min_size(slot.min, vec2(card_w, h));
        let p = ui.painter().clone();
        widgets::paint_card(&p, rect, 10);
        (rect, p)
    };

    // ---------------- 卡 1：词典模式 ----------------
    {
        let (rect, p) = card(ui, 84.0);
        let on = view.settings.translate.dictionary_mode;
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                pos2(rect.min.x + PAD_X, rect.min.y + 9.5),
                pos2(rect.max.x - 70.0, rect.min.y + 29.5),
            ),
            tr(lang, "词典模式", "Dictionary mode"),
            theme::text_link_medium(),
            theme::text(),
            f32::INFINITY,
        );
        let subs: [&str; 2] = match lang {
            capcap_core::i18n::Lang::Zh => [
                "开启后，截图翻译识别出单个英文单词时，显示词条、音标、释义、例句",
                "和难度",
            ],
            capcap_core::i18n::Lang::En => [
                "When on, translating a single English word shows the entry, phonetics,",
                "meanings, examples and level",
            ],
        };
        for (i, line) in subs.iter().enumerate() {
            widgets::text_ink_left(
                &p,
                Rect::from_min_max(
                    pos2(rect.min.x + PAD_X, rect.min.y + 33.0 + i as f32 * 14.0),
                    pos2(rect.max.x - 70.0, rect.min.y + 49.0 + i as f32 * 14.0),
                ),
                line,
                theme::text_note(),
                theme::text_desc(),
                f32::INFINITY,
            );
        }
        let trect = Rect::from_center_size(
            pos2(rect.max.x - 14.0 - 22.0, rect.center().y),
            vec2(44.0, SUB_TOGGLE_H),
        );
        let mut dict_on = on;
        if widgets::toggle_at(ui, trect, "tr-dict", &mut dict_on) {
            view.settings.translate.dictionary_mode = dict_on;
            actions.push(SettingsAction::TranslateChanged);
        }
    }

    ui.add_space(GAP);

    // ---------------- 卡 2..8：提供商 ----------------
    for (idx, prov) in T::providers().iter().enumerate() {
        let mut form = view.settings.translate.form(prov.id);
        let has_fields = !prov.fields.is_empty();
        // 展开高度只由字段数决定：48（标题区）+ 28n（框 23 + 间距 5）+ 21 + 20（按钮）+ 12
        // = 28n + 96。n=3 → 180，与真机 DeepSeek 卡 339..519 一致；n=2 → 152。
        let h = if has_fields && form.expanded {
            28.0 * prov.fields.len() as f32 + 96.0
        } else if idx == 0 {
            64.0 // Apple Translation（折叠态带一行说明）
        } else {
            60.0
        };
        let (rect, p) = card(ui, h);
        // 标题：带说明的卡靠上（+14.5），纯单行卡竖直居中（+28.5）。
        let title_cy = if has_fields && form.expanded {
            // 展开卡：标题贴卡顶（真机 DeepSeek 卡顶 339、标题墨迹 360..372）
            rect.min.y + 27.0
        } else if prov.desc(lang).is_some() {
            rect.min.y + 14.5
        } else {
            rect.center().y - 4.5
        };
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                pos2(rect.min.x + PAD_X, title_cy - 10.0),
                pos2(rect.max.x - 130.0, title_cy + 10.0),
            ),
            prov.title(lang),
            theme::text_link_medium(),
            theme::text(),
            f32::INFINITY,
        );
        if let Some(desc) = prov.desc(lang) {
            widgets::text_ink_left(
                &p,
                Rect::from_min_max(
                    pos2(rect.min.x + PAD_X, rect.min.y + 38.0),
                    pos2(rect.max.x - 130.0, rect.min.y + 54.0),
                ),
                desc,
                theme::text_note(),
                theme::text_desc(),
                f32::INFINITY,
            );
        }

        // ∧ 收起 / ∨ 展开（只对有字段表的卡生效：没有字段表的卡收起态就是全部内容）
        // ∧∨ 与开关一律与标题同高（展开卡的标题在卡顶，不能再用整卡中心，
        // 否则开关会落到字段框里，只在框底露出一条蓝边）。
        let ch_y = title_cy;
        if has_fields {
            let cx = rect.max.x - 106.5;
            if widgets::chevron_hit(ui, pos2(cx, ch_y), true, prov.id) {
                form.expanded = false;
                view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
                actions.push(SettingsAction::TranslateChanged);
            }
            if widgets::chevron_hit(ui, pos2(cx + 30.0, ch_y), false, prov.id) {
                form.expanded = true;
                view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
                actions.push(SettingsAction::TranslateChanged);
            }
        } else {
            // 无字段表时仍画出两枚箭头（真机有），只是不响应，避免视觉缺件。
            widgets::chevron_hit(ui, pos2(rect.max.x - 106.5, ch_y), true, prov.id);
            widgets::chevron_hit(ui, pos2(rect.max.x - 76.5, ch_y), false, prov.id);
        }

        let trect = Rect::from_center_size(
            pos2(rect.max.x - 14.0 - 22.0, ch_y),
            vec2(44.0, SUB_TOGGLE_H),
        );
        let mut en = form.enabled;
        if widgets::toggle_at(ui, trect, prov.id, &mut en) {
            form.enabled = en;
            view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
            actions.push(SettingsAction::TranslateChanged);
        }

        // 展开：字段 + 「清空 / 保存」
        if has_fields && form.expanded {
            let mut cursor_y = rect.min.y + 48.0;
            for f in prov.fields.iter() {
                let mut val = form.value(f.key).to_owned();
                let box_rect = Rect::from_min_max(
                    pos2(rect.min.x + 134.0, cursor_y),
                    pos2(rect.max.x - 14.0, cursor_y + 23.0),
                );
                // 标签右对齐止于框左 −10
                widgets::text_ink_right(
                    &p,
                    Rect::from_min_max(
                        pos2(rect.min.x + PAD_X, box_rect.min.y),
                        pos2(box_rect.min.x - 10.0, box_rect.max.y),
                    ),
                    f.label(lang),
                    theme::text_note(),
                    if f.required { theme::text() } else { theme::text_desc() },
                    f32::INFINITY,
                );
                // 眼睛**叠在框内右端**（真机眼睛中心 x≈682、框右仍到 692），不缩框
                let field_rect = box_rect;
                let resp = widgets::ih_text_field(
                    ui,
                    field_rect,
                    egui::Id::unique(("tr-field", prov.id, f.key)),
                    &mut val,
                    f.hint(),
                    f.secret,
                );
                if resp.changed() || val != form.value(f.key) {
                    form.values.insert(f.key.to_owned(), val);
                    view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
                    actions.push(SettingsAction::TranslateChanged);
                }
                if f.eye {
                    widgets::paint_eye(&p, pos2(box_rect.max.x - 10.0, box_rect.center().y), true);
                }
                cursor_y += 23.0 + 5.0;
            }
            // 按钮行：末框底 + 20
            let by = cursor_y - 5.0 + 20.0;
            let bh = 20.0;
            let save_w = 40.0;
            let save_rect = Rect::from_min_size(
                pos2(rect.max.x - 14.0 - save_w, by - bh / 2.0),
                vec2(save_w, bh),
            );
            let clear_rect = Rect::from_min_size(
                pos2(save_rect.min.x - 10.0 - 41.0, by - bh / 2.0),
                vec2(41.0, bh),
            );
            if widgets::ih_button(ui, clear_rect, tr(lang, "清空", "Clear"), true) {
                form.clear();
                view.settings.translate.forms.insert(prov.id.to_owned(), form.clone());
                actions.push(SettingsAction::TranslateChanged);
            }
            // 真机「保存」在这里**恒为启用态**（有底、亮字）：缺 api_key 也不置灰，
            // 与图床页「缺必填就置灰」不同，这一点已用 4x 放大图确认，不要"统一"成禁用。
            if widgets::ih_button(ui, save_rect, tr(lang, "保存", "Save"), true) {
                actions.push(SettingsAction::TranslateChanged);
            }
        }

        if idx + 1 < T::providers().len() {
            ui.add_space(GAP);
        }
    }
}

/// 文字识别页（真机 760×560 实测，内容区左 272 / 宽 451，无卡片容器）：
///
/// | 元素 | y | 说明 |
/// |---|---|---|
/// | 「OCR 提供商」 | ink 106..117 | 组标题，13pt |
/// | 下拉 | 125..148 | **整行宽 451、高 24**（不是录制页那种 20 高的行内下拉） |
/// | 说明 ① | ink 168..178 | 「在这台 Mac 上识别文字，无需上传图片」10.8pt / (163,165,168) |
/// | 说明 ② | ink 198..209 | 「设置自动保存 · 下次识别时生效」 |
/// | 「提供商文档」 | 227..250 | 宽 89、高 24 |
///
/// 全部按**绝对坐标**摆放：这一页没有卡片、元素间距不是统一节奏（19 / 30 / 18），
/// 用 `add_space` 一层层叠容易累积误差。
fn ocr_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    let top = ui.cursor().min;
    let w = ui.available_width();
    let (page, _) = ui.allocate_exact_size(vec2(w, 160.0), Sense::hover());
    let p = ui.painter();
    let x0 = top.x;

    widgets::text_ink_left(
        p,
        Rect::from_min_max(pos2(x0, top.y + 9.0), pos2(x0 + w, page.min.y + 26.5)),
        tr(lang, "OCR 提供商", "OCR provider"),
        // 真机标题是小一号的中黑：墨迹 106..116、宽 55；12.5 常规会宽出 4px 且偏细
        theme::title_font(12.0),
        theme::text(),
        f32::INFINITY,
    );

    // 下拉：整行宽、高 24、菜单宽 200（真机菜单比按钮窄，不是 ×1.5）。
    let dd = Rect::from_min_max(pos2(x0, top.y + 31.0), pos2(x0 + w, top.y + 55.0));
    let cur = view.settings.ocr_provider;
    let items = capcap_core::ocr::OcrProvider::all();
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(dd)
            .layout(Layout::top_down(Align::LEFT)),
    );
    if let Some(widgets::Pick::Item(picked)) = widgets::popup_choice_sized_bg(
        &mut child,
        "ocr-provider",
        w,
        24.0,
        200.0,
        &cur,
        &items,
        |it| it.label(lang),
        None,
        Some(theme::ocr_field_bg()),
    ) {
        view.settings.ocr_provider = picked;
        actions.push(SettingsAction::OcrProvider(picked));
    }

    // 两句说明：本地识别不上传图片；改动自动保存。
    let note1 = if cur.on_device() {
        tr(lang, "在这台 Mac 上识别文字，无需上传图片", "Recognized on this Mac; nothing is uploaded")
    } else {
        tr(lang, "识别时会把这页图片上传给该提供商", "The image is uploaded to this provider")
    };
    // 真机两句说明是 12pt（墨迹宽 199 / 158）；用 NOTE(10.8) 会窄 19px
    for (dy, text) in [(67.5, note1), (97.5, tr(lang, "设置自动保存 · 下次识别时生效", "Saved automatically · applies on next OCR"))]
    {
        widgets::text_ink_left(
            ui.painter(),
            Rect::from_min_max(pos2(x0, top.y + dy), pos2(x0 + w, top.y + dy + 22.0)),
            text,
            theme::text_small(),
            theme::text_desc(),
            f32::INFINITY,
        );
    }

    // 「提供商文档」：宽 89、高 24，字体 13pt（真机 ink 高 13）。
    let btn = Rect::from_min_max(pos2(x0, top.y + 133.0), pos2(x0 + 89.0, top.y + 156.0));
    let resp = ui.interact(btn, ui.scope_id().with("ocr-docs"), Sense::click());
    let bg = if resp.hovered() {
        theme::control_disabled()
    } else {
        theme::control_bg()
    };
    ui.painter().rect_filled(btn, cr(6), bg);
    widgets::text_ink_centered(
        ui.painter(),
        btn,
        tr(lang, "提供商文档", "Provider docs"),
        theme::text_label(),
        theme::text(),
        240.0,
    );
    if resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(
            "https://github.com/realskyrin/capcap#readme",
        ));
    }
}

fn files_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    let pick = tr(lang, "选择", "Choose");
    let reveal = tr(lang, "显示", "Show");

    // 本页三张卡都比其它页窄 17px（真机右沿 706）
    let card_w = ui.available_width() - crate::layout::files::CARD_INSET;
    widgets::card_w(ui, card_w, |ui| {
        widgets::group_label(ui, tr(lang, "保存路径", "Save location"));
        widgets::sep(ui);
        if let Some(a) = widgets::row_path(
            ui,
            tr(lang, "截图保存路径", "Screenshot folder"),
            view.save_dir_label,
            pick,
            reveal,
        ) {
            actions.push(match a {
                widgets::PathAction::Pick => SettingsAction::PickSaveDir,
                widgets::PathAction::Reveal => SettingsAction::RevealSaveDir,
            });
        }
        widgets::sep(ui);
        if let Some(a) = widgets::row_path(
            ui,
            tr(lang, "录制保存路径", "Recording folder"),
            view.record_dir_label,
            pick,
            reveal,
        ) {
            actions.push(match a {
                widgets::PathAction::Pick => SettingsAction::PickRecordDir,
                widgets::PathAction::Reveal => SettingsAction::RevealRecordDir,
            });
        }
        widgets::sep(ui);
        if widgets::row_toggle_h(
            ui,
            tr(lang, "询问保存位置", "Ask where to save"),
            None,
            crate::layout::files::TOGGLE_H,
            &mut view.settings.ask_save_path,
        ) {
            actions.push(SettingsAction::AskSavePath(view.settings.ask_save_path));
        }
        widgets::sep(ui);
        if widgets::row_toggle_h(
            ui,
            tr(lang, "在 Finder 中显示", "Show in Finder"),
            None,
            crate::layout::files::TOGGLE_H,
            &mut view.settings.show_in_finder,
        ) {
            actions.push(SettingsAction::ShowInFinder(
                view.settings.show_in_finder,
            ));
        }
    });

    // 卡2「截图质量」：上传 / 保存到文件 / 复制到剪贴板，各一个「原图/压缩」下拉。
    const Q_W: f32 = 139.0;
    let q_label = |q: &capcap_core::settings::OutputQuality| -> String {
        match q {
            capcap_core::settings::OutputQuality::Original => tr(lang, "原图", "Original"),
            capcap_core::settings::OutputQuality::Compressed => tr(lang, "压缩", "Compressed"),
        }
        .to_owned()
    };
    widgets::card_w(ui, card_w, |ui| {
        widgets::group_label(ui, tr(lang, "截图质量", "Image quality"));
        widgets::sep(ui);
        let q = view.settings.quality_upload;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "上传", "Upload"),
            Q_W,
            crate::layout::files::ROW_H,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "files-q-upload",
                    Q_W,
                    &q,
                    &capcap_core::settings::OutputQuality::ALL,
                    q_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.quality_upload = next;
            actions.push(SettingsAction::QualityUpload(next));
        }
        widgets::sep(ui);
        let q = view.settings.quality_save;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "保存到文件", "Save to file"),
            Q_W,
            crate::layout::files::ROW_H,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "files-q-save",
                    Q_W,
                    &q,
                    &capcap_core::settings::OutputQuality::ALL,
                    q_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.quality_save = next;
            actions.push(SettingsAction::QualitySave(next));
        }
        widgets::sep(ui);
        let q = view.settings.quality_clipboard;
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "复制到剪贴板", "Copy to clipboard"),
            Q_W,
            crate::layout::files::ROW_H,
            |ui| {
                widgets::popup_choice(
                    ui,
                    "files-q-clip",
                    Q_W,
                    &q,
                    &capcap_core::settings::OutputQuality::ALL,
                    q_label,
                    None,
                )
                .and_then(|p| match p {
                    widgets::Pick::Item(v) => Some(v),
                    widgets::Pick::Footer => None,
                })
            },
        ) {
            view.settings.quality_clipboard = next;
            actions.push(SettingsAction::QualityClipboard(next));
        }
    });

    // 卡3「文件名规则」：预设下拉 + 图片/录制模板输入框 + 变量胶囊。
    // 真机行为（AX 实测）：选预设会同时改写两个模板；手改模板则预设自动变「自定义」；
    // 「恢复默认」等价于选「简短」。扩展名不在模板里，保存时自动补。
    let preset_name = |p: &capcap_core::settings::NamePreset| -> String {
        match p {
            capcap_core::settings::NamePreset::Custom => tr(lang, "自定义", "Custom"),
            capcap_core::settings::NamePreset::Short => tr(lang, "简短", "Short"),
            capcap_core::settings::NamePreset::ShortLink => tr(lang, "超短链接", "Tiny link"),
            capcap_core::settings::NamePreset::Unique => tr(lang, "防重名", "Unique"),
            capcap_core::settings::NamePreset::DailyCount => tr(lang, "每日计数", "Daily count"),
        }
        .to_owned()
    };
    // 「恢复默认」不是一个枚举值，而是选完就落成「简短」的动作，故不进 ALL 列表。
    let preset = view.settings.name_preset;
    widgets::card_w(ui, card_w, |ui| {
        widgets::group_label(ui, tr(lang, "文件名规则", "File naming"));
        widgets::sep(ui);
        if let Some(next) = widgets::row_widget_h(
            ui,
            tr(lang, "预设", "Preset"),
            crate::layout::files::PRESET_W,
            crate::layout::files::ROW_H,
            |ui| {
                let reset = tr(lang, "恢复默认", "Restore defaults").to_owned();
                widgets::popup_choice(
                    ui,
                    "files-preset",
                    crate::layout::files::PRESET_W,
                    &preset,
                    &capcap_core::settings::NamePreset::ALL,
                    preset_name,
                    Some(&reset),
                )
            },
        ) {
            // 「恢复默认」在真机上等价于选「简短」（选完下拉标签就显示「简短」）。
            let next = match next {
                widgets::Pick::Item(p) => p,
                widgets::Pick::Footer => capcap_core::settings::NamePreset::Short,
            };
            view.settings.name_preset = next;
            if let Some((img, rec)) = next.templates() {
                view.settings.image_template = img.to_owned();
                view.settings.record_template = rec.to_owned();
            }
            actions.push(SettingsAction::FileNaming);
        }
        widgets::sep(ui);

        let (img_changed, img_focus) = widgets::row_template(
            ui,
            tr(lang, "图片", "Image"),
            "png",
            "files-img",
            &mut view.settings.image_template,
            view.naming,
            crate::layout::files::ROW_INPUT_H,
        );
        widgets::sep(ui);
        let (rec_changed, rec_focus) = widgets::row_template(
            ui,
            tr(lang, "录制", "Recording"),
            "mp4",
            "files-rec",
            &mut view.settings.record_template,
            view.naming,
            crate::layout::files::ROW_INPUT_H,
        );
        if img_focus {
            *view.naming_target = 0;
        } else if rec_focus {
            *view.naming_target = 1;
        }
        if img_changed || rec_changed {
            view.settings.name_preset = capcap_core::settings::NamePreset::detect(
                &view.settings.image_template,
                &view.settings.record_template,
            );
            actions.push(SettingsAction::FileNaming);
        }
        widgets::sep(ui);

        let vars: [(&'static str, String); 5] = [
            (capcap_core::naming::VAR_DATE, tr(lang, "日期", "Date").to_owned()),
            (capcap_core::naming::VAR_TIME, tr(lang, "时间", "Time").to_owned()),
            (capcap_core::naming::VAR_DAILY, tr(lang, "每日编号", "Daily").to_owned()),
            (capcap_core::naming::VAR_RAND, tr(lang, "随机码", "Random").to_owned()),
            (capcap_core::naming::VAR_SIZE, tr(lang, "尺寸", "Size").to_owned()),
        ];
        let refs: Vec<(&'static str, &str)> = vars.iter().map(|(k, v)| (*k, v.as_str())).collect();
        if let Some(var) = widgets::row_chips(
            ui,
            tr(lang, "变量", "Variables"),
            &refs,
            crate::layout::files::ROW_VAR_H,
        ) {
            let target = if *view.naming_target == 0 {
                &mut view.settings.image_template
            } else {
                &mut view.settings.record_template
            };
            target.push_str(var);
            view.settings.name_preset = capcap_core::settings::NamePreset::detect(
                &view.settings.image_template,
                &view.settings.record_template,
            );
            actions.push(SettingsAction::FileNaming);
        }
    });
}

fn history_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    // 真机这一页的卡右沿 706（与文件与输出页一致），所以同样减 CARD_INSET。
    let card_w = (ui.available_width() - crate::layout::files::CARD_INSET).max(1.0);
    let lang = view.settings.lang;
    use crate::layout::history as h;
    ui.spacing_mut().item_spacing.y = 0.0;

    widgets::card_w(ui, card_w, |ui| {
        widgets::row_toggle_h2(
            ui,
            tr(lang, "缓存截图", "Cache captures"),
            Some(tr(
                lang,
                "保存最近截图、取色和上传结果，便于从历史面板快速再次复制",
                "Keep recent captures, picks and uploads for quick re-copy from the history panel",
            )),
            h::ROW_A_H,
            h::TITLE_CY,
            h::SUB_CY,
            &mut view.settings.history_enabled,
        );
        let row = widgets::SliderRow {
            title: tr(lang, "图片与媒体历史数量", "Image & media history"),
            value: view.settings.history_limit as f32,
            range: (10.0, 200.0),
            style: crate::slider::Style::Tickmarks,
            ticks: crate::slider::Ticks::new(h::TICK_INSET, h::TICK_SPAN, h::TICK_COUNT),
            h: h::ROW_B_H,
            title_dy: h::TITLE_DY,
            slider_dy: h::SLIDER_DY,
            id: "history-image-count",
        };
        let (changed, v) = row.show(ui);
        if changed {
            view.settings.history_limit = v as usize;
            actions.push(SettingsAction::HistoryLimit);
        }

        widgets::row_toggle_h2(
            ui,
            tr(lang, "记录剪贴板文本与文件", "Record clipboard text & files"),
            Some(tr(
                lang,
                "保存文本和源文件引用，不复制文件副本",
                "Keep text and file references without copying the files",
            )),
            h::ROW_C_H,
            h::TITLE_CY,
            h::SUB_CY,
            &mut view.settings.history_clipboard,
        );

        let row = widgets::SliderRow {
            title: tr(lang, "文本 / 文件历史数量", "Text / file history"),
            value: view.settings.history_text_limit as f32,
            // 真机值 100 时把手正好压在轨道左 +48（第 2 个刻度点），反推上限 ≈800，
            // 不是 500：500 会让把手落在 +73，与真机差 25px。
            range: (10.0, 800.0),
            style: crate::slider::Style::TickmarksFilled,
            ticks: crate::slider::Ticks::new(h::TICK_INSET, h::TICK_SPAN, h::TICK_COUNT2),
            h: h::ROW_D_H,
            title_dy: h::TITLE_DY,
            slider_dy: h::SLIDER_DY,
            id: "history-text-count",
        };
        let (changed, v) = row.show(ui);
        if changed {
            view.settings.history_text_limit = v as usize;
            actions.push(SettingsAction::HistoryLimit);
        }
    });

    ui.add_space(12.0);

    let card2 = Rect::from_min_size(ui.cursor().min, vec2(card_w, h::CARD2_H));
    ui.allocate_rect(card2, Sense::hover());
    widgets::paint_card(ui.painter(), card2, crate::layout::tool_grid::CARD_RADIUS);
    let p = ui.painter();
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(card2.left() + crate::layout::row::PAD, card2.top() + h::CARD2_TITLE_DY),
            pos2(card2.right(), card2.top() + h::CARD2_TITLE_DY + 18.0),
        ),
        tr(lang, "历史面板显示方式", "History panel style"),
        theme::text_link_medium(),
        theme::text(),
        f32::INFINITY,
    );
    widgets::text_ink_left(
        p,
        Rect::from_min_max(
            pos2(card2.left() + crate::layout::row::PAD, card2.top() + h::CARD2_HINT_DY),
            pos2(card2.right(), card2.top() + h::CARD2_HINT_DY + 16.0),
        ),
        tr(
            lang,
            "选择通过弹窗或刘海查看历史记录",
            "Choose popup or notch to browse history",
        ),
        theme::font(theme::size::SUB),
        theme::text_dim(),
        f32::INFINITY,
    );
    crate::history_preview::show(p, card2);
}

// ---------------------------------------------------------------------------
// 关于
// ---------------------------------------------------------------------------

/// 「权限」页：一张卡片装三行导航，点任一行跳到系统设置对应面板。
///
/// 徽章配色用 `theme::badge_ok_*` / `badge_warn_*`，换肤时跟着皮肤走；
/// 文案与顺序全部来自 `capcap_core::PermissionKind`，UI 这里不硬编码任何一项。
fn permission_tab(ui: &mut Ui, view: &SettingsView, actions: &mut Vec<SettingsAction>) {
    let lang = view.settings.lang;
    widgets::card(ui, |ui| {
        for (i, kind) in PermissionKind::ALL.iter().enumerate() {
            let state = view.permissions[i];
            let badge = state.badge(lang).map(|text| {
                if state.is_ok() {
                    (text, theme::badge_ok_fg(), theme::badge_ok_bg())
                } else {
                    (text, theme::badge_warn_fg(), theme::badge_warn_bg())
                }
            });
            let last = i + 1 == PermissionKind::ALL.len();
            let h = crate::layout::row::PERMISSION_HS[i];
            let dy = crate::layout::row::PERMISSION_DY[i];
            let resp = widgets::row_link(
                ui,
                h,
                dy,
                kind.title(lang),
                kind.subtitle(lang),
                badge,
                !last,
            );
            if resp.clicked() {
                actions.push(SettingsAction::OpenPermission(*kind));
            }
        }
    });
}

fn about(ui: &mut Ui, view: &SettingsView) {
    let lang = view.settings.lang;
    ui.spacing_mut().item_spacing.y = 0.0;

    // 整页绝对定位：真机三张卡片 95..181 / 195..481 / 496..539，
    // 行高 47（分隔线 244/291/338/385/432），内容原点 (272,95) 与本页 min 重合。
    const ROW_H: f32 = 47.0;
    const APP_H: f32 = 88.0;
    const LIST_TOP: f32 = 100.0;
    // 关于页的卡片比别的页**窄**：真机右边沿 706（其余页 723），宽 434。
    let w = 434.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 444.0), Sense::hover());
    let p = ui.painter().clone();
    let (x0, y0) = (rect.min.x, rect.min.y);

    // ---- 应用卡
    let c1 = Rect::from_min_size(rect.min, vec2(w, APP_H));
    widgets::paint_card(&p, c1, 10);
    let icon = Rect::from_min_size(pos2(x0 + 21.0, y0 + 20.0), vec2(46.0, 46.0));
    widgets::paint_app_icon(&p, icon);

    let tx = x0 + 86.0;
    // 名称：ink 358..420 × 117..129（13 高 → 15pt 粗）
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(tx, y0 + 21.0), pos2(x0 + w, y0 + 35.0)),
        "capcap",
        theme::text_section(),
        theme::text(),
        f32::INFINITY,
    );
    // 版本 + RELEASE 徽标（同一基线，ink 137..145）
    let v_rect = Rect::from_min_max(pos2(tx, y0 + 39.0), pos2(tx + 80.0, y0 + 53.0));
    widgets::text_ink_left(
        &p,
        v_rect,
        &format!("v{}", view.version),
        theme::text_link_sub(),
        theme::text_dim(),
        f32::INFINITY,
    );
    // 真机 RELEASE 墨迹只有 28×8（7 个字宽），块 40×15：字号必须压到 9，
    // 用 text_note(10.8) 会撑到 46 宽把版本号顶开。
    let chip = Rect::from_min_size(pos2(tx + 62.0, y0 + 36.0), vec2(40.0, 15.0));
    p.rect_filled(chip, cr(4), Color32::from_rgb(60, 79, 68));
    widgets::text_ink_centered(
        &p,
        chip,
        "RELEASE",
        egui::FontId::proportional(9.0),
        Color32::from_rgb(104, 206, 103),
        chip.width(),
    );
    // 副标题 ink 153..163
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(tx, y0 + 56.0), pos2(x0 + w, y0 + 70.0)),
        tr(lang, "菜单栏截图工具", "Menu bar screenshot tool"),
        theme::text_link_sub(),
        theme::text_dim(),
        f32::INFINITY,
    );

    // ---- 六行列表卡
    let c2 = Rect::from_min_size(pos2(x0, y0 + LIST_TOP), vec2(w, ROW_H * 6.0 + 4.0));
    widgets::paint_card(&p, c2, 10);

    let mut row_action: Option<&'static str> = None;
    for (i, (label, value, link)) in [
        (tr(lang, "软件更新", "Software update"), Some(format!("v{}", view.version)), None::<&str>),
        (tr(lang, "开源协议", "License"), Some("MIT".to_owned()), None),
        (
            tr(lang, "源代码", "Source code"),
            Some("github.com/realskyrin/capcap".to_owned()),
            Some("https://github.com/realskyrin/capcap"),
        ),
        (
            tr(lang, "给 capcap 点个 Star ⭐", "Star capcap ⭐"),
            None,
            Some("https://github.com/realskyrin/capcap"),
        ),
        (
            tr(lang, "提需求", "Request a feature"),
            None,
            Some("https://github.com/realskyrin/capcap/issues"),
        ),
        (
            tr(lang, "提 Bug", "Report a bug"),
            None,
            Some("https://github.com/realskyrin/capcap/issues"),
        ),
    ]
    .iter()
    .enumerate()
    {
        // 真机首行比其余行高 2px：卡顶 195、首线 244（49），之后每行 47。
        let top = y0 + LIST_TOP + if i == 0 { 0.0 } else { 49.0 + ROW_H * (i as f32 - 1.0) };
        let h = if i == 0 { 49.0 } else { ROW_H };
        let cy = top + h / 2.0;
        // 行底分隔线（最后一行不画）
        if i < 5 {
            // 真机行分隔线是**比卡底亮**的通栏细线（实测 (62,64,72) vs 卡底 (50,53,60)），
            // 用 row_sep(#252830) 会暗到看不见；颜色与其它页 `widgets::sep_at` 同源。
            p.line_segment(
                [pos2(x0, top + h + 1.5), pos2(x0 + w, top + h + 1.5)],
                Stroke::new(1.0, theme::card_stroke()),
            );
        }
        // 真机「给 capcap 点个 Star ⭐」的星是 emoji；内置字体没有 emoji 字形，
        // 直接把 ⭐ 传进去会渲染成空框，所以拆出来用矢量五角星补。
        let (text, star) = match label.strip_suffix('⭐') {
            Some(t) => (t.trim_end(), true),
            None => (*label, false),
        };
        widgets::text_ink_left(
            &p,
            // 粗体（苹方 Medium→egui 粗体字面）ink 比 rect 中心高 3px，实测补回。
            Rect::from_min_max(pos2(x0 + 14.0, cy - 6.0), pos2(x0 + w - 180.0, cy + 12.0)),
            text,
            theme::text_label_medium(),
            theme::text(),
            f32::INFINITY,
        );
        if star {
            let tw = p
                .ctx()
                .fonts_mut(|f| f.layout(text.to_owned(), theme::text_label_medium(), theme::text(), f32::INFINITY))
                .size()
                .x;
            widgets::paint_star(&p, pos2(x0 + 14.0 + tw + 9.0, cy), 6.0);
        }

        // 首行右侧是「检查更新」小按钮，其余是右对齐文字
        // 有箭头时右对齐到箭头左侧 8px（真机 URL 墨迹止于 682、箭头 687..690）
        let mut right = x0 + w - if link.is_some() { 24.0 } else { 15.0 };
        if i == 0 {
            let btn = Rect::from_min_size(pos2(x0 + w - 82.0, cy - 10.0), vec2(68.0, 20.0));
            let resp = ui.interact(
                btn,
                ui.scope_id().with(("about-update",)),
                Sense::click(),
            );
            // 真机这枚按钮的文字墨迹只有 47 宽（11pt），用 `paint_chip`(13pt) 会顶满 68px 的块。
            p.rect_filled(btn, cr(5), theme::control_bg());
            widgets::text_ink_centered(
                &p,
                btn,
                tr(lang, "检查更新", "Check"),
                theme::text_label(),
                theme::text(),
                btn.width(),
            );
            if resp.clicked() {
                row_action = Some("update");
            }
            right = btn.min.x - 6.0;
        }
        if let Some(v) = value {
            widgets::text_ink_right(
                &p,
                Rect::from_min_max(pos2(x0 + 14.0, cy - 6.0), pos2(right, cy + 10.0)),
                v,
                theme::text_label(),
                theme::text_dim(),
                f32::INFINITY,
            );
        }
        if link.is_some() {
            widgets::paint_link_chevron(&p, x0 + w - 16.0, cy, theme::text_dim());
        }
        if let Some(url) = link {
            let row = Rect::from_min_size(pos2(x0, top), vec2(w, ROW_H));
            let resp = ui.interact(
                row,
                ui.scope_id().with(("about-row", i)),
                Sense::click(),
            );
            if resp.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
            }
        }
    }

    // ---- 错误日志卡
    let c3 = Rect::from_min_size(pos2(x0, y0 + 401.0), vec2(w, 47.0));
    widgets::paint_card(&p, c3, 10);
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(pos2(x0 + 14.0, c3.center().y - 6.0), pos2(x0 + w - 180.0, c3.center().y + 12.0)),
        tr(lang, "错误日志", "Error log"),
        theme::text_label_medium(),
        theme::text(),
        f32::INFINITY,
    );
    widgets::text_ink_right(
        &p,
        Rect::from_min_max(pos2(x0 + 14.0, c3.center().y - 6.0), pos2(x0 + w - 24.0, c3.center().y + 10.0)),
        tr(lang, "暂无错误日志", "No errors yet"),
        theme::text_label(),
        theme::text_dim(),
        f32::INFINITY,
    );
    widgets::paint_link_chevron(&p, x0 + w - 16.0, c3.center().y, theme::text_dim());

    if row_action == Some("update") {
        ui.ctx().open_url(egui::OpenUrl::new_tab(
            "https://github.com/realskyrin/capcap/releases",
        ));
    }
}

// ---------------------------------------------------------------------------
// 图床页
// ---------------------------------------------------------------------------

/// 展开卡里一行的标签列宽上限（标签右对齐到输入框左沿前 4px）。
fn ih_label_rect(card: Rect, box_rect: Rect) -> Rect {
    use crate::layout::imagehost as L;
    Rect::from_min_max(
        pos2(card.min.x + L::PAD_X, box_rect.min.y),
        pos2(box_rect.min.x - L::LABEL_GAP, box_rect.max.y),
    )
}

/// 图床日志的一行：`[HH:MM:SS] 文案`。全项目唯一拼法。
fn ih_stamp(clock: &str, text: impl AsRef<str>) -> String {
    format!("{} {}", capcap_core::imagehost::log_stamp_of(clock), text.as_ref())
}

/// 图床页：七行「一行一个开关」的卡，打开的那一行原地展开成配置卡。
///
/// 七行 = 复制为 Markdown 链接 + 六个图床（真机顺序，实测滚到底确认过）。
fn imagehost_tab(ui: &mut Ui, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    use crate::layout::imagehost as L;
    use crate::widgets::{SUB_TOGGLE_H, SUB_TOGGLE_W};
    use capcap_core::imagehost::Provider;

    let lang = view.settings.lang;
    let clock = view.clock.to_owned();
    let full_w = ui.available_width();
    let card_w = full_w - L::CARD_TRIM;

    // ---- 行 1：复制为 Markdown 链接（标题 + 三行说明 + 开关） ----
    let md_on = view.settings.imagehost.markdown_link;
    let (slot, resp) = ui.allocate_exact_size(
        vec2(full_w, L::MARKDOWN_H),
        Sense::click(),
    );
    let rect = Rect::from_min_size(slot.min, vec2(card_w, L::MARKDOWN_H));
    let p = ui.painter().clone();
    widgets::paint_card(&p, rect, 10);
    widgets::text_ink_left(
        &p,
        Rect::from_min_max(
            pos2(rect.min.x + L::PAD_X, rect.min.y + L::MD_TITLE_DY - 10.0),
            pos2(rect.max.x - 64.0, rect.min.y + L::MD_TITLE_DY + 10.0),
        ),
        tr(lang, "复制为 Markdown 链接", "Copy as Markdown link"),
        theme::text_link_medium(),
        theme::text(),
        f32::INFINITY,
    );
    // 三行说明：真机在 760 宽窗口下正好断成这三行，写死保证换行点与字距一致
    // （真机是 SwiftUI 自动换行，宽度一变换行点就变；这里窗口宽度固定 760）。
    let subs = match lang {
        capcap_core::i18n::Lang::Zh => [
            "开启后上传完成自动复制 Markdown 图片格式 ([![链接])，关闭则复制",
            "普通 URL。历史面板中，点击云图片按此设置复制，也可用悬浮按钮选",
            "择 MD 或普通链接",
        ],
        capcap_core::i18n::Lang::En => [
            "When on, an upload copies a Markdown image ([![link]); when off it",
            "copies the plain URL. In the history panel, clicking a cloud image",
            "uses this setting; the floating button also lets you pick MD or URL.",
        ],
    };
    for (i, line) in subs.iter().enumerate() {
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                pos2(rect.min.x + L::PAD_X, rect.min.y + L::MD_SUB_DY[i] - 8.0),
                pos2(rect.max.x - L::PAD_X, rect.min.y + L::MD_SUB_DY[i] + 8.0),
            ),
            line,
            theme::text_note(),
            theme::text_desc(),
            f32::INFINITY,
        );
    }
    let trect = Rect::from_center_size(
        pos2(
            rect.max.x - L::PAD_X - SUB_TOGGLE_W / 2.0,
            // 多行卡里的开关是**整卡竖直居中**（真机滑块 128..143、卡 94..178），
            // 不是跟标题对齐 —— 这里跟单行卡不是同一套规则。
            rect.center().y,
        ),
        vec2(SUB_TOGGLE_W, SUB_TOGGLE_H),
    );
    let t = ui.ctx().animate_bool(resp.id, md_on);
    widgets::paint_toggle_shaped(&p, trect, md_on, t, widgets::ToggleShape::Pill);
    if resp.clicked() {
        view.settings.imagehost.markdown_link = !md_on;
        actions.push(SettingsAction::ImageHostSaved);
    }

    // ---- 行 2..7：六个图床 ----
    for prov in Provider::ALL {
        let form = view.settings.imagehost.form_or_default(prov);
        if !form.expanded {
            let (slot, resp) = ui.allocate_exact_size(
                vec2(full_w, L::ROW_H),
                Sense::click(),
            );
            let r = Rect::from_min_size(slot.min, vec2(card_w, L::ROW_H));
            let p = ui.painter().clone();
            widgets::paint_card(&p, r, 10);
            widgets::text_ink_left(
                &p,
                Rect::from_min_max(
                    pos2(r.min.x + L::PAD_X, r.min.y + L::ROW_TITLE_DY - 10.0),
                    pos2(r.max.x - 64.0, r.min.y + L::ROW_TITLE_DY + 10.0),
                ),
                prov.title(lang),
                theme::text_link_medium(),
                theme::text(),
                f32::INFINITY,
            );
            let tog = Rect::from_center_size(
                pos2(r.max.x - L::PAD_X - SUB_TOGGLE_W / 2.0, r.min.y + L::ROW_TOGGLE_DY),
                vec2(SUB_TOGGLE_W, SUB_TOGGLE_H),
            );
            widgets::paint_toggle_shaped(&p, tog, false, 0.0, widgets::ToggleShape::Pill);
            if resp.clicked() {
                let f = view.settings.imagehost.form_mut(prov);
                f.expanded = true;
                f.enabled = true;
                // 真机一打开就校验一次：必填没填满，日志里立刻出现一行缺字段。
                if !form.is_valid(prov) {
                    let missing = form.missing(prov);
                    let line = ih_stamp(&clock, capcap_core::imagehost::missing_line(lang, &missing));
                    view.settings.imagehost.push_log(prov.id(), line);
                }
                actions.push(SettingsAction::ImageHostSaved);
            }
            continue;
        }

        // ---- 展开卡 ----
        let n = prov.fields().len();
        let fields_end =
            L::FIELDS_TOP + n as f32 * L::FIELD_H + n.saturating_sub(1) as f32 * L::FIELD_GAP;
        let panel_h = fields_end + 37.0 + L::LOG_H + L::PANEL_PAD_BOTTOM;
        let (slot, _) = ui.allocate_exact_size(
            vec2(full_w, panel_h),
            Sense::hover(),
        );
        let r = Rect::from_min_size(slot.min, vec2(card_w, panel_h));
        let p = ui.painter().clone();
        widgets::paint_card(&p, r, 10);

        // 标题 + 开关（真机标题墨迹中心 = 卡顶 + 18，开关中心同高）
        widgets::text_ink_left(
            &p,
            Rect::from_min_max(
                // 标题墨迹中心 = 卡顶 + 21.5（真机 ink 207..218、卡顶 191）
                pos2(r.min.x + L::PAD_X, r.min.y + 11.5),
                pos2(r.max.x - 64.0, r.min.y + 31.5),
            ),
            prov.title(lang),
            theme::text_link_medium(),
            theme::text(),
            f32::INFINITY,
        );
        let tog = Rect::from_center_size(
            pos2(r.max.x - L::PAD_X - SUB_TOGGLE_W / 2.0, r.min.y + 21.5),
            vec2(SUB_TOGGLE_W, SUB_TOGGLE_H),
        );
        let toggle_resp = ui.interact(
            tog,
            ui.scope_id().with(("ih-toggle", prov.id())),
            Sense::click(),
        );
        // 开关画的是**当前 enabled**，不是恒为 true：关掉后要显示成灰轨道（真机「未测试」态）。
        let enabled_now = view.settings.imagehost.form_or_default(prov).enabled;
        let t = ui.ctx().animate_bool(toggle_resp.id, enabled_now);
        widgets::paint_toggle_shaped(&p, tog, true, t, widgets::ToggleShape::Pill);
        if toggle_resp.clicked() {
            // 真机：关掉开关**不收起卡**，状态变「未测试」，日志补一行「已停用该图床」。
            {
                let f = view.settings.imagehost.form_mut(prov);
                f.enabled = false;
            }
            let line = ih_stamp(&clock, tr(lang, "已停用该图床", "Image host disabled"));
            view.settings.imagehost.push_log(prov.id(), line);
            actions.push(SettingsAction::ImageHostSaved);
        }

        // 字段：标签右对齐 + 自己画底的输入框
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(r)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        for (i, f) in prov.fields().iter().enumerate() {
            let y = r.min.y + L::FIELDS_TOP + i as f32 * (L::FIELD_H + L::FIELD_GAP);
            let box_rect = Rect::from_min_size(
                pos2(r.max.x - L::FIELD_RIGHT - L::FIELD_W, y),
                vec2(L::FIELD_W, L::FIELD_H),
            );
            widgets::text_ink_right(
                &p,
                ih_label_rect(r, box_rect),
                f.label(lang),
                // 真机字段标签是 11pt（SecretId 墨迹 42×8），13pt 会宽到 49 且整体偏上 6px
                theme::text_link_sub(),
                theme::text_desc(),
                f32::INFINITY,
            );
            let mut val = view.settings.imagehost.form_or_default(prov).value(f.key).to_owned();
            let resp = widgets::ih_text_field(
                &mut child,
                box_rect,
                egui::Id::unique(("ih-field", prov.id(), f.key)),
                &mut val,
                f.hint(),
                f.secret,
            );
            if resp.changed() {
                view.settings.imagehost.form_mut(prov).set(f.key, val);
            }
            // 密文字段右侧的眼睛（显示/隐藏）：真机在框内右端 x≈686。
            if f.eye {
                widgets::paint_eye(&p, pos2(box_rect.max.x - 10.0, box_rect.center().y), true);
            }
        }

        // 状态行：胶囊 + 清空 / 保存 / 设为默认
        let form_now = view.settings.imagehost.form_or_default(prov);
        let valid = form_now.is_valid(prov);
        // 状态行不能写死：S3 是 7 个框、COS 是 6 个，写死 242 会压到最后一个框上。
        // 真机关系是「最后一个框底 + 17」= fields_end + 17（COS 实测 225+17=242）。
        // 真机按钮行底色 465..484（中心 474.5）= 最后一个框底 + 20；
        // 原先 +17 会让整行比真机高 3px。
        let sy = r.min.y + fields_end + 20.0;
        // 三态（真机实测）：开关关着 = 灰点「未测试」；开着但必填没满 = 橙点「无效的配置」；
        // 开着且填满 = 正常态。
        // 真机 R0 反证：COS 的开关是**关**的，状态行照样是「无效的配置」，
        // 所以状态只看必填是否填满，与开关无关（原先按 enabled 分三态是错的）。
        let _ = enabled_now;
        let (status_text, status_ok) = if valid {
            (tr(lang, "有效的配置", "Valid configuration"), true)
        } else {
            (tr(lang, "无效的配置", "Invalid configuration"), false)
        };
        widgets::status_pill(&p, r.min.x + L::PAD_X, sy, status_text, status_ok);
        // 三按钮几何（真机实测，均相对卡右 706 量）：清空底色 529..570、保存 579..620、
        // 「设为默认」无底色仅灰字 640..681；间隙 9 / 20，右缩 25。
        let bh = 20.0;
        let mut bx = r.max.x - 25.0;
        let def_w = 41.0;
        let def_rect = Rect::from_min_size(pos2(bx - def_w, sy - bh / 2.0), vec2(def_w, bh));
        bx -= def_w + 20.0;
        let save_w = 42.0;
        let save_rect = Rect::from_min_size(pos2(bx - save_w, sy - bh / 2.0), vec2(save_w, bh));
        bx -= save_w + 9.0;
        let clear_w = 42.0;
        let clear_rect = Rect::from_min_size(pos2(bx - clear_w, sy - bh / 2.0), vec2(clear_w, bh));

        if widgets::ih_button(ui, clear_rect, tr(lang, "清空", "Clear"), true) {
            view.settings.imagehost.form_mut(prov).clear();
            view.settings.imagehost.clear_log(prov.id());
            let line = ih_stamp(&clock, tr(lang, "已清空配置", "Configuration cleared"));
            view.settings.imagehost.push_log(prov.id(), line);
        }
        if widgets::ih_button(ui, save_rect, tr(lang, "保存", "Save"), true) {
            let missing = view.settings.imagehost.form_mut(prov).missing(prov);
            if missing.is_empty() {
                view.settings.imagehost.form_mut(prov).is_default = true;
                view.settings.imagehost.default_provider = Some(prov.id().to_owned());
                let line = ih_stamp(&clock, tr(lang, "配置已保存", "Configuration saved"));
                view.settings.imagehost.push_log(prov.id(), line);
                actions.push(SettingsAction::ImageHostSaved);
            } else {
                let line = ih_stamp(&clock, capcap_core::imagehost::missing_line(lang, &missing));
                view.settings.imagehost.push_log(prov.id(), line);
            }
        }
        let is_default = view.settings.imagehost.default_provider.as_deref() == Some(prov.id());
        if widgets::ih_button(
            ui,
            def_rect,
            tr(lang, "设为默认", "Set default"),
            valid && !is_default,
        ) {
            view.settings.imagehost.default_provider = Some(prov.id().to_owned());
            view.settings.imagehost.form_mut(prov).is_default = true;
            actions.push(SettingsAction::ImageHostSaved);
        }

        // 日志框
        let log_rect = Rect::from_min_max(
            pos2(r.min.x + L::LOG_INSET_L, r.min.y + fields_end + 37.0),
            pos2(
                r.max.x - L::LOG_INSET_R,
                r.min.y + fields_end + 37.0 + L::LOG_H,
            ),
        );
        let log = view.settings.imagehost.log_of(prov.id()).to_vec();
        widgets::log_box(&p, log_rect, &log);
    }
}

#[cfg(test)]
mod tests {
    use super::SettingsTab;

    #[test]
    fn 侧栏只列出已经能用的页面() {
        assert_eq!(
            SettingsTab::MENU,
            [
                SettingsTab::General,
                SettingsTab::Shortcuts,
                SettingsTab::Toolbar,
                SettingsTab::Capture,
                SettingsTab::History,
                SettingsTab::Files,
                SettingsTab::About,
            ]
        );
        for hidden in [
            SettingsTab::Recording,
            SettingsTab::ImageHost,
            SettingsTab::Ocr,
            SettingsTab::Translate,
            SettingsTab::Permission,
        ] {
            assert!(!SettingsTab::MENU.contains(&hidden));
        }
        assert!(SettingsTab::Capture.starts_group());
        assert!(SettingsTab::About.starts_group());
        assert!(!SettingsTab::ImageHost.starts_group());
    }

    #[test]
    fn 每个页面的_id_都能反查() {
        for t in SettingsTab::ALL {
            assert_eq!(SettingsTab::from_id(t.id()), Some(t));
        }
        assert_eq!(SettingsTab::from_id("nope"), None);
    }
}
