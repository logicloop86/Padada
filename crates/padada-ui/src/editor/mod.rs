//! 编辑器视图：画布 + 浮动工具栏 + 侧栏 + 样式条。
//!
//! 与 padada 一致的三段式布局：
//! 1. 画布贴着截图（背景是被压暗的冻结帧）；
//! 2. 主工具栏贴着图片边缘浮动，工具 / 撤销 / 输出三组用分隔线隔开；
//! 3. 左侧竖排侧栏放「选择、橡皮、取色、设置」这类低频但常驻的工具。

use padada_core::toolbar::ToolbarLayout;
use padada_core::{Annotation, Lang, Tool};
use egui::{Color32, Rect as ERect, Vec2};

mod annotation;
mod input;
mod bars;
mod delete_menu;
mod view;

pub use annotation::{
    paint_annotation, paint_hover_frame, paint_selection_box, paint_selection_frame,
    paint_spotlights,
    rotation_handle_geometry, selection_handles, tool_name, CanvasTexture,
};
pub use delete_menu::{delete_menu, DeleteMenuAction};
pub use input::annotation_input;
pub use view::{show, toolbar_action};

#[derive(Clone, Debug, PartialEq)]
pub enum EditorAction {
    SetTool(Tool),
    ToggleHandTool,
    Undo,
    Redo,
    Copy,
    Save,
    Pin,
    Cancel,
    Color(Color32),
    /// 展开/收起调色盘。
    ToggleColorPanel,
    Width(f32),
    FontSize(f32),
    /// 马赛克/模糊块尺寸（图片像素）。
    Block(f32),
    /// 放大镜倍率。
    MagnifierZoom(f32),
    /// 顺时针旋转画布 90°（底图与标注一起转）。
    Rotate,
    /// 给底图加留白、圆角与投影。
    Beautify,
    /// 插入一张外部图片（以图片标注的形式，可拖动/删除/撤销）。
    InsertImage,
    /// 切换矩形/椭圆的填充。
    Filled(bool),
    Dash(bool),
    /// 切换文字加粗。
    Bold(bool),
    /// 切换矩形圆角。
    Rounded(bool),
    /// 切换文字描边。
    Outline(bool),
    /// 切换画笔手绘风格。
    Sketch(bool),
    /// 选中一个表情。
    Emoji(String),
    /// 识别当前画布里的文字（后台线程跑，结果回主线程复制）。
    Ocr,
    /// 截图翻译：OCR 后交给设置页启用的翻译提供商。
    ScreenshotTranslate,
    /// 把当前画布上传到设置页启用的图床。
    Upload,
    /// 进入滚动截图（窗口缩成小浮窗，按间隔拼接）。
    ScrollCapture,
    /// 开始/停止屏幕录制。
    Record,
    /// 一键敏感打码（本机 OCR + 正则 → 可撤销马赛克块）。
    AutoMask,
    /// 凭证水印开关（右下角时间戳角标）。
    ToggleCredentialWatermark,
    DeleteSelected,
    ToggleEyedropper,
    OpenSettings,
}

pub struct EditorView<'a> {
    /// 拖动标注时命中的对齐参考线（每个轴最多一条）；None 表示不画。
    pub guides: Option<padada_core::alignment::Guides>,
    pub texture: CanvasTexture,
    pub image_size: (u32, u32),
    /// 美化开启时显示整张美化结果图；标注仍按 `texture` + `image_size`
    /// 映射到内层截图区域，因此坐标与未美化时完全一致。
    pub beautify: Option<BeautifyPreview>,
    /// 选区边框是否可拖（框选态 true；编辑态 false —— 对齐 CapCap：编辑器里
    /// 只标注，不重新裁剪截图；要改范围按 Esc 回框选态）。
    pub frame_editable: bool,
    /// Live crop of the frozen screen. The previous preview may be drawn in its original position.
    pub capture_drag: Option<CaptureDragPreview<'a>>,
    pub canvas_offset: Vec2,
    /// 预览图缩放倍数（1.0 = 适应窗口）。
    pub zoom: f32,
    pub hand_tool: bool,
    /// 指定画布在屏幕上的位置（padada 的浮动编辑：图片就地贴在选区上）；
    /// 为 None 时按「居中、最大不超过原尺寸」自动布局（历史图再编辑走这条路）。
    pub preferred_rect: Option<ERect>,
    /// 拖动选区时，虚线框单独画在这里；图片仍停在 `preferred_rect`。
    /// 与 `preferred_rect` 同一坐标系（尚未叠加 `canvas_offset`）。
    pub frame_rect: Option<ERect>,
    /// 编辑态拖选区手柄时的草稿（图片坐标）。
    pub frame_crop: Option<padada_core::Rect>,
    /// 编辑态拖绿框/手柄时的实时裁剪预览（冻结帧坐标）。
    pub frame_preview: Option<FrameAdjustPreview<'a>>,
    /// 用户配置的工具栏布局：主工具栏（bottom）与侧工具栏（右侧竖栏）。
    pub toolbar: &'a ToolbarLayout,
    pub shortcuts: &'a std::collections::BTreeMap<String, String>,
    pub mac: bool,
    pub tool: Tool,
    pub color: Color32,
    pub width: f32,
    pub font_size: f32,
    /// 正在就地编辑的文字标注 id：不要再画它的占位符/旧内容。
    pub text_editing: Option<u64>,
    pub block: f32,
    pub magnifier_zoom: f32,
    /// 矩形/椭圆是否填充。
    pub filled: bool,
    /// 描边是否虚线。
    pub dash: bool,
    /// 文字是否加粗。
    pub bold: bool,
    /// 矩形是否圆角。
    pub rounded: bool,
    /// 文字是否描边。
    pub outline: bool,
    /// 画笔是否手绘风格。
    pub sketch: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub drafting: Option<&'a Annotation>,
    /// 还没烘焙进预览纹理的标注：先矢量画上去，不等导出。
    pub pending: &'a [&'a Annotation],
    pub selected: Option<u64>,
    /// 选中标注对应的样式工具；Select 工具下据此显示样式条。
    pub selected_tool: Option<Tool>,
    /// 鼠标悬停标注的包围盒（只画淡框）。
    pub hover_bounds: Option<padada_core::Rect>,
    /// 裁剪工具拖拽中的矩形（图片坐标）。
    pub crop_draft: Option<padada_core::Rect>,
    /// 当前选中的表情（表情工具高亮它）。
    pub emoji: &'a str,
    /// 是否正在录屏（高亮录制按钮）。
    pub recording: bool,
    pub lang: Lang,
    pub eyedropper: bool,
    /// 展开的调色盘是否打开。
    pub color_panel: bool,
    pub toast: Option<&'a str>,
    pub scale_hint: Option<String>,
    pub watermark: Option<WatermarkPreview<'a>>,
    /// 凭证模式：样式条显示「自动打码敏感项」「凭证水印」两枚胶囊。
    pub credential_mode: bool,
    pub credential_watermark: bool,
}

pub struct CaptureDragPreview<'a> {
    pub frozen: &'a egui::TextureHandle,
    pub uv: ERect,
    pub original_preview_rect: Option<ERect>,
}

/// 主画布上的美化结果：整张输出纹理（背景 + 内边距 + 圆角 + 投影 + 标题栏）
/// 以及源截图在输出中的像素偏移。
pub struct BeautifyPreview {
    pub texture: CanvasTexture,
    /// 输出图像素尺寸（用于画布自适应缩放）。
    pub output_size: (u32, u32),
    /// 源截图左上角相对输出图左上角的偏移（输出像素）。
    pub content_offset: (u32, u32),
}

/// 编辑态调整截图绿框时的实时裁剪预览。
///
/// 坐标全部是冻结帧绝对像素：`old_selection` 对应当前画布底图（doc 原点），
/// `new_selection` 是本次拖拽的草稿选区；视图用同一套冻结帧坐标把新框里的
/// 原图内容实时画出来，松手前就不再是黑块/残留亮块。
pub struct FrameAdjustPreview<'a> {
    /// 整屏冻结帧纹理；历史图再编辑没有冻结帧时为 None（只能从旧画布裁切预览）。
    pub frozen: Option<&'a egui::TextureHandle>,
    pub frozen_size: (u32, u32),
    pub old_selection: padada_core::Rect,
    pub new_selection: padada_core::Rect,
}

/// 编辑器里的水印预览（与导出共用 `core::watermark::overlay_origin`）。
pub struct WatermarkPreview<'a> {
    pub text: &'a str,
    /// 图片水印：（纹理 id，原图尺寸）。文字为空时使用。
    pub image: Option<(egui::TextureId, (u32, u32))>,
    pub position: padada_core::watermark::WatermarkPosition,
    pub opacity: u8,
    pub margin: u32,
    pub font_size: f32,
    /// `core::export::overlay_text_extent` 的结果（图片像素）。
    pub text_size: (f32, f32),
}

pub struct EditorFrame {
    pub actions: Vec<EditorAction>,
    /// 图片在屏幕上的位置（points）
    pub image_rect: ERect,
    /// points per image pixel
    pub spx: f32,
    /// A hand drag started in the canvas or on the toolbar button.
    pub pan_started: bool,
    pub hand_button: Option<ERect>,
    /// Action controls can overlap the selection when it reaches a screen edge.
    pub action_bar: Option<ERect>,
    /// 浮动工具栏矩形：全屏选区时它就落在图片内部，必须从画布命中里排除。
    pub toolbar: Option<ERect>,
}

impl EditorFrame {
    pub fn over_action_controls(&self, pointer: egui::Pos2) -> bool {
        self.action_bar.is_some_and(|bar| bar.contains(pointer))
            || self.hand_button.is_some_and(|button| button.contains(pointer))
            || self.toolbar.is_some_and(|bar| bar.contains(pointer))
    }
}




/// 缩放/平移之后，冻结帧那张图在屏幕上的位置。
///
/// 画布只显示选区那块（文档），所以「指针对应冻结帧的哪个像素」必须按**画布**
/// 反推：把冻结帧按画布的同一比例尺铺开，让选区左上角对齐画布左上角。
/// 两处一旦用不同算式，缩放后边框的命中区就会和画面对不上
/// （实测：缩小画布后鼠标定位不到边框、也拖不大）。
///
/// 返回 (冻结帧在屏幕上的矩形, 画布矩形, 每像素几个点)。
pub fn frozen_rect_on_screen(
    preferred: Option<egui::Rect>,
    image_size: (u32, u32),
    frozen_size: (u32, u32),
    selection: padada_core::geometry::Rect,
    zoom: f32,
    full: egui::Rect,
    offset: egui::Vec2,
) -> (egui::Rect, egui::Rect, f32) {
    let (image_rect, spx) = canvas_layout(preferred, image_size, zoom, full, offset);
    let frozen = egui::Rect::from_min_size(
        image_rect.min - egui::vec2(selection.x * spx, selection.y * spx),
        egui::vec2(frozen_size.0 as f32 * spx, frozen_size.1 as f32 * spx),
    );
    (frozen, image_rect, spx)
}


/// 实时调整截图框时，由画布映射与新旧选区算出「冻结帧整屏」和「新框」的屏幕矩形。
///
/// 旧画布矩形 `image_rect` 的左上角对应冻结帧像素 `old_selection.min`，
/// `spx` 是每个冻结帧像素占的逻辑点数；新框按同一比例尺平移/缩放，
/// 这样拖动过程中画面与绿框、以及松手后的画布位置使用同一坐标基准。
pub fn frame_preview_rects(
    image_rect: egui::Rect,
    spx: f32,
    old_selection: padada_core::geometry::Rect,
    new_selection: padada_core::geometry::Rect,
    frozen_size: (u32, u32),
) -> (egui::Rect, egui::Rect) {
    let frozen_screen = egui::Rect::from_min_size(
        image_rect.min - egui::vec2(old_selection.x * spx, old_selection.y * spx),
        egui::vec2(frozen_size.0 as f32 * spx, frozen_size.1 as f32 * spx),
    );
    let live_frame = egui::Rect::from_min_size(
        egui::pos2(
            image_rect.min.x + (new_selection.x - old_selection.x) * spx,
            image_rect.min.y + (new_selection.y - old_selection.y) * spx,
        ),
        egui::vec2(new_selection.w * spx, new_selection.h * spx),
    );
    (frozen_screen, live_frame)
}

/// 画布缩放的范围。0.25 以下没有可读性，4.0 以上早就变成马赛克；
/// 与 CapCap「适应窗口 ↔ 必要时放大」的定位一致，不再给 0.1–8.0。
pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 4.0;

/// 编辑器的视图变换：缩放 + 平移。
///
/// 等价于 CapCap 的 EditorScrollView + presentationScale：画布尺寸 = 图像尺寸 ×
/// 比例，平移量由调用方给，二者合成一次静态布局。全项目只允许经这里把
/// 「图像像素」和「屏幕点」互相换算——之前画布、命中、虚线框各算一遍，
/// 缩放一介入就会互相打架（命中不到边框、框飞走、拖不动都是这么来的）。
#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub zoom: f32,
    pub pan: egui::Vec2,
}

impl Viewport {
    pub fn new(zoom: f32, pan: egui::Vec2) -> Self {
        Self {
            zoom: zoom.clamp(ZOOM_MIN, ZOOM_MAX),
            pan,
        }
    }

    /// 画布在屏幕上的矩形，以及「每图像像素占几个点」。
    pub fn canvas_rect(
        &self,
        preferred: Option<egui::Rect>,
        image_size: (u32, u32),
        full: egui::Rect,
    ) -> (egui::Rect, f32) {
        canvas_layout(preferred, image_size, self.zoom, full, self.pan)
    }

    /// 图像像素 → 屏幕点。
    pub fn image_to_screen(&self, canvas: egui::Rect, spx: f32, x: f32, y: f32) -> egui::Pos2 {
        egui::pos2(canvas.min.x + x * spx, canvas.min.y + y * spx)
    }

    /// 屏幕点 → 图像像素。
    pub fn screen_to_image(&self, canvas: egui::Rect, spx: f32, p: egui::Pos2) -> (f32, f32) {
        let s = if spx.abs() < 1e-6 { 1e-6 } else { spx };
        ((p.x - canvas.min.x) / s, (p.y - canvas.min.y) / s)
    }
}

/// 画布布局的唯一算式：view 与预览烘焙共用，避免两处比例尺不一致。
pub fn canvas_layout(
    preferred: Option<egui::Rect>,
    image_size: (u32, u32),
    zoom: f32,
    full: egui::Rect,
    offset: egui::Vec2,
) -> (egui::Rect, f32) {
    let (iw, ih) = (image_size.0.max(1) as f32, image_size.1.max(1) as f32);
    let zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
    let (rect, spx) = match preferred {
        Some(r) => {
            let base = (r.width() / iw).min(r.height() / ih).max(0.0001);
            let spx = base * zoom;
            (
                egui::Rect::from_center_size(r.center(), egui::Vec2::new(iw * spx, ih * spx)),
                spx,
            )
        }
        None => {
            let margin = 92.0;
            let avail = egui::Vec2::new(
                full.width() - margin * 2.0,
                full.height() - margin * 2.0,
            );
            let spx = ((avail.x / iw).min(avail.y / ih).min(1.0)) * zoom;
            (
                egui::Rect::from_center_size(
                    egui::pos2(full.center().x, full.center().y - 8.0),
                    egui::Vec2::new(iw * spx, ih * spx),
                ),
                spx,
            )
        }
    };
    (rect.translate(offset), spx)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 缩放/平移之后，「冻结帧像素 ↔ 屏幕」的映射必须和画布严丝合缝：
    /// 选区四角映射回去，正好落在画布四角。否则边框命中区会和画面对不上
    /// （实测现象：缩小画布后鼠标定位不到边框、也拖不大）。
    #[test]
    fn frozen_map_matches_canvas_at_any_zoom() {
        let full = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1536.0, 960.0));
        // 选区是冻结帧像素（1600×1000），画到屏幕上就是 800×500 点（200% 缩放）。
        let sel = padada_core::geometry::Rect::new(600.0, 400.0, 1600.0, 1000.0);
        let (dw, dh) = (1600u32, 1000u32);
        let frozen = (3072u32, 1920u32);
        for &zoom in &[0.1f32, 0.5, 1.0, 2.0, 8.0] {
            for &off in &[egui::Vec2::ZERO, egui::vec2(37.0, -21.0)] {
                let preferred =
                    egui::Rect::from_min_size(egui::pos2(300.0, 200.0), egui::vec2(800.0, 500.0));
                let (f, img, spx) = frozen_rect_on_screen(
                    Some(preferred),
                    (dw, dh),
                    frozen,
                    sel,
                    zoom,
                    full,
                    off,
                );
                let tl = f.min + egui::vec2(sel.x * spx, sel.y * spx);
                let br = f.min + egui::vec2(sel.right() * spx, sel.bottom() * spx);
                assert!((tl.x - img.min.x).abs() < 0.01, "zoom={zoom} off={off:?} tl.x");
                assert!((tl.y - img.min.y).abs() < 0.01, "zoom={zoom} off={off:?} tl.y");
                assert!((br.x - img.max.x).abs() < 0.01, "zoom={zoom} off={off:?} br.x");
                assert!((br.y - img.max.y).abs() < 0.01, "zoom={zoom} off={off:?} br.y");
            }
        }
    }
    /// 实时调整截图框：冻结帧整屏位置不变，新框跟着拖拽选区在同比例尺下移动/缩放。
    #[test]
    fn frame_preview_rects_follow_frame_and_keep_frozen_anchor() {
        let image_rect =
            egui::Rect::from_min_size(egui::pos2(400.0, 250.0), egui::vec2(500.0, 350.0));
        let spx = 0.5;
        let frozen = (3072u32, 1920u32);
        let old = padada_core::geometry::Rect::new(800.0, 500.0, 1000.0, 700.0);
        let grow = padada_core::geometry::Rect::new(800.0, 500.0, 1400.0, 1000.0);
        let (frozen_rect, live) = frame_preview_rects(image_rect, spx, old, grow, frozen);
        assert_eq!(frozen_rect.min, egui::pos2(0.0, 0.0));
        assert_eq!(frozen_rect.size(), egui::vec2(1536.0, 960.0));
        assert_eq!(live.min, egui::pos2(400.0, 250.0));
        assert_eq!(live.size(), egui::vec2(700.0, 500.0));

        // 移动选区：整屏坐标不动，框按冻结帧像素位移映射。
        let moved = padada_core::geometry::Rect::new(1000.0, 650.0, 1000.0, 700.0);
        let (frozen_rect, live) = frame_preview_rects(image_rect, spx, old, moved, frozen);
        assert_eq!(frozen_rect.min, egui::pos2(0.0, 0.0));
        assert_eq!(live.min, egui::pos2(500.0, 325.0));
        assert_eq!(live.size(), egui::vec2(500.0, 350.0));

        // 缩小并改变左上角：画布锚点仍在旧选区上，新框向对应方向收缩。
        let shrink = padada_core::geometry::Rect::new(900.0, 600.0, 700.0, 500.0);
        let (_, live) = frame_preview_rects(image_rect, spx, old, shrink, frozen);
        assert_eq!(live.min, egui::pos2(450.0, 300.0));
        assert_eq!(live.size(), egui::vec2(350.0, 250.0));
    }

    /// 图像像素 ⇄ 屏幕点必须是严格的互逆变换，否则命中与绘制会各走一套。
    #[test]
    fn viewport_round_trips_at_any_zoom() {
        let full = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1536.0, 960.0));
        let preferred =
            egui::Rect::from_min_size(egui::pos2(300.0, 200.0), egui::vec2(800.0, 500.0));
        let (iw, ih) = (1600u32, 1000u32);
        for &zoom in &[0.1f32, 0.5, 1.0, 2.0, 8.0] {
            for &pan in &[egui::Vec2::ZERO, egui::vec2(37.0, -21.0)] {
                let vp = Viewport::new(zoom, pan);
                let (canvas, spx) = vp.canvas_rect(Some(preferred), (iw, ih), full);
                for &(x, y) in &[(0.0f32, 0.0f32), (800.0, 500.0), (1599.0, 999.0)] {
                    let s = vp.image_to_screen(canvas, spx, x, y);
                    let (bx, by) = vp.screen_to_image(canvas, spx, s);
                    assert!((bx - x).abs() < 0.01, "zoom={zoom} pan={pan:?} x {bx} vs {x}");
                    assert!((by - y).abs() < 0.01, "zoom={zoom} pan={pan:?} y {by} vs {y}");
                }
            }
        }
    }

}
/// 只画在编辑器的指针层，不写入标注文档。
pub fn paint_drag_indicator(painter: &egui::Painter, center: egui::Pos2) {
    let radius = crate::layout::editor::SELECTION_HIT * 2.0;
    painter.circle_stroke(center, radius, egui::Stroke::new(4.0, crate::theme::window_bg()));
    painter.circle_stroke(center, radius, egui::Stroke::new(2.0, crate::theme::accent()));
}
