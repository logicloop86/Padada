//! 将 tiny-skia 的描边轮廓转换成 egui 网格。非零环绕填充让折返
//! 或交叉处的墨迹只覆盖一次，半透明笔迹也能保持相同的透明度。

use egui::epaint::Vertex;
use egui::{pos2, Color32, Mesh, Painter, Pos2, Shape};
use lyon_tessellation::{
    math::point, path::Path, BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex,
    VertexBuffers,
};
use padada_core::{
    export::{stroke_outline, LineJoin, PathSegment},
    Pt,
};

/// 开放折线使用圆头和圆角连接。
pub fn paint_polyline(
    painter: &Painter,
    points: &[Pos2],
    closed: bool,
    width: f32,
    color: Color32,
) {
    paint_mesh(painter, stroke_mesh(points, closed, width, color));
}

/// 闭合矩形轮廓保持尖角。
pub fn paint_outline(painter: &Painter, points: &[Pos2], width: f32, color: Color32) {
    paint_mesh(painter, stroke_mesh_with(points, true, width, color, LineJoin::Miter));
}

fn paint_mesh(painter: &Painter, mesh: Mesh) {
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

fn stroke_mesh(points: &[Pos2], closed: bool, width: f32, color: Color32) -> Mesh {
    stroke_mesh_with(points, closed, width, color, LineJoin::Round)
}

fn stroke_mesh_with(
    points: &[Pos2],
    closed: bool,
    width: f32,
    color: Color32,
    join: LineJoin,
) -> Mesh {
    let points: Vec<_> = points
        .iter()
        .map(|p| Pt::new(p.x, p.y))
        .collect();
    let Some(outline) = stroke_outline(&points, closed, width, join) else {
        return Mesh::default();
    };

    let mut path = Path::builder();
    for segment in outline.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                path.begin(point(p.x, p.y));
            }
            PathSegment::LineTo(p) => {
                path.line_to(point(p.x, p.y));
            }
            PathSegment::QuadTo(c, p) => {
                path.quadratic_bezier_to(point(c.x, c.y), point(p.x, p.y));
            }
            PathSegment::CubicTo(c1, c2, p) => {
                path.cubic_bezier_to(point(c1.x, c1.y), point(c2.x, c2.y), point(p.x, p.y));
            }
            PathSegment::Close => path.close(),
        }
    }

    let mut mesh = VertexBuffers::<Vertex, u32>::new();
    let result = FillTessellator::new().tessellate_path(
        &path.build(),
        &FillOptions::tolerance(0.1).with_fill_rule(FillRule::NonZero),
        &mut BuffersBuilder::new(&mut mesh, |v: FillVertex<'_>| {
            let p = v.position();
            Vertex {
                pos: pos2(p.x, p.y),
                uv: egui::epaint::WHITE_UV,
                color,
            }
        }),
    );
    if result.is_err() {
        return Mesh::default();
    }

    Mesh {
        vertices: mesh.vertices,
        indices: mesh.indices,
        ..Mesh::default()
    }
}

#[cfg(test)]
mod tests;
