//! 编辑文档：一张底图 + 一组标注 + 撤销栈。
//!
//! 撤销采用快照式（标注数量是几十级别，快照成本可忽略），换来的是绝对不会出现
//! 「某个操作忘记反做」的诡异 bug。

use image::RgbaImage;

use crate::annotation::{Annotation, AnnotationKind, Tool};
use crate::geometry::{Pt, Rect};

/// 撤销栈上限，防止极端操作吃内存。
const UNDO_LIMIT: usize = 120;

/// 一步撤销所需的完整状态。
///
/// 普通标注操作 image = None（不复制底图）；裁剪/旋转/美化这类整图操作
/// 才把旧图移进快照，撤销时再换回来。这样 99% 的操作仍然很轻。
struct Snapshot {
    image: Option<std::sync::Arc<RgbaImage>>,
    annotations: Vec<Annotation>,
}

pub struct Doc {
    /// 底图（已裁到选区），坐标原点 = 图片左上角。
    pub image: std::sync::Arc<RgbaImage>,
    pub annotations: Vec<Annotation>,
    next_id: u64,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl Doc {
    pub fn new(image: RgbaImage) -> Self {
        Self::from_arc(std::sync::Arc::new(image))
    }

    /// 复制/保存拿到的快照：共享底图像素，标注只克隆列表，不带撤销栈。
    ///
    /// 光栅放到后台线程时用它。界面线程只做引用计数，不克隆整图。
    pub fn snapshot_for_export(&self) -> Self {
        Self {
            image: std::sync::Arc::clone(&self.image),
            annotations: self.annotations.clone(),
            next_id: self.next_id,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// 已有共享底图时用这个：零拷贝。
    pub fn from_arc(image: std::sync::Arc<RgbaImage>) -> Self {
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
        self.image = std::sync::Arc::new(image);
        self.undo.clear();
        self.redo.clear();
    }

    /// 顺时针旋转 90°：底图与标注一起转（文字/序号仍按水平绘制）。
    ///
    /// 连续坐标映射 (x, y) → (H − y, x)（H 为旋转前高），
    /// 正好把 [0,W]×[0,H] 映射到 [0,H]×[0,W]，矩形四角随图走。
    /// 旋转会改变画布宽高，app 层还要同步选区；撤销栈不跨坐标系，
    /// 这里和 replace_image 一样清空。
    pub fn rotate_cw(&mut self) {
        let (_, h) = self.image.dimensions();
        let hf = h as f32;
        let rotated = image::imageops::rotate90(&*self.image);
        // 先记录旧图 + 旧标注，再替换；这样旋转可以撤销/重做。
        self.commit_image(rotated);
        for a in &mut self.annotations {
            for p in &mut a.points {
                let (x, y) = (p.x, p.y);
                p.x = hf - y;
                p.y = x;
            }
            // 放大镜的取样点是画布坐标，必须跟着一起转，否则转完会去采样别处。
            if let Some(s) = &mut a.source {
                let (x, y) = (s.x, s.y);
                s.x = hf - y;
                s.y = x;
            }
        }
    }

    /// 裁剪底图到 rect（图片坐标），标注按新原点平移。
    ///
    /// 返回 false 表示矩形为空/全在画外。整图操作可撤销。
    pub fn crop(&mut self, rect: Rect) -> bool {
        let (w, h) = self.size();
        let x0 = rect.x.floor().clamp(0.0, w as f32) as u32;
        let y0 = rect.y.floor().clamp(0.0, h as f32) as u32;
        let x1 = rect.right().ceil().clamp(0.0, w as f32) as u32;
        let y1 = rect.bottom().ceil().clamp(0.0, h as f32) as u32;
        if x1 <= x0 || y1 <= y0 {
            return false;
        }
        let cropped = image::imageops::crop_imm(&*self.image, x0, y0, x1 - x0, y1 - y0).to_image();
        self.commit_image(cropped);
        for a in &mut self.annotations {
            a.translate(-(x0 as f32), -(y0 as f32));
        }
        true
    }

    /// 美化：加留白、圆角与投影，铺在浅色渐变底上（可撤销）。
    pub fn beautify(&mut self) {
        let beautified = crate::beautify::beautify(&*self.image);
        self.commit_image(beautified);
    }

    /// 编辑态选区重裁：换底图并平移标注，但保留撤销/重做历史
    /// （`replace_image` 会清空栈，只适合旋转这种不跨坐标系的操作）。
    pub fn resize_image(&mut self, new_image: RgbaImage, dx: f32, dy: f32) {
        self.commit_image(new_image);
        for a in &mut self.annotations {
            a.translate(dx, dy);
        }
    }

    /// 把旧图移进撤销栈、换上新图（唯一入口）。
    fn commit_image(&mut self, new_image: RgbaImage) {
        let old = std::mem::replace(&mut self.image, std::sync::Arc::new(new_image));
        self.undo.push(Snapshot {
            image: Some(old),
            annotations: self.annotations.clone(),
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn bounds(&self) -> Rect {
        let (w, h) = self.size();
        Rect::new(0.0, 0.0, w as f32, h as f32)
    }

    /// 修改标注前调用，记录快照。
    pub fn snapshot(&mut self) {
        self.undo.push(Snapshot {
            image: None,
            annotations: self.annotations.clone(),
        });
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
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        let current = self.take_state(prev.image.is_some());
        self.restore(prev);
        self.redo.push(current);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = self.take_state(next.image.is_some());
        self.restore(next);
        self.undo.push(current);
        true
    }

    /// 取出当前完整状态（用于压入另一侧撤销栈）。
    ///
    /// 只有当对侧快照里带图时才搬走当前底图，否则保持原位——
    /// 普通标注撤销不应复制/搬动那张几 MB 的底图。
    fn take_state(&mut self, include_image: bool) -> Snapshot {
        let image = if include_image {
            Some(std::mem::replace(&mut self.image, std::sync::Arc::new(RgbaImage::new(1, 1))))
        } else {
            None
        };
        Snapshot {
            image,
            annotations: std::mem::take(&mut self.annotations),
        }
    }

    fn restore(&mut self, snap: Snapshot) {
        self.annotations = snap.annotations;
        if let Some(img) = snap.image {
            self.image = img;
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
            Tool::Magnifier => AnnotationKind::Magnifier,
            Tool::Text => AnnotationKind::Text(String::new()),
            Tool::Number => {
                let n = self.next_number();
                AnnotationKind::Number(n)
            }
            Tool::Select | Tool::Eraser | Tool::Crop | Tool::Emoji => return None,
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

    /// 插入一条已有标注（复制/粘贴用），分配新 id。
    pub fn insert_annotation(&mut self, mut a: Annotation) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        a.id = id;
        self.annotations.push(a);
        id
    }

    /// 插入一张图片标注（矩形范围 + 像素数据），返回 id。
    pub fn add_image(&mut self, image: std::sync::Arc<image::RgbaImage>, rect: Rect) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let mut a = Annotation::new(
            id,
            AnnotationKind::Image,
            vec![
                Pt::new(rect.x, rect.y),
                Pt::new(rect.right(), rect.bottom()),
            ],
        );
        a.image = Some(image);
        self.annotations.push(a);
        id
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

    /// 把标注上移一层（靠近最后绘制的一层）。返回是否发生变化。
    pub fn raise_annotation(&mut self, id: u64) -> bool {
        let Some(i) = self.annotations.iter().position(|a| a.id == id) else {
            return false;
        };
        if i + 1 >= self.annotations.len() {
            return false;
        }
        self.annotations.swap(i, i + 1);
        true
    }

    /// 把标注下移一层。返回是否发生变化。
    pub fn lower_annotation(&mut self, id: u64) -> bool {
        let Some(i) = self.annotations.iter().position(|a| a.id == id) else {
            return false;
        };
        if i == 0 {
            return false;
        }
        self.annotations.swap(i, i - 1);
        true
    }

    /// 自上向下命中测试，返回最上层标注 id。
    pub fn hit_test(&self, p: Pt, tolerance: f32) -> Option<u64> {
        self.annotations
            .iter()
            .rev()
            .find(|a| a.hit_test(p, tolerance))
            .map(|a| a.id)
    }

    /// 只命中文字标注：文字工具点在已有文字上应「选中/编辑」，而不是再叠一条。
    pub fn hit_test_text(&self, p: Pt, tolerance: f32) -> Option<u64> {
        self.annotations
            .iter()
            .rev()
            .find(|a| matches!(a.kind, AnnotationKind::Text(_)) && a.hit_test(p, tolerance))
            .map(|a| a.id)
    }

    /// 删除序号标注后必须重排，否则序号会出现断档（padada 也专门修过这个问题）。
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
#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;

    #[test]
    fn export_snapshot_shares_pixels_and_drops_undo() {
        let doc = Doc::new(RgbaImage::new(4, 4));
        let snap = doc.snapshot_for_export();
        assert!(std::sync::Arc::ptr_eq(&doc.image, &snap.image));
        assert!(snap.annotations.is_empty());
    }

    /// 文字工具点已有文字时应「选中文字」；点在别的标注上不能被当成文字。
    #[test]
    fn text_hit_ignores_non_text_annotations() {
        let mut doc = Doc::new(RgbaImage::new(100, 100));
        let rect_id = doc
            .create(
                Tool::Rect,
                vec![Pt::new(0.0, 0.0), Pt::new(50.0, 50.0)],
                [255, 0, 0, 255],
                2.0,
                20.0,
            )
            .unwrap();
        let text_id = doc
            .create(
                Tool::Text,
                vec![Pt::new(10.0, 10.0)],
                [255, 0, 0, 255],
                2.0,
                20.0,
            )
            .unwrap();

        let on_text = Pt::new(15.0, 15.0);
        assert_eq!(doc.hit_test(on_text, 2.0), Some(text_id));
        assert_eq!(doc.hit_test_text(on_text, 2.0), Some(text_id));

        // 文字包围盒之外、矩形之内：普通命中是矩形，文字命中必须为空。
        let on_rect = Pt::new(40.0, 40.0);
        assert_eq!(doc.hit_test(on_rect, 2.0), Some(rect_id));
        assert_eq!(doc.hit_test_text(on_rect, 2.0), None);
    }

    #[test]
    fn magnifier_draws_ring_and_keeps_center() {
        let mut doc = Doc::new(image::RgbaImage::from_pixel(60, 60, image::Rgba([0, 0, 0, 255])));
        doc.snapshot();
        let mut a = Annotation::new(
            1,
            AnnotationKind::Magnifier,
            vec![Pt::new(15.0, 15.0), Pt::new(45.0, 45.0)],
        );
        a.color = [255, 0, 0, 255];
        a.width = 3.0;
        doc.annotations.push(a);

        let out = crate::export::render(&doc);
        // 镜片中轴（源图黑）仍是黑的。
        let c = out.get_pixel(30, 30);
        assert!(c[0] < 30, "中心不该被描边涂红: {:?}", c);
        // 镜片左边缘应被描边染红。
        let ring = out.get_pixel(16, 30);
        assert!(ring[0] > 100, "外圈应可见: {:?}", ring);
    }

    /// 旋转画布时放大镜的取样点必须一起转（它是画布坐标，不转就会去采样别处）。
    #[test]
    fn rotate_cw_moves_magnifier_source() {
        let mut doc = Doc::new(image::RgbaImage::new(40, 20));
        let mut a = Annotation::new(
            1,
            AnnotationKind::Magnifier,
            vec![Pt::new(0.0, 0.0), Pt::new(10.0, 10.0)],
        );
        a.source = Some(Pt::new(10.0, 5.0));
        doc.annotations.push(a);
        doc.rotate_cw();
        // (x, y) → (H − y, x)，H = 旋转前高度 20。
        assert_eq!(doc.annotations[0].source, Some(Pt::new(15.0, 10.0)));
    }

    #[test]
    fn inserted_annotation_gets_a_new_id() {
        let mut doc = Doc::new(image::RgbaImage::new(10, 10));
        let a = Annotation::new(
            99,
            AnnotationKind::Rect,
            vec![Pt::new(1.0, 1.0), Pt::new(4.0, 4.0)],
        );
        let id = doc.insert_annotation(a);
        assert_ne!(id, 99);
        assert_eq!(doc.get(id).unwrap().kind, AnnotationKind::Rect);
    }

    #[test]
    fn image_annotation_is_rendered_and_undoable() {
        let mut doc = Doc::new(image::RgbaImage::from_pixel(80, 60, image::Rgba([0, 0, 0, 255])));
        doc.snapshot();
        let src = std::sync::Arc::new(image::RgbaImage::from_pixel(
            10,
            10,
            image::Rgba([255, 0, 0, 255]),
        ));
        doc.add_image(src, Rect::new(20.0, 15.0, 10.0, 10.0));

        let out = crate::export::render(&doc);
        let p = out.get_pixel(25, 20);
        assert!(p[0] > 200 && p[1] < 40, "插入图片应被烘焙: {:?}", p);

        assert!(doc.undo());
        let out = crate::export::render(&doc);
        let p = out.get_pixel(25, 20);
        assert!(p[0] < 40, "撤销后应恢复黑底: {:?}", p);
    }

    #[test]
    fn crop_is_undoable_and_restores_annotation_origin() {
        let img = image::RgbaImage::from_pixel(20, 10, image::Rgba([5, 6, 7, 255]));
        let mut doc = Doc::new(img);
        let mut a = Annotation::new(
            1,
            AnnotationKind::Rect,
            vec![Pt::new(8.0, 3.0), Pt::new(12.0, 6.0)],
        );
        a.width = 1.0;
        doc.annotations.push(a);

        assert!(doc.crop(Rect::new(5.0, 2.0, 10.0, 6.0)));
        assert_eq!(doc.size(), (10, 6));
        assert!((doc.annotations[0].points[0].x - 3.0).abs() < 1e-4);
        assert!((doc.annotations[0].points[0].y - 1.0).abs() < 1e-4);

        assert!(doc.undo());
        assert_eq!(doc.size(), (20, 10), "撤销裁剪要恢复原图尺寸");
        assert!((doc.annotations[0].points[0].x - 8.0).abs() < 1e-4);

        assert!(doc.redo());
        assert_eq!(doc.size(), (10, 6), "重做裁剪要再次应用");
    }

     #[test]
    fn layer_order_can_be_raised_and_lowered() {
        let img = image::RgbaImage::from_pixel(10, 10, image::Rgba([0, 0, 0, 255]));
        let mut doc = Doc::new(img);
        doc.annotations.push(Annotation::new(1, AnnotationKind::Rect, vec![]));
        doc.annotations.push(Annotation::new(2, AnnotationKind::Rect, vec![]));
        assert!(doc.raise_annotation(1));
        assert_eq!(doc.annotations.iter().map(|a| a.id).collect::<Vec<_>>(), vec![2, 1]);
        assert!(doc.lower_annotation(1));
        assert_eq!(doc.annotations.iter().map(|a| a.id).collect::<Vec<_>>(), vec![1, 2]);
        assert!(!doc.lower_annotation(1));
        assert!(!doc.raise_annotation(2));
    }

    #[test]
    fn rotate_is_undoable_and_redoable() {
        let img = image::RgbaImage::from_pixel(4, 2, image::Rgba([1, 2, 3, 255]));
        let mut doc = Doc::new(img);
        doc.rotate_cw();
        assert_eq!(doc.size(), (2, 4));
        assert!(doc.undo());
        assert_eq!(doc.size(), (4, 2));
        assert!(doc.redo());
        assert_eq!(doc.size(), (2, 4));
    }

    #[test]
    fn rotate_cw_swaps_size_and_moves_points() {
        let img = image::RgbaImage::from_pixel(4, 2, image::Rgba([10, 20, 30, 255]));
        let mut doc = Doc::new(img);
        let mut a = Annotation::new(
            1,
            AnnotationKind::Rect,
            vec![Pt::new(1.0, 0.5), Pt::new(3.0, 1.5)],
        );
        a.width = 2.0;
        doc.annotations.push(a);

        doc.rotate_cw();

        assert_eq!(doc.size(), (2, 4), "宽高应互换");
        let a = &doc.annotations[0];
        // (x, y) → (H − y, x)，H = 2。
        assert!((a.points[0].x - 1.5).abs() < 1e-4);
        assert!((a.points[0].y - 1.0).abs() < 1e-4);
        assert!((a.points[1].x - 0.5).abs() < 1e-4);
        assert!((a.points[1].y - 3.0).abs() < 1e-4);
    }

    #[test]
    fn resize_image_keeps_undo_history_and_restores_before_crop() {
        let mut doc = Doc::new(RgbaImage::new(10, 8));
        doc.create(
            Tool::Rect,
            vec![Pt::new(2.0, 3.0), Pt::new(6.0, 7.0)],
            [255, 0, 0, 255],
            2.0,
            20.0,
        )
        .unwrap();
        doc.snapshot(); // 模拟之前已有编辑历史
        doc.resize_image(RgbaImage::new(5, 4), -2.0, -1.0);
        assert_eq!(doc.size(), (5, 4));
        assert_eq!(doc.annotations[0].points[0], Pt::new(0.0, 2.0));
        assert!(doc.can_undo());
        assert!(doc.undo());
        assert_eq!(doc.size(), (10, 8));
        assert_eq!(doc.annotations[0].points[0], Pt::new(2.0, 3.0));
        assert!(doc.redo());
        assert_eq!(doc.size(), (5, 4));
    }
}
