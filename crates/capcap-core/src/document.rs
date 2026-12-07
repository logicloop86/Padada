//! 编辑文档：一张底图 + 一组标注 + 撤销栈。
//!
//! 撤销采用快照式（标注数量是几十级别，快照成本可忽略），换来的是绝对不会出现
//! 「某个操作忘记反做」的诡异 bug。

use image::RgbaImage;

use crate::annotation::{Annotation, AnnotationKind, Tool};
use crate::geometry::{Pt, Rect};

/// 撤销栈上限，防止极端操作吃内存。
const UNDO_LIMIT: usize = 120;

pub struct Doc {
    /// 底图（已裁到选区），坐标原点 = 图片左上角。
    pub image: RgbaImage,
    pub annotations: Vec<Annotation>,
    next_id: u64,
    undo: Vec<Vec<Annotation>>,
    redo: Vec<Vec<Annotation>>,
}

impl Doc {
    pub fn new(image: RgbaImage) -> Self {
        Self {
            image,
            annotations: Vec::new(),
            next_id: 1,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.image.dimensions()
    }

    /// 换底图（浮动编辑里改选区时用）：标注坐标由调用方平移。
    /// 撤销栈存的是旧坐标空间里的标注，换图后直接清空，避免撤销把标注拉回错位。
    pub fn replace_image(&mut self, image: RgbaImage) {
        self.image = image;
        self.undo.clear();
        self.redo.clear();
    }

    pub fn bounds(&self) -> Rect {
        let (w, h) = self.size();
        Rect::new(0.0, 0.0, w as f32, h as f32)
    }

    /// 修改标注前调用，记录快照。
    pub fn snapshot(&mut self) {
        self.undo.push(self.annotations.clone());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo.pop() {
            let current = std::mem::replace(&mut self.annotations, prev);
            self.redo.push(current);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.annotations.clone());
            self.annotations = next;
            true
        } else {
            false
        }
    }

    /// 新建一条标注并按工具默认样式填充，返回 id。
    pub fn create(&mut self, tool: Tool, points: Vec<Pt>, color: [u8; 4], width: f32, font_size: f32) -> Option<u64> {
        let kind = match tool {
            Tool::Rect => AnnotationKind::Rect,
            Tool::Ellipse => AnnotationKind::Ellipse,
            Tool::Arrow => AnnotationKind::Arrow,
            Tool::Line => AnnotationKind::Line,
            Tool::Pen => AnnotationKind::Pen,
            Tool::Highlighter => AnnotationKind::Highlighter,
            Tool::Mosaic => AnnotationKind::Mosaic,
            Tool::Blur => AnnotationKind::Blur,
            Tool::Spotlight => AnnotationKind::Spotlight,
            Tool::Text => AnnotationKind::Text(String::new()),
            Tool::Number => {
                let n = self.next_number();
                AnnotationKind::Number(n)
            }
            Tool::Select | Tool::Eraser => return None,
        };
        let id = self.next_id;
        self.next_id += 1;
        let mut a = Annotation::new(id, kind, points).with_style(color, width, font_size);
        if tool.is_mosaic_family() {
            a.block = 10.0;
        }
        self.annotations.push(a);
        Some(id)
    }

    fn next_number(&self) -> u32 {
        self.annotations
            .iter()
            .filter_map(|a| match a.kind {
                AnnotationKind::Number(n) => Some(n),
                _ => None,
            })
            .max()
            .unwrap_or(0)
            + 1
    }

    pub fn get(&self, id: u64) -> Option<&Annotation> {
        self.annotations.iter().find(|a| a.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Annotation> {
        self.annotations.iter_mut().find(|a| a.id == id)
    }

    pub fn remove(&mut self, id: u64) {
        self.annotations.retain(|a| a.id != id);
        self.renumber();
    }

    /// 自上向下命中测试，返回最上层标注 id。
    pub fn hit_test(&self, p: Pt, tolerance: f32) -> Option<u64> {
        self.annotations
            .iter()
            .rev()
            .find(|a| a.hit_test(p, tolerance))
            .map(|a| a.id)
    }

    /// 删除序号标注后必须重排，否则序号会出现断档（capcap 也专门修过这个问题）。
    pub fn renumber(&mut self) {
        let mut n = 0;
        for a in &mut self.annotations {
            if let AnnotationKind::Number(_) = a.kind {
                n += 1;
                a.kind = AnnotationKind::Number(n);
            }
        }
    }

    pub fn clear(&mut self) {
        self.snapshot();
        self.annotations.clear();
    }
}

/// 从整屏冻结帧里裁出选区，作为编辑底图。
pub fn crop_to_doc(full: &RgbaImage, origin: Pt, selection: Rect) -> Option<Doc> {
    let x = (selection.x - origin.x).round() as i64;
    let y = (selection.y - origin.y).round() as i64;
    let w = selection.w.round() as u32;
    let h = selection.h.round() as u32;
    if w == 0 || h == 0 {
        return None;
    }
    let (fw, fh) = full.dimensions();
    let x0 = x.clamp(0, fw as i64) as u32;
    let y0 = y.clamp(0, fh as i64) as u32;
    let x1 = (x + w as i64).clamp(0, fw as i64) as u32;
    let y1 = (y + h as i64).clamp(0, fh as i64) as u32;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let sub = image::imageops::crop_imm(full, x0, y0, x1 - x0, y1 - y0).to_image();
    Some(Doc::new(sub))
}