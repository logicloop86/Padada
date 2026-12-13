//! 带脏矩形的整帧渲染器：帧间对比图元签名，只重画变化区域。

use std::collections::HashSet;

use egui::epaint::{ClippedPrimitive, Primitive};
use egui::{Color32, TexturesDelta};

use crate::damage::{merge_cover, mesh_cover};
use crate::raster::{self, RenderStats};
use crate::texture::TextureStore;

#[derive(Default, Clone, Debug)]
pub struct FrameStats {
    pub triangles: usize,
    pub pixels: u64,
    /// 本帧是否整帧重画（尺寸变化、纹理更新、变化区域过大等）。
    pub full: bool,
    /// 脏矩形总面积（像素）。
    pub dirty_area: u64,
    /// 部分重画时要拷到窗口上的矩形。整帧重画时为空，调用方拷整块缓冲。
    pub damage: Vec<[i32; 4]>,
}

struct PrimKey {
    hash: u64,
    /// 上一帧这个图元实际盖住的矩形。描边是几条细带，不是整块外接框。
    cover: Vec<[i32; 4]>,
    tex: u64,
}

/// 跨帧缓存：纹理 + 上一帧像素 + 图元签名。
pub struct Renderer {
    pixels: Vec<u32>,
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
            pixels: Vec::new(),
            size: [0, 0],
            prev: Vec::new(),
            force_full: true,
            dirty_textures: HashSet::new(),
        }
    }

    /// 标记这些纹理变过：只让用到它们的图元变脏，不整帧重画。
    pub fn mark_textures_dirty(&mut self, delta: &TexturesDelta) {
        for id in delta.set.keys().chain(delta.free.iter()) {
            self.dirty_textures.insert(texture_hash(*id));
        }
    }

    /// The previous CPU frame cannot be reused after GPU presentation.
    pub fn invalidate_frame(&mut self) {
        self.force_full = true;
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// 渲染一帧到自己的缓冲；返回本帧统计。
    ///
    /// 测试与工具用这个入口；shell 走 render_into，把像素直接画进窗口缓冲。
    pub fn render(
        &mut self,
        textures: &TextureStore,
        primitives: &[ClippedPrimitive],
        size: [u32; 2],
        pixels_per_point: f32,
        clear: Color32,
    ) -> FrameStats {
        let need = (size[0] * size[1]) as usize;
        if self.pixels.len() != need {
            self.pixels.resize(need, 0);
            self.force_full = true;
            self.prev.clear();
        }
        // 借用冲突：先把缓冲拿出来，渲染完再放回去。
        let mut pixels = std::mem::take(&mut self.pixels);
        let stats = self.render_into(
            &mut pixels,
            true,
            textures,
            primitives,
            size,
            pixels_per_point,
            clear,
        );
        self.pixels = pixels;
        stats
    }

    /// 渲染一帧到**外部缓冲**（shell 直接给 softbuffer 的缓冲），省掉自己的 24MB 和一次整块拷贝。
    ///
    /// reuse=false 表示外部缓冲里没有上一帧的有效内容（首帧 / 刚 resize），必须整帧重画。
    pub fn render_into(
        &mut self,
        out: &mut [u32],
        reuse: bool,
        textures: &TextureStore,
        primitives: &[ClippedPrimitive],
        size: [u32; 2],
        pixels_per_point: f32,
        clear: Color32,
    ) -> FrameStats {
        if size != self.size || out.len() != (size[0] * size[1]) as usize || !reuse {
            self.size = size;
            self.force_full = true;
            self.prev.clear();
        }

        let mut keys: Vec<PrimKey> = primitives.iter().map(key_of).collect();

        let mut full = self.force_full || self.prev.is_empty();
        let mut dirty: Vec<[i32; 4]> = Vec::new();
        if !full {
            let n = keys.len().min(self.prev.len());
            for i in 0..n {
                let changed = self.prev[i].hash != keys[i].hash
                    || self.dirty_textures.contains(&keys[i].tex);
                if changed {
                    let cover = mesh_cover(&primitives[i], pixels_per_point, size);
                    dirty.extend(self.prev[i].cover.iter().copied());
                    dirty.extend(cover.iter().copied());
                    keys[i].cover = cover;
                } else {
                    keys[i].cover = std::mem::take(&mut self.prev[i].cover);
                }
            }
            for (i, key) in keys.iter_mut().enumerate().skip(n) {
                key.cover = mesh_cover(&primitives[i], pixels_per_point, size);
                dirty.extend(key.cover.iter().copied());
            }
            for old in self.prev.iter().skip(n) {
                dirty.extend(old.cover.iter().copied());
            }
            if dirty.is_empty() {
                // 画面没变：不重画，直接复用上一帧。
                self.prev = keys;
                self.force_full = false;
                self.dirty_textures.clear();
                return FrameStats {
                    triangles: 0,
                    pixels: 0,
                    full: false,
                    dirty_area: 0,
                    damage: Vec::new(),
                };
            }
            let merged = merge_cover(dirty, size);
            let area: u64 = merged
                .iter()
                .map(|r| ((r[2] - r[0]) as u64) * ((r[3] - r[1]) as u64))
                .sum();
            let screen = (size[0] as u64) * (size[1] as u64);
            // 矩形描边是个位数的细带。条数太多或几乎铺满屏幕时，一次整帧更划算。
            // 面积阈值要高于半屏：半块区域重画仍然比清完整屏便宜，不能在这里掉回去。
            if merged.len() > 64 || area * 100 > screen * 85 {
                full = true;
            } else {
                let mut stats = RenderStats::default();
                for r in &merged {
                    raster::render_region(
                        primitives,
                        textures,
                        size,
                        pixels_per_point,
                        clear,
                        *r,
                        out,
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
                    damage: merged,
                };
            }
        }

        for (key, prim) in keys.iter_mut().zip(primitives.iter()) {
            if key.cover.is_empty() {
                key.cover = mesh_cover(prim, pixels_per_point, size);
            }
        }
        let stats = raster::render(
            primitives,
            textures,
            size,
            pixels_per_point,
            clear,
            out,
        );
        self.prev = keys;
        self.force_full = false;
        self.dirty_textures.clear();
        FrameStats {
            triangles: stats.triangles,
            pixels: stats.pixels,
            full,
            dirty_area: (size[0] as u64) * (size[1] as u64),
            damage: Vec::new(),
        }
    }
}

fn key_of(p: &ClippedPrimitive) -> PrimKey {
    let mut hash = 0xcbf29ce484222325u64;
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
        }
        for i in &mesh.indices {
            feed(&i.to_le_bytes());
        }
    }
    let tex = match &p.primitive {
        Primitive::Mesh(mesh) => texture_hash(mesh.texture_id),
        _ => 0,
    };
    PrimKey {
        hash,
        cover: Vec::new(),
        tex,
    }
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
        a.render(&TextureStore::new(), &scene(Color32::BLUE), size, 1.0, Color32::BLACK);

        let changed = scene(Color32::GREEN);
        let stats = a.render(&TextureStore::new(), &changed, size, 1.0, Color32::BLACK);
        assert!(!stats.full, "只改了一个小方块，不应整帧重画");
        assert!(stats.dirty_area < 200 * 100 / 4);

        let mut b = Renderer::new();
        b.render(&TextureStore::new(), &changed, size, 1.0, Color32::BLACK);
        assert_eq!(a.pixels(), b.pixels(), "脏矩形结果必须与整帧一致");
    }

    #[test]
    fn returning_from_gpu_repaints_identical_scene_once() {
        let mut renderer = Renderer::new();
        let textures = TextureStore::new();
        let settings = scene(Color32::BLUE);
        let draw = |r: &mut Renderer| {
            r.render(&textures, &settings, [200, 100], 1.0, Color32::BLACK)
        };
        draw(&mut renderer);
        let expected = renderer.pixels().to_vec();
        renderer.pixels.fill(0);
        renderer.invalidate_frame();
        assert!(draw(&mut renderer).full);
        assert_eq!(renderer.pixels(), expected);
        assert_eq!(draw(&mut renderer).pixels, 0);
    }

    #[test]
    fn identical_frame_is_skipped() {
        let size = [200, 100];
        let mut a = Renderer::new();
        let s = scene(Color32::BLUE);
        a.render(&TextureStore::new(), &s, size, 1.0, Color32::BLACK);
        let stats = a.render(&TextureStore::new(), &s, size, 1.0, Color32::BLACK);
        assert_eq!(stats.pixels, 0);
        assert!(!stats.full);
    }

    fn push_quad(mesh: &mut Mesh, rect: Rect, color: Color32) {
        let base = mesh.vertices.len() as u32;
        mesh.vertices.extend([
            Vertex { pos: rect.min, uv: pos2(0.0, 0.0), color },
            Vertex { pos: pos2(rect.max.x, rect.min.y), uv: pos2(0.0, 0.0), color },
            Vertex { pos: rect.max, uv: pos2(0.0, 0.0), color },
            Vertex { pos: pos2(rect.min.x, rect.max.y), uv: pos2(0.0, 0.0), color },
        ]);
        mesh.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// 一个 mesh 里的四条边。顶点外接框是整块矩形，三角形只落在边上。
    fn frame(outer: Rect, thickness: f32, color: Color32) -> ClippedPrimitive {
        let mut mesh = Mesh::with_texture(TextureId::Managed(0));
        let t = thickness;
        push_quad(
            &mut mesh,
            Rect::from_min_max(outer.min, pos2(outer.max.x, outer.min.y + t)),
            color,
        );
        push_quad(
            &mut mesh,
            Rect::from_min_max(pos2(outer.min.x, outer.max.y - t), outer.max),
            color,
        );
        push_quad(
            &mut mesh,
            Rect::from_min_max(outer.min, pos2(outer.min.x + t, outer.max.y)),
            color,
        );
        push_quad(
            &mut mesh,
            Rect::from_min_max(pos2(outer.max.x - t, outer.min.y), outer.max),
            color,
        );
        ClippedPrimitive {
            clip_rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0)),
            primitive: Primitive::Mesh(mesh),
        }
    }

    fn framed(outer: Rect) -> Vec<ClippedPrimitive> {
        let mut bg = quad(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0)),
            Color32::from_rgb(20, 20, 20),
        );
        bg.clip_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
        vec![bg, frame(outer, 4.0, Color32::from_rgb(40, 180, 80))]
    }

    #[test]
    fn growing_outline_does_not_repaint_its_interior() {
        let size = [400, 300];
        let small = Rect::from_min_size(pos2(20.0, 20.0), vec2(40.0, 30.0));
        let large = Rect::from_min_size(pos2(20.0, 20.0), vec2(320.0, 240.0));
        let mut live = Renderer::new();
        live.render(&TextureStore::new(), &framed(small), size, 1.0, Color32::BLACK);

        let stats = live.render(&TextureStore::new(), &framed(large), size, 1.0, Color32::BLACK);
        assert!(!stats.full, "描边变大不应整帧重画");
        assert!(
            stats.dirty_area < 20_000,
            "脏区应是边框而不是 {} 的内部，实际 {}",
            320 * 240,
            stats.dirty_area
        );
        let mut fresh = Renderer::new();
        fresh.render(&TextureStore::new(), &framed(large), size, 1.0, Color32::BLACK);
        assert_eq!(live.pixels(), fresh.pixels());

        let stats = live.render(&TextureStore::new(), &framed(small), size, 1.0, Color32::BLACK);
        assert!(!stats.full, "描边缩小不应整帧重画");
        let mut back = Renderer::new();
        back.render(&TextureStore::new(), &framed(small), size, 1.0, Color32::BLACK);
        assert_eq!(live.pixels(), back.pixels(), "缩小后旧边必须被擦掉");
    }
}
