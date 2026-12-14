//! 应用状态机的纯类型定义。

use padada_core::{Pt, Rect};

/// 托盘/热键进入编辑器时预设的工作流。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkflowPreset {
    /// 截图即译：框选松手后自动 OCR + 翻译，浮窗贴选区右侧。
    Translate,
    /// 竞品并排：与上一张历史截图横排 A|B。
    Compare,
    /// 网页长截图：框选后进入滚动拼接。
    Scroll,
    /// 提取外文文案：框选松手后直接 OCR。
    Ocr,
    /// 凭证截图：默认马赛克 + 凭证水印。
    Credential,
    /// 步骤图说明：默认序号工具。
    Steps,
    /// 截后直传图床。
    UploadAfter,
}

/// 任何时刻只有一个模式，所有「窗口多大、按 Esc 意味着什么」的问题都由它决定。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Hidden,
    /// 倒计时：铺满目标屏，显示剩余秒数，到点再抓冻结帧。
    Countdown,
    Capture,
    Edit,
    /// 滚动截图：窗口缩成一个小浮窗，按间隔抓取选区并拼接。
    #[allow(dead_code)] // 改版期间入口暂时关闭，状态保留。
    Scroll,
    Settings,
}

/// 长截图抓屏的分段状态：状态窗压住选区时，把「移开 → 抓屏 → 移回」拆到帧间，
/// 不在 UI 线程上 sleep（铁律六·32）。90ms / 30ms 只是给合成器留的落地时间。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollShotPhase {
    Idle,
    /// 状态窗已移出屏幕，等到 `resume_at` 再抓屏。
    MovedAway { resume_at: std::time::Instant },
    /// 已抓完并把状态窗移回，等到 `resume_at` 才允许开始下一轮。
    Restored { resume_at: std::time::Instant },
}

/// 滚动截图的运行态。
pub struct ScrollCapture {
    /// 长图与重叠状态都在这里；固定页头/页脚去重也由它完成。
    pub stitcher: padada_core::stitch::Stitcher,
    pub selection: Rect,
    pub bounds: Rect,
    pub scale: f32,
    pub status_pos: egui::Pos2,
    pub frames: usize,
    pub misses: u32,
    /// 连续多少帧页面没动（自动滚动到页尾时用来收尾）。
    pub stalls: u32,
    pub last_shot: std::time::Instant,
    pub hint: Option<String>,
    /// 是否已经开始：false 时先让用户选「自动滚动 / 手动滚动」。
    pub started: bool,
    /// 自动滚动：每抓一帧就模拟一次滚轮；false = 手动滚动。
    pub auto: bool,
    /// 选区中心的屏幕逻辑点（发送滚轮前再乘 scale 换成物理像素）。
    pub scroll_pt: egui::Pos2,
    /// 最后一次“画面确实变了”的时间：手动模式下用它判断用户是否还在滚。
    pub last_change: std::time::Instant,
    /// 抓屏的分段状态（见 [`ScrollShotPhase`]）。
    pub shot_phase: ScrollShotPhase,
}

/// 当前正在进行的指针拖拽。一个字段记录所有拖拽类型，避免到处散落布尔开关。
#[derive(Clone, Debug)]
pub enum Drag {
    None,
    Creating {
        anchor: Pt,
    },
    /// 在空白处拖出框选矩形（框内/相交的标注全部选中）。
    Marquee {
        start: Pt,
        current: Pt,
        additive: bool,
    },
    MovingSelection {
        grab: Pt,
        original: Rect,
    },
    ResizingSelection {
        handle: usize,
        original: Rect,
    },
    /// 编辑态未选中标注时，拖选区 8 手柄微调范围；松手裁进文档撤销栈。
    ResizingFrame {
        handle: usize,
        original: Rect,
    },
    /// 只移动画布在视口中的位置，文档及截图坐标保持原样。
    PanningCanvas {
        grab: egui::Pos2,
        offset: egui::Vec2,
        image_rect: egui::Rect,
    },
    PendingSelectionDrag {
        origin: Pt,
        remove_on_click: Option<u64>,
    },
    MovingAnnotations {
        ids: Vec<u64>,
        last: Pt,
    },
    /// 拖放大镜的取样圈：把取样点挪到指针下；靠近镜片圆心则重置为 None。
    MagnifierSource {
        id: u64,
    },
    /// 拖文字标注的选中框手柄：以对角为定点缩放手柄（字号随距离等比变化）。
    ResizingText {
        /// 0/2/4/6，对应左上/右上/右下/左下（决定拖动时的方向光标）。
        handle: usize,
        id: u64,
        font0: f32,
        /// 对角（图片坐标），拖拽期间保持不动
        fixed: Pt,
        /// 按下时"手柄到定点"的距离，用于求缩放比
        start_dist: f32,
    },
    /// 拖多选整体旋转手柄。
    RotatingGroup {
        center: Pt,
        handle: Pt,
        start_angle: f32,
        originals: Vec<(u64, Vec<Pt>, f32, Pt)>,
    },
    /// 拖旋转手柄。
    Rotating {
        id: u64,
        center: Pt,
        start_angle: f32,
        start_rotation: f32,
    },
    /// 拖直线/箭头端点手柄。
    ResizingLineEndpoint { id: u64, endpoint: usize },
    /// 拖箭头/直线的中点手柄，弯曲。
    BendingArrow {
        id: u64,
    },
    /// 拖多选包围盒的角手柄，整体缩放选中的标注。
    ResizingGroup {
        handle: usize,
        original: Rect,
        originals: Vec<(u64, Vec<Pt>, f32)>,
    },
    /// 拖区域类标注的角手柄缩放（矩形/椭圆/马赛克/模糊/聚光/图片/放大镜）。
    ResizingShape {
        id: u64,
        /// 0/2/4/6，对应左上/右上/右下/左下。
        handle: usize,
        original: Rect,
    },
    /// 拖画笔/荧光笔的角手柄缩放：按原始点集等比映射到新包围盒。
    ///
    /// 与 `ResizingShape` 分开，是因为后者用 `set_bounds` 直接改两个角点；
    /// 笔迹有几十上百个点，必须保留按下时的原始点集，否则每帧都在上一帧结果上再缩放。
    ResizingStroke {
        id: u64,
        handle: usize,
        original: Rect,
        points: Vec<Pt>,
    },
    Erasing,
}

impl Drag {
    pub fn is_capture_adjustment(&self) -> bool {
        matches!(
            self,
            Self::ResizingSelection { .. }
                | Self::MovingSelection { .. }
                | Self::PanningCanvas { .. }
        )
    }

    /// 这个拖拽正在改写哪些既有标注。
    ///
    /// 命中的这一组会在拖动期间改由矢量叠加绘制、并从预览纹理里排除；
    /// 空表示"没有在改既有标注"（框选、画新标注、橡皮擦等）。
    pub fn live_annotation_ids(&self) -> Vec<u64> {
        match self {
            Self::MovingAnnotations { ids, .. } => ids.clone(),
            Self::MagnifierSource { id }
            | Self::BendingArrow { id }
            | Self::Rotating { id, .. }
            | Self::ResizingText { id, .. }
            | Self::ResizingShape { id, .. }
            | Self::ResizingStroke { id, .. } => vec![*id],
            Self::RotatingGroup { originals, .. } => {
                originals.iter().map(|(id, ..)| *id).collect()
            }
            Self::ResizingGroup { originals, .. } => {
                originals.iter().map(|(id, ..)| *id).collect()
            }
            _ => Vec::new(),
        }
    }

    /// 这一组标注是否仍由当前拖拽持有（手势没断）。
    pub fn holds_live(&self, live: &[u64]) -> bool {
        let ids = self.live_annotation_ids();
        !ids.is_empty() && ids == live
    }
}

#[cfg(test)]
mod tests {
    use super::Drag;
    use padada_core::Pt;

    #[test]
    fn live_ids_follow_the_annotation_being_dragged() {
        let d = Drag::MovingAnnotations {
            ids: vec![3, 7],
            last: Pt::ZERO,
        };
        assert_eq!(d.live_annotation_ids(), vec![3, 7]);
        assert!(d.holds_live(&[3, 7]));
        assert!(!d.holds_live(&[3]));

        let d = Drag::ResizingShape {
            id: 9,
            handle: 2,
            original: padada_core::Rect::new(0.0, 0.0, 10.0, 10.0),
        };
        assert_eq!(d.live_annotation_ids(), vec![9]);
    }

    #[test]
    fn non_document_drags_have_no_live_ids() {
        assert!(Drag::None.live_annotation_ids().is_empty());
        assert!(Drag::Erasing.live_annotation_ids().is_empty());
        assert!(Drag::Marquee {
            start: Pt::ZERO,
            current: Pt::ZERO,
            additive: false,
        }
        .live_annotation_ids()
        .is_empty());
        // 框选态的手柄调整不碰标注。
        assert!(Drag::MovingSelection {
            grab: Pt::ZERO,
            original: padada_core::Rect::new(0.0, 0.0, 1.0, 1.0),
        }
        .live_annotation_ids()
        .is_empty());
    }
}
