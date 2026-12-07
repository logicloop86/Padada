//! 编辑器视图：画布 + 浮动工具栏 + 侧栏 + 样式条。
//!
//! 与 capcap 一致的三段式布局：
//! 1. 画布贴着截图（背景是被压暗的冻结帧）；
//! 2. 主工具栏贴着图片边缘浮动，工具 / 撤销 / 输出三组用分隔线隔开；
//! 3. 左侧竖排侧栏放「选择、橡皮、取色、设置」这类低频但常驻的工具。

use capcap_core::{Annotation, Lang, Tool};
use egui::{Color32, Rect as ERect};

mod annotation;
mod view;

pub use annotation::{paint_annotation, paint_selection_box, selection_handles, tool_name};
pub use view::show;

#[derive(Clone, Debug, PartialEq)]
pub enum EditorAction {
    SetTool(Tool),
    Undo,
    Redo,
    Copy,
    Save,
    Pin,
    Cancel,
    Color(Color32),
    Width(f32),
    FontSize(f32),
    DeleteSelected,
    ToggleEyedropper,
    OpenSettings,
}

pub struct EditorView<'a> {
    pub texture: &'a egui::TextureHandle,
    pub image_size: (u32, u32),
    pub tool: Tool,
    pub color: Color32,
    pub width: f32,
    pub font_size: f32,
    pub can_undo: bool,
    pub can_redo: bool,
    pub drafting: Option<&'a Annotation>,
    pub selected: Option<u64>,
    pub lang: Lang,
    pub eyedropper: bool,
    pub toast: Option<&'a str>,
    pub scale_hint: Option<&'a str>,
}

pub struct EditorFrame {
    pub actions: Vec<EditorAction>,
    /// 图片在屏幕上的位置（points）
    pub image_rect: ERect,
    /// points per image pixel
    pub spx: f32,
}

