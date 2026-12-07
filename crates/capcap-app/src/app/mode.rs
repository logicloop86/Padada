//! 应用状态机的纯类型定义。

use capcap_core::{Pt, Rect};

/// 任何时刻只有一个模式，所有「窗口多大、按 Esc 意味着什么」的问题都由它决定。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Hidden,
    Capture,
    Edit,
    Settings,
}

/// 当前正在进行的指针拖拽。一个字段记录所有拖拽类型，避免到处散落布尔开关。
#[derive(Clone, Debug)]
pub enum Drag {
    None,
    Creating {
        anchor: Pt,
    },
    MovingSelection {
        grab: Pt,
        original: Rect,
    },
    ResizingSelection {
        handle: usize,
        original: Rect,
    },
    /// 按住工具栏「移动选区」手柄拖动整个选区（grab 是冻结帧像素）。
    MovingCapture {
        grab: Pt,
        original: Rect,
    },
    MovingAnnotation {
        id: u64,
        last: Pt,
    },
    Erasing,
}
