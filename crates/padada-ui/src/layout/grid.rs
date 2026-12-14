//! 设计系统的公共几何 Token：4pt 栅格、圆角、行高、卡片最大宽度。
//!
//! Step 1 先落地为唯一常量源；外壳尺寸（880×640 / 侧栏 204 等）在 Step 3
//! 随设置窗口重构一起启用，页面现在只共用「卡片宽度 / 圆角 / 间距」。

// ===================== 4pt 基准栅格 =====================
/// 极紧：图标与标签、同组小按钮
pub const SPACE_XS: f32 = 4.0;
/// 紧凑：表单字段间、工具瓦片、胶囊组
pub const SPACE_SM: f32 = 8.0;
/// 标准：卡片间距、行内左右控件间距
pub const SPACE_MD: f32 = 12.0;
/// 舒适：卡片内边距、段间距
pub const SPACE_LG: f32 = 16.0;
/// 宏观：内容区左右留白
pub const SPACE_XL: f32 = 24.0;

// ===================== 圆角（4 档 + 胶囊）=====================
/// 小标签、尺寸胶囊、状态微章、工具角标
pub const RADIUS_XS: u8 = 4;
/// 按钮、输入框、下拉触发器、键帽、工具栏瓦片
pub const RADIUS_SM: u8 = 8;
/// 弹出菜单、右键菜单、Toast、折叠行块
pub const RADIUS_MD: u8 = 10;
/// 浮层 / 弹窗 / HUD / 折叠面板
pub const RADIUS_LG: u8 = 12;
/// 侧栏导航项
pub const RADIUS_NAV: u8 = 9;
/// 胶囊（开关轨道、状态胶囊、分段选中滑块）；egui 用 u8 圆角，255 即全圆
pub const RADIUS_PILL: u8 = 255;

// ===================== 卡片宽度 =====================
/// 全站设置卡片最大宽度（流式单列居中容器）
pub const CARD_MAX_W: f32 = 620.0;
/// 卡片宽度唯一公式：内容可用宽与上限取较小值。
///
/// 所有设置页都必须走这一处，禁止再写 `-17` / `-19` / 硬编码 `434`。
pub fn card_width(available: f32) -> f32 {
    available.clamp(1.0, CARD_MAX_W)
}

// ===================== 行高 =====================
/// 卡片内组标题行
pub const ROW_GROUP_H: f32 = 40.0;
/// 单行标签 + 开关/下拉/按钮/键帽
pub const ROW_SINGLE_H: f32 = 48.0;
/// 主标签 + 1 行副标题
pub const ROW_DOUBLE_H: f32 = 56.0;
/// 主标签 + 2 行副标题
pub const ROW_DOUBLE_2_H: f32 = 70.0;
/// 标题+数值行 + 滑杆 + 说明
pub const ROW_SLIDER_H: f32 = 72.0;
/// 卡片统一水平内边距（单层表面：与页面边距对齐）
pub const CARD_PAD_X: f32 = 0.0;

// ===================== 设置窗口 =====================
/// 默认窗口尺寸（CapCap 轻量化）
pub const WINDOW_DEFAULT_W: f32 = 900.0;
pub const WINDOW_DEFAULT_H: f32 = 640.0;
/// 最小窗口尺寸
pub const WINDOW_MIN_W: f32 = 780.0;
pub const WINDOW_MIN_H: f32 = 560.0;
/// 统一标题栏高度（轻量 38）
pub const TITLEBAR_H: f32 = 38.0;
/// 侧栏宽度
pub const SIDEBAR_W: f32 = 196.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_width_never_exceeds_cap() {
        assert_eq!(card_width(2000.0), CARD_MAX_W);
        assert_eq!(card_width(452.0), 452.0);
        assert!(card_width(0.0) >= 1.0, "宽度下限保护，避免 egui panic");
    }

    #[test]
    fn radii_are_ordered() {
        assert!(RADIUS_XS < RADIUS_SM && RADIUS_SM < RADIUS_MD && RADIUS_MD < RADIUS_LG);
    }
}
