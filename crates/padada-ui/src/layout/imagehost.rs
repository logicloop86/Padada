//! `layout` 的 imagehost 分组（数值唯一真源）。

/// 图床页几何（全部实测自真机展开「腾讯云 COS」的截图）。
///
/// 这一页跟别的页不一样的地方：**每行一张独立卡**（卡底 `card_bg`、描边
/// `card_stroke`，不是 `block_bg`），行高 56、行间距 12；第一行是
/// 「复制为 Markdown 链接」，带三行说明，整卡 84 高。

/// 单行卡高度（含 1px 描边）
pub const ROW_H: f32 = 56.0;
/// 行与行之间的空隙
pub const ROW_GAP: f32 = 12.0;
/// 第一行（Markdown）卡高度
pub const MARKDOWN_H: f32 = 96.0;
/// 卡片右沿相对内容区右沿的内缩（旧真机 706；Step 1 后外沿统一 724，内页待 Step 4 重算）
/// 卡内左右内边距（标题 x = 卡左 + 14）
pub const PAD_X: f32 = 16.0;

/// 第一行标题墨迹中心相对卡顶（真机 ink 108..120，卡顶 94）
pub const MD_TITLE_DY: f32 = 21.0;
/// 第一行三行说明的墨迹中心（126..137 / 140..151 / 154..165）
pub const MD_SUB_DY: [f32; 2] = [42.0, 60.0];
/// 单行卡标题墨迹中心相对卡顶（真机 ink 207..219，卡顶 191）
pub const ROW_TITLE_DY: f32 = 26.0;
/// 单行卡里开关的中心相对卡顶（真机滑块 205..220、卡顶 191 → 中心 21.5，
/// 与标题墨迹对齐，而不是与卡中心对齐）
pub const ROW_TOGGLE_DY: f32 = 21.5;
/// 名称旁展开/收起箭头与开关之间的空隙。箭头本身的边长在 `widgets::CHEVRON_HIT`。
pub const CHEVRON_GAP: f32 = 6.0;

/// 展开卡：字段区顶部相对卡顶（真机 COS 首框 233、卡顶 191 → 42）
pub const FIELDS_TOP: f32 = 43.0;
/// 输入框高度（与翻译页共用 `layout::control` 的唯一来源）
pub const FIELD_H: f32 = super::control::FIELD_H;
/// 输入框之间的竖向间距
pub const FIELD_GAP: f32 = super::control::FIELD_GAP;
/// 输入框右沿相对卡右的内缩（旧真机框右 695、卡右 706；Step 4 重算）
// 旧真机量：框底色 441..691（宽 250、右缩 15 到卡右 706）。Step 4 随卡片变宽复测。
pub const FIELD_RIGHT: f32 = 15.0;
/// 输入框宽度（旧真机 434..695）
pub const FIELD_W: f32 = 252.0;
/// 标签右沿与输入框左沿之间留的空（真机标签墨迹止于 428、框起 440）
pub const LABEL_GAP: f32 = 11.0;

/// 状态行（胶囊 + 三个按钮）墨迹中心相对卡顶（真机 368..382）
pub const STATUS_DY: f32 = 242.0; // 仅作 COS(6 框) 的校验值，实际用 fields_end + 17
/// 日志框顶部相对卡顶（真机约 395）
pub const LOG_TOP: f32 = 262.0;
/// 日志框高度（真机 395..517）
pub const LOG_H: f32 = 122.0;
/// 日志框左右内缩（旧真机 287..693，卡 272..706）
pub const LOG_INSET_L: f32 = 15.0;
pub const LOG_INSET_R: f32 = 13.0;
/// 展开卡底部留白（真机日志底 517、卡底 528）
pub const PANEL_PAD_BOTTOM: f32 = 11.0;
