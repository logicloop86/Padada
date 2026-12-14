//! 多选、微调、图片插入与拖拽起点（旋转 / 手柄 / 文字缩放）。

use padada_core::{Annotation, AnnotationKind, Pt, Rect, Tool};
use padada_ui::map::ImageMap;

use super::cursor;
use crate::app::{App, Drag};

/// 画笔/荧光笔是"点集"类标注：缩放要映射每个点，不能只改包围盒。
pub(super) fn is_stroke(a: &Annotation) -> bool {
    matches!(a.kind, AnnotationKind::Pen | AnnotationKind::Highlighter)
}

/// 取用于缩放的按下时点集。
///
/// 旋转过的笔迹先把点转到画布坐标：镜像轴始终与屏幕一致，缩放后再把
/// `rotation` 归零（旋转已经烘进点集）。其余标注的点集本来就是画布坐标。
pub(super) fn resize_points(a: &Annotation) -> Vec<Pt> {
    if is_stroke(a) {
        a.points.iter().copied().map(a.point_rotator()).collect()
    } else {
        a.points.clone()
    }
}

impl App {
    /// 微调选中的标注。每次按键记一步撤销，长按连发也能逐步回退。
    pub(super) fn nudge_selected(&mut self, dx: f32, dy: f32) {
        let ids: Vec<u64> = if self.multi.is_empty() {
            self.selected.into_iter().collect()
        } else {
            self.multi.iter().copied().collect()
        };
        if ids.is_empty() {
            return;
        }
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        doc.snapshot();
        let mut changed = false;
        for id in ids {
            if let Some(a) = doc.get_mut(id) {
                // 方向键微移与鼠标拖动同语义（放大镜钉住取样点）。
                a.move_by(dx, dy);
                changed = true;
            }
        }
        if changed {
            self.preview_dirty = true;
        }
    }

    /// 把一张图片按等比缩进文档中心，作为可编辑的图片标注插入。
    pub(in crate::app) fn insert_image_annotation(&mut self, img: image::RgbaImage) {
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        let (dw, dh) = doc.size();
        let (iw, ih) = (img.width().max(1) as f32, img.height().max(1) as f32);
        // 最多占画布一半，避免一插入就把整张截图盖住。
        let scale = ((dw as f32 * 0.5) / iw)
            .min((dh as f32 * 0.5) / ih)
            .min(1.0);
        let w = (iw * scale).max(1.0);
        let h = (ih * scale).max(1.0);
        let rect = Rect::new((dw as f32 - w) / 2.0, (dh as f32 - h) / 2.0, w, h);
        doc.snapshot();
        let id = doc.add_image(std::sync::Arc::new(img), rect);
        self.selected = Some(id);
        self.multi.clear();
        self.multi.insert(id);
        self.drag = Drag::None;
        self.active_id = None;
        self.tool = Tool::Select;
        self.hand_tool = false;
        self.preview_dirty = true;
    }

    /// 让多选集合与文档/primary 保持一致。
    ///
    /// 直接改 selected 的旧代码不需要逐个维护 multi：下一帧这里会自动
    /// 把 multi 收敛成 primary 单值，只有 Shift 点击明确加进来的 id 会保留。
    pub(super) fn sync_multi(&mut self) {
        {
            let Some(doc) = self.doc.as_ref() else {
                self.selected = None;
                self.multi.clear();
                return;
            };
            self.multi.retain(|id| doc.get(*id).is_some());
            if let Some(id) = self.selected {
                if doc.get(id).is_none() {
                    self.selected = None;
                }
            }
        }
        match self.selected {
            Some(id) => {
                if !self.multi.contains(&id) {
                    self.multi.clear();
                    self.multi.insert(id);
                }
            }
            None => {
                self.selected = self.multi.iter().next().copied();
                if self.selected.is_none() {
                    self.multi.clear();
                }
            }
        }
    }
    /// 选中的文字标注：指针落在选中框四角手柄上（7 屏幕点内）时，
    /// 返回 (id, 当前字号, 对角定点, 按下时两角距离)，用于开始缩放拖拽。
    pub(super) fn multi_bounds(&self, doc: &padada_core::Doc) -> Option<Rect> {
        selection_bounds(doc, &self.multi)
    }

    /// 截图绿框此刻是否可被微调（拖手柄缩放 / 拖边沿移动）。
    /// 唯一口径：没有选中标注、没有多选、没有文字输入框、不在手形模式。
    /// 绘制手柄（`frame_editable`）与边沿光标都从这里取值，避免两处各判一遍。
    pub(super) fn frame_adjustable(&self) -> bool {
        self.selected.is_none()
            && self.multi.is_empty()
            && self.text_editor.is_none()
            && !self.hand_tool
    }

    pub(super) fn group_rotation_start(
        &self,
        map: &ImageMap,
        screen: egui::Pos2,
    ) -> Option<(Pt, Pt, f32, Vec<(u64, Vec<Pt>, f32, Pt)>)> {
        let doc = self.doc.as_ref()?;
        let b = self.multi_bounds(doc)?;
        let center = b.center();
        let handle = Pt::new(center.x, b.y - 28.0 / map.scale);
        if map.to_screen(handle).distance(screen) > 9.0 {
            return None;
        }
        let c = map.to_screen(center);
        let start_angle = (screen.y - c.y).atan2(screen.x - c.x);
        let originals = self
            .multi
            .iter()
            .filter_map(|id| {
                doc.get(*id).map(|a| {
                    (
                        *id,
                        a.points.clone(),
                        a.rotation,
                        a.base_bounds().center(),
                    )
                })
            })
            .collect();
        Some((center, handle, start_angle, originals))
    }

    pub(super) fn rotation_start(
        &self,
        map: &ImageMap,
        screen: egui::Pos2,
    ) -> Option<(u64, Pt, f32, f32)> {
        let id = self.selected?;
        let a = self.doc.as_ref()?.get(id)?;
        let handle = a.rotation_handle(28.0 / map.scale)?;
        if map.to_screen(handle).distance(screen) > 9.0 {
            return None;
        }
        let center = a.rotation_center();
        let c = map.to_screen(center);
        let start_angle = (screen.y - c.y).atan2(screen.x - c.x);
        Some((id, center, start_angle, a.rotation))
    }

    pub(super) fn bend_start(&self, map: &ImageMap, screen: egui::Pos2) -> Option<u64> {
        let id = self.selected?;
        let a = self.doc.as_ref()?.get(id)?;
        if !matches!(a.kind, AnnotationKind::Line | AnnotationKind::Arrow) {
            return None;
        }
        let h = a.curve_handle()?;
        if h.distance(map.to_image(screen)) <= 8.0 {
            Some(id)
        } else {
            None
        }
    }

    pub(super) fn group_resize_start(
        &self,
        map: &ImageMap,
        screen: egui::Pos2,
    ) -> Option<(usize, Rect, Vec<(u64, Vec<Pt>, f32)>)> {
        let doc = self.doc.as_ref()?;
        // 用**原始点集**包围盒做缩放基准：`bounds()` 含描边/旋转 padding，
        // 拿它当坐标系去映射未加 padding 的点，会按比例放大偏移（多选缩放漂移）。
        let mut min = Pt::new(f32::INFINITY, f32::INFINITY);
        let mut max = Pt::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        for id in &self.multi {
            if let Some(a) = doc.get(*id) {
                // 与 `ResizingGroup` 映射用的点集同源：旋转笔迹取画布坐标，
                // 否则包围盒与点集不在一个坐标系，缩放会漂。
                for p in resize_points(a) {
                    min.x = min.x.min(p.x);
                    min.y = min.y.min(p.y);
                    max.x = max.x.max(p.x);
                    max.y = max.y.max(p.y);
                }
            }
        }
        if !min.x.is_finite() || !max.x.is_finite() {
            return None;
        }
        let bounds = Rect::from_points(min, max);
        if bounds.w < 2.0 || bounds.h < 2.0 {
            return None;
        }
        let idx = cursor::corner(bounds, map, screen)?;
        let originals = self
            .multi
            .iter()
            .filter_map(|id| {
                doc.get(*id)
                    .map(|a| (*id, resize_points(a), a.font_size))
            })
            .collect();
        Some(([0, 2, 4, 6][idx], bounds, originals))
    }

    pub(super) fn shape_resize_start(&self, map: &ImageMap, screen: egui::Pos2) -> Option<(u64, usize, Rect)> {
        let id = self.selected?;
        let doc = self.doc.as_ref()?;
        let a = doc.get(id)?;
        if !a.kind.is_area() {
            return None;
        }
        let bounds = a.bounds();
        let idx = cursor::corner(bounds, map, screen)?;
        // 4 个角对应 resize_by_handle 的 0/2/4/6。
        Some((id, [0, 2, 4, 6][idx], bounds))
    }

    /// 画笔/荧光笔的角手柄：返回 (id, 手柄号, 按下时包围盒, 按下时点集)。
    ///
    /// 点集必须在按下时拷贝一份：缩放公式以它为基准，若每帧拿“上一帧结果”再缩放，
    /// 会指数级放大（手指还没动完，笔迹已经飞出画布）。
    pub(super) fn stroke_resize_start(
        &self,
        map: &ImageMap,
        screen: egui::Pos2,
    ) -> Option<(u64, usize, Rect, Vec<Pt>)> {
        let id = self.selected?;
        let a = self.doc.as_ref()?.get(id)?;
        if !is_stroke(a) {
            return None;
        }
        let bounds = a.bounds();
        let idx = cursor::corner(bounds, map, screen)?;
        // 笔迹缩放要把点转到画布坐标（笔刷翻转分支）；命中/光标仍走统一 corner。
        Some((id, [0, 2, 4, 6][idx], bounds, resize_points(a)))
    }

    pub(super) fn text_resize_start(
        &self,
        map: &ImageMap,
        screen: egui::Pos2,
    ) -> Option<(u64, f32, Pt, f32, usize)> {
        let id = self.selected?;
        let a = self.doc.as_ref()?.get(id)?;
        if !matches!(a.kind, AnnotationKind::Text(_)) {
            return None;
        }
        let b = a.bounds();
        if b.w < 1.0 || b.h < 1.0 {
            return None;
        }
        // 手柄几何与 `paint_selection_box` 共用同一实现，画在哪就能按在哪。
        let idx = cursor::corner(b, map, screen)?;
        let corners = [
            Pt::new(b.x, b.y),
            Pt::new(b.right(), b.y),
            Pt::new(b.right(), b.bottom()),
            Pt::new(b.x, b.bottom()),
        ];
        let fixed = corners[(idx + 2) % 4];
        let start_dist = corners[idx].distance(fixed).max(1.0);
        // 4 个角对应 resize_by_handle 的 0/2/4/6，拖动时用它选方向光标。
        Some((id, a.font_size, fixed, start_dist, idx * 2))
    }
}

/// 一组标注的并集包围盒。
///
/// 选中框的绘制与「按住框内任意一点 = 拖动」必须共用同一份几何，
/// 否则画出来的框和能拖动的区域又会各算一遍（画笔这类细线尤其明显）。
pub(crate) fn selection_bounds<'a>(
    doc: &padada_core::Doc,
    ids: impl IntoIterator<Item = &'a u64>,
) -> Option<Rect> {
    let mut min = Pt::new(f32::INFINITY, f32::INFINITY);
    let mut max = Pt::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
    let mut any = false;
    for id in ids {
        if let Some(a) = doc.get(*id) {
            let b = a.bounds();
            min.x = min.x.min(b.x);
            min.y = min.y.min(b.y);
            max.x = max.x.max(b.right());
            max.y = max.y.max(b.bottom());
            any = true;
        }
    }
    any.then(|| Rect::from_points(min, max))
}

pub(super) fn select_for_drag(
    members: &mut std::collections::BTreeSet<u64>,
    selected: &mut Option<u64>,
    hit: u64,
    additive: bool,
) {
    if members.is_empty() {
        members.extend(*selected);
    }
    if additive && members.remove(&hit) {
        if *selected == Some(hit) {
            *selected = members.first().copied();
        }
        return;
    }
    if !additive && !members.contains(&hit) {
        members.clear();
    }
    members.insert(hit);
    *selected = Some(hit);
}
