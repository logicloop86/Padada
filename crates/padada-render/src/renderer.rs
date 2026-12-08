//! 带脏矩形的整帧渲染器：帧间对比图元签名，只重画变化区域。

use std::collections::HashSet;

use egui::epaint::{ClippedPrimitive, Primitive};
use egui::{Color32, TexturesDelta};

use crate::raster::{self, RenderStats};
use crate::texture::TextureStore;

#[derive(Default, Clone, Copy, Debug)]
pub struct FrameStats {
    pub triangles: usize,
    pub pixels: u64,
    /// 本帧是否整帧重画（尺寸变化、纹理更新、变化区域过大等）。
    pub full: bool,
    /// 脏矩形总面积（像素）。
    pub dirty_area: u64,
}

struct PrimKey {
    hash: u64,
    bbox: [i32; 4],
    tex: u64,
}

/// 跨帧缓存：纹理 + 上一帧像素 + 图元签名。
pub struct Renderer {
    textures: TextureStore,
    pixels: Vec<Color32>,
    size: [u32; 2],
    prev: Vec<PrimKey>,
    force_full: bool,
    /// 这一帧内容变过的纹理；只让用到它的图元变脏，不整帧重画。
    dirty_textures: HashSet<u64>,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    pub fn new() -> Self {
        Self {
            textures: TextureStore::new(),
            pixels: Vec::new(),
            size: [0, 0],
            prev: Vec::new(),
            force_full: true,
            dirty_textures: HashSet::new(),
        }
    }

    /// 应用纹理增量。纹理内容变了，上一帧像素可能失效，下一帧整帧重画。
    pub fn apply_textures(&mut self, delta: &TexturesDelta) {
        if delta.is_empty() {
            return;
        }
        for id in delta.set.keys().chain(delta.free.iter()) {
            self.dirty_textures.insert(texture_hash(*id));
        }
        self.textures.apply(delta);
    }

    pub fn pixels(&self) -> &[Color32] {
        &self.pixels
    }

    pub fn textures(&self) -> &TextureStore {
        &self.textures
    }

    /// 渲染一帧；返回本帧统计。
    pub fn render(
        &mut self,
        primitives: &[ClippedPrimitive],
        size: [u32; 2],
        pixels_per_point: f32,
        clear: Color32,
    ) -> FrameStats {
        if size != self.size || self.pixels.len() != (size[0] * size[1]) as usize {
            self.size = size;
            self.pixels
                .resize((size[0] * size[1]) as usize, Color32::TRANSPARENT);
            self.pixels.fill(clear);
            self.force_full = true;
            self.prev.clear();
        }

        let keys: Vec<PrimKey> = primitives
            .iter()
            .map(|p| key_of(p, pixels_per_point, size))
            .collect();

        let mut full = self.force_full || self.prev.is_empty() || self.prev.len() != keys.len();
        let mut dirty: Vec<[i32; 4]> = Vec::new();
        if !full {
            for (i, key) in keys.iter().enumerate() {
                if self.prev[i].hash != key.hash || self.dirty_textures.contains(&key.tex) {
                    let r = union(self.prev[i].bbox, key.bbox);
                    if r[2] > r[0] && r[3] > r[1] {
                        dirty.push(r);
                    }
                }
            }
            if dirty.is_empty() {
                // 画面没变：不重画，直接复用上一帧。
                return FrameStats {
                    triangles: 0,
                    pixels: 0,
                    full: false,
                    dirty_area: 0,
                };
            }
            let merged = merge_rects(dirty);
            let area: u64 = merged
                .iter()
                .map(|r| ((r[2] - r[0]) as u64) * ((r[3] - r[1]) as u64))
                .sum();
            let screen = (size[0] as u64) * (size[1] as u64);
            if merged.len() > 24 || area * 100 > screen * 45 {
                full = true;
            } else {
                let mut stats = RenderStats::default();
                for r in &merged {
                    raster::render_region(
                        primitives,
                        &self.textures,
                        size,
                        pixels_per_point,
                        clear,
                        *r,
                        &mut self.pixels,
                        &mut stats,
                    );
                }
                self.prev = keys;
                self.force_full = false;
                self.dirty_textures.clear();
                return FrameStats {
                    triangles: stats.triangles,
                    pixels: stats.pixels,
                    full: false,
                    dirty_area: area,
                };
            }
        }

        let stats = raster::render(
            primitives,
            &self.textures,
            size,
            pixels_per_point,
            clear,
            &mut self.pixels,
        );
        self.prev = keys;
        self.force_full = false;
        self.dirty_textures.clear();
        FrameStats {
            triangles: stats.triangles,
            pixels: stats.pixels,
            full,
            dirty_area: (size[0] as u64) * (size[1] as u64),
        }
    }
}

fn key_of(p: &ClippedPrimitive, ppp: f32, size: [u32; 2]) -> PrimKey {
    let mut hash = 0xcbf29ce484222325u64;
    let mut bbox = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    };

    feed(&(clip_hash(p.clip_rect) as u64).to_le_bytes());
    if let Primitive::Mesh(mesh) = &p.primitive {
        feed(&(texture_hash(mesh.texture_id) as u64).to_le_bytes());
        for v in &mesh.vertices {
            feed(&v.pos.x.to_bits().to_le_bytes());
            feed(&v.pos.y.to_bits().to_le_bytes());
            feed(&v.uv.x.to_bits().to_le_bytes());
            feed(&v.uv.y.to_bits().to_le_bytes());
            feed(&v.color.to_array());
            let x = (v.pos.x * ppp).floor() as i32;
            let y = (v.pos.y * ppp).floor() as i32;
            bbox[0] = bbox[0].min(x);
            bbox[1] = bbox[1].min(y);
            bbox[2] = bbox[2].max(x + 1);
            bbox[3] = bbox[3].max(y + 1);
        }
        for i in &mesh.indices {
            feed(&i.to_le_bytes());
        }
    }
    if bbox[0] == i32::MAX {
        bbox = [0, 0, 0, 0];
    }
    let tex = match &p.primitive {
        Primitive::Mesh(mesh) => texture_hash(mesh.texture_id),
        _ => 0,
    };
    bbox[0] = bbox[0].max(0).min(size[0] as i32);
    bbox[1] = bbox[1].max(0).min(size[1] as i32);
    bbox[2] = bbox[2].max(0).min(size[0] as i32);
    bbox[3] = bbox[3].max(0).min(size[1] as i32);
    PrimKey { hash, bbox, tex }
}

fn clip_hash(r: egui::Rect) -> u64 {
    let mut h = 0u64;
    for v in [r.min.x, r.min.y, r.max.x, r.max.y] {
        h = h.rotate_left(13) ^ (v.to_bits() as u64);
    }
    h
}

fn texture_hash(id: egui::TextureId) -> u64 {
    match id {
        egui::TextureId::Managed(n) => n,
        egui::TextureId::User(n) => n | (1 << 63),
    }
}

fn union(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn overlaps(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// 合并相交/相邻的脏矩形（数量很小，O(n²) 足够）。
fn merge_rects(mut rects: Vec<[i32; 4]>) -> Vec<[i32; 4]> {
    // 外扩 1px，避免抗锯齿边缘落在边界上。
    for r in &mut rects {
        r[0] -= 1;
        r[1] -= 1;
        r[2] += 1;
        r[3] += 1;
    }
    let mut merged = true;
    while merged {
        merged = false;
        'outer: for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                if overlaps(rects[i], rects[j]) {
                    rects[i] = union(rects[i], rects[j]);
                    rects.remove(j);
                    merged = true;
                    break 'outer;
                }
            }
        }
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::{Mesh, Vertex};
    use egui::{pos2, vec2, Rect, TextureId};

    fn quad(rect: Rect, color: Color32) -> ClippedPrimitive {
        let mut mesh = Mesh::with_texture(TextureId::Managed(0));
        mesh.vertices = vec![
            Vertex { pos: rect.min, uv: pos2(0.0, 0.0), color },
            Vertex { pos: pos2(rect.max.x, rect.min.y), uv: pos2(0.0, 0.0), color },
            Vertex { pos: rect.max, uv: pos2(0.0, 0.0), color },
            Vertex { pos: pos2(rect.min.x, rect.max.y), uv: pos2(0.0, 0.0), color },
        ];
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        ClippedPrimitive {
            clip_rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0)),
            primitive: Primitive::Mesh(mesh),
        }
    }

    fn scene(inner: Color32) -> Vec<ClippedPrimitive> {
        vec![
            quad(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0)), Color32::from_rgb(20, 20, 20)),
            quad(Rect::from_min_size(pos2(80.0, 30.0), vec2(40.0, 30.0)), inner),
        ]
    }

    #[test]
    fn dirty_render_matches_full_render() {
        let size = [200, 100];
        let mut a = Renderer::new();
        a.render(&scene(Color32::BLUE), size, 1.0, Color32::BLACK);

        let changed = scene(Color32::GREEN);
        let stats = a.render(&changed, size, 1.0, Color32::BLACK);
        assert!(!stats.full, "只改了一个小方块，不应整帧重画");
        assert!(stats.dirty_area < 200 * 100 / 4);

        let mut b = Renderer::new();
        b.render(&changed, size, 1.0, Color32::BLACK);
        assert_eq!(a.pixels(), b.pixels(), "脏矩形结果必须与整帧一致");
    }

    #[test]
    fn identical_frame_is_skipped() {
        let size = [200, 100];
        let mut a = Renderer::new();
        let s = scene(Color32::BLUE);
        a.render(&s, size, 1.0, Color32::BLACK);
        let stats = a.render(&s, size, 1.0, Color32::BLACK);
        assert_eq!(stats.pixels, 0);
        assert!(!stats.full);
    }
}