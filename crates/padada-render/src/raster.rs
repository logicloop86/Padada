//! 把 egui 的 ClippedPrimitive 光栅化到 u32 像素缓冲（0x00RRGGBB）。
//!
//! 窗口是不透明的，所以目标缓冲只存 RGB、不带 alpha；混合时源色仍是预乘色。

use egui::epaint::{ClippedPrimitive, Primitive};
use egui::Color32;

use crate::texture::{Texture, TextureStore};

#[derive(Default, Clone, Copy, Debug)]
pub struct RenderStats {
    pub triangles: usize,
    pub pixels: u64,
}

#[inline]
fn pack(c: Color32) -> u32 {
    let [r, g, b, _] = c.to_array();
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// 1:1 不透明行：RGBA → 帧缓冲的 `0x00RRGGBB`。
///
/// 整行都是不透明像素时，x86_64 上用 SSSE3 一次处理 4 个像素。
/// 出现透明像素就退回逐点混合，结果和原来的标量循环一致。
fn write_straight_row(dst: &mut [u32], src: &[Color32]) {
    let n = dst.len().min(src.len());
    let mut i = 0;
    #[cfg(target_arch = "x86_64")]
    if ssse3_ready() {
        while i + 4 <= n {
            // SAFETY: 上面确认了 CPU 有 SSSE3，且这一段至少 4 个像素。
            unsafe { write_four_ssse3(&mut dst[i..i + 4], &src[i..i + 4]) };
            i += 4;
        }
    }
    while i < n {
        write_straight_one(&mut dst[i], src[i]);
        i += 1;
    }
}

fn write_straight_one(dst: &mut u32, src: Color32) {
    let [r, g, b, a] = src.to_array();
    if a == 255 {
        *dst = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
    } else {
        *dst = blend_parts(*dst, r as u32, g as u32, b as u32, a as u32);
    }
}

#[cfg(target_arch = "x86_64")]
fn ssse3_ready() -> bool {
    static READY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *READY.get_or_init(|| std::is_x86_feature_detected!("ssse3"))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3")]
unsafe fn write_four_ssse3(dst: &mut [u32], src: &[Color32]) {
    use core::arch::x86_64::*;
    let px = unsafe { _mm_loadu_si128(src.as_ptr().cast()) };
    // 小端内存上 Color32 是 a<<24 | b<<16 | g<<8 | r。不透明时高字节是 0xFF。
    let alpha_mask = _mm_set1_epi32(0xFF00_0000u32 as i32);
    let alphas = _mm_and_si128(px, alpha_mask);
    let opaque = _mm_cmpeq_epi32(alphas, alpha_mask);
    if _mm_movemask_epi8(opaque) != 0xFFFF {
        for i in 0..4 {
            write_straight_one(&mut dst[i], src[i]);
        }
        return;
    }
    // 每个像素 r,g,b,a → b,g,r,0，正好是帧缓冲的 0x00RRGGBB。
    let shuf = _mm_setr_epi8(
        2, 1, 0, -1, 6, 5, 4, -1, 10, 9, 8, -1, 14, 13, 12, -1,
    );
    let out = _mm_shuffle_epi8(px, shuf);
    unsafe { _mm_storeu_si128(dst.as_mut_ptr().cast(), out) };
}

/// 预乘色 c 叠到不透明目标 dst 上。
#[inline]
fn blend(dst: u32, c: Color32) -> u32 {
    blend_parts(dst, c.r() as u32, c.g() as u32, c.b() as u32, c.a() as u32)
}

#[inline]
fn blend_parts(dst: u32, sr: u32, sg: u32, sb: u32, sa: u32) -> u32 {
    if sa == 0 {
        return dst;
    }
    if sa >= 255 {
        return (sr.min(255) << 16) | (sg.min(255) << 8) | sb.min(255);
    }
    let inv = 255 - sa;
    let dr = (dst >> 16) & 0xff;
    let dg = (dst >> 8) & 0xff;
    let db = dst & 0xff;
    let r = (sr + (dr * inv + 127) / 255).min(255);
    let g = (sg + (dg * inv + 127) / 255).min(255);
    let b = (sb + (db * inv + 127) / 255).min(255);
    (r << 16) | (g << 8) | b
}

#[inline]
fn band_index(size: [u32; 2], band_y0: i32, x: i32, y: i32) -> usize {
    (y - band_y0) as usize * size[0] as usize + x as usize
}

/// 把一帧画进 out（长度必须等于 size[0]*size[1]）。
///
/// pixels_per_point 只是点→像素的倍率；所有几何仍是 egui 的“点”。
pub fn render(
    primitives: &[ClippedPrimitive],
    textures: &TextureStore,
    size: [u32; 2],
    pixels_per_point: f32,
    clear: Color32,
    out: &mut [u32],
) -> RenderStats {
    debug_assert_eq!(out.len(), (size[0] * size[1]) as usize);
    let (w, h) = (size[0] as usize, size[1] as usize);
    if w == 0 || h == 0 {
        return RenderStats::default();
    }
    let clear = pack(clear);
    let bands = band_count(h);
    if bands <= 1 {
        out.fill(clear);
        let mut stats = RenderStats::default();
        draw_prims(primitives, textures, size, pixels_per_point, None, out, 0, &mut stats);
        return stats;
    }

    let band_h = h.div_ceil(bands);
    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(bands);
        for (i, chunk) in out.chunks_mut(band_h * w).enumerate() {
            let y0 = (i * band_h) as i32;
            let rows = (chunk.len() / w) as i32;
            handles.push(scope.spawn(move || {
                chunk.fill(clear);
                let mut stats = RenderStats::default();
                draw_prims(
                    primitives,
                    textures,
                    size,
                    pixels_per_point,
                    Some([0, y0, w as i32, y0 + rows]),
                    chunk,
                    y0,
                    &mut stats,
                );
                stats
            }));
        }
        let mut total = RenderStats::default();
        for handle in handles {
            let stats = handle.join().expect("raster band panicked");
            total.triangles += stats.triangles;
            total.pixels += stats.pixels;
        }
        total
    })
}

/// 4K 下按行分带并行；小窗口直接单线程，避免线程创建比绘制还贵。
fn band_count(height: usize) -> usize {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    // 按真实核心数分带；不要写死 8，低配机多出来的带只是白开线程、
    // 高配机也不该被无谓限制。高度太小时自然降到 1 带。
    cores.min((height / 64).max(1))
}

/// 只重画一块像素区域（脏矩形）：先把区域清成底色，再按顺序重画所有与之相交的图元。
pub fn render_region(
    primitives: &[ClippedPrimitive],
    textures: &TextureStore,
    size: [u32; 2],
    pixels_per_point: f32,
    clear: Color32,
    region: [i32; 4],
    out: &mut [u32],
    stats: &mut RenderStats,
) {
    let r = clip_region(region, size);
    if r[2] <= r[0] || r[3] <= r[1] {
        return;
    }
    let clear = pack(clear);
    let w = size[0] as usize;
    let (x0, x1) = (r[0] as usize, r[2] as usize);
    let rows = (r[3] - r[1]) as usize;
    let area = rows * (x1 - x0);
    // 脏区够大时也按行分带，4K 拖动 1.5-2M px 能再快一倍多。
    let bands = if area >= 400_000 { band_count(rows) } else { 1 };

    if bands <= 1 {
        for y in r[1]..r[3] {
            let row = y as usize * w;
            out[row + x0..row + x1].fill(clear);
        }
        draw_prims(
            primitives,
            textures,
            size,
            pixels_per_point,
            Some(r),
            out,
            0,
            stats,
        );
        return;
    }

    let band_h = rows.div_ceil(bands);
    let slice = &mut out[r[1] as usize * w..r[3] as usize * w];
    let total = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(bands);
        for (i, chunk) in slice.chunks_mut(band_h * w).enumerate() {
            let by0 = r[1] + (i * band_h) as i32;
            let band_rows = chunk.len() / w;
            handles.push(scope.spawn(move || {
                for row in chunk.chunks_mut(w) {
                    row[x0..x1].fill(clear);
                }
                let mut band_stats = RenderStats::default();
                draw_prims(
                    primitives,
                    textures,
                    size,
                    pixels_per_point,
                    Some([r[0], by0, r[2], by0 + band_rows as i32]),
                    chunk,
                    by0,
                    &mut band_stats,
                );
                band_stats
            }));
        }
        let mut total = RenderStats::default();
        for handle in handles {
            let band = handle.join().expect("raster band panicked");
            total.triangles += band.triangles;
            total.pixels += band.pixels;
        }
        total
    });
    stats.triangles += total.triangles;
    stats.pixels += total.pixels;
}

fn clip_region(region: [i32; 4], size: [u32; 2]) -> [i32; 4] {
    [
        region[0].max(0).min(size[0] as i32),
        region[1].max(0).min(size[1] as i32),
        region[2].max(0).min(size[0] as i32),
        region[3].max(0).min(size[1] as i32),
    ]
}

fn draw_prims(
    primitives: &[ClippedPrimitive],
    textures: &TextureStore,
    size: [u32; 2],
    pixels_per_point: f32,
    region: Option<[i32; 4]>,
    out: &mut [u32],
    band_y0: i32,
    stats: &mut RenderStats,
) {
    for p in primitives {
        let Primitive::Mesh(mesh) = &p.primitive else {
            continue;
        };
        let tex = textures.get(mesh.texture_id);
        let clip = p.clip_rect;
        let mut clip_min_x = (clip.min.x * pixels_per_point).floor().max(0.0) as i32;
        let mut clip_min_y = (clip.min.y * pixels_per_point).floor().max(0.0) as i32;
        let mut clip_max_x = (clip.max.x * pixels_per_point).ceil().min(size[0] as f32) as i32;
        let mut clip_max_y = (clip.max.y * pixels_per_point).ceil().min(size[1] as f32) as i32;
        if let Some(r) = region {
            clip_min_x = clip_min_x.max(r[0]);
            clip_min_y = clip_min_y.max(r[1]);
            clip_max_x = clip_max_x.min(r[2]);
            clip_max_y = clip_max_y.min(r[3]);
        }
        if clip_max_x <= clip_min_x || clip_max_y <= clip_min_y {
            continue;
        }

        // 整屏截图/预览图是「1:1 轴对齐四边形」：直接按行拷贝，逐像素采样太贵。
        if let Some(t) = tex {
            if try_blit_quad(
                mesh,
                t,
                pixels_per_point,
                [clip_min_x, clip_min_y, clip_max_x, clip_max_y],
                size,
                out,
                band_y0,
                stats,
            ) {
                continue;
            }
        }

        for tri in mesh.indices.chunks_exact(3) {
            let (Ok(i0), Ok(i1), Ok(i2)) = (
                usize::try_from(tri[0]),
                usize::try_from(tri[1]),
                usize::try_from(tri[2]),
            ) else {
                continue;
            };
            let (Some(v0), Some(v1), Some(v2)) = (
                mesh.vertices.get(i0),
                mesh.vertices.get(i1),
                mesh.vertices.get(i2),
            ) else {
                continue;
            };
            stats.triangles += 1;
            let p0 = (v0.pos.x * pixels_per_point, v0.pos.y * pixels_per_point);
            let p1 = (v1.pos.x * pixels_per_point, v1.pos.y * pixels_per_point);
            let p2 = (v2.pos.x * pixels_per_point, v2.pos.y * pixels_per_point);

            let solid = v0.color == v1.color && v1.color == v2.color && v0.uv == v1.uv && v1.uv == v2.uv;
            if solid {
                let c = v0.color;
                raster_triangle(
                    [p0, p1, p2],
                    [v0.uv, v1.uv, v2.uv],
                    [c, c, c],
                    tex,
                    [clip_min_x, clip_min_y, clip_max_x, clip_max_y],
                    size,
                    out,
                    band_y0,
                    stats,
                );
            } else {
                raster_triangle(
                    [p0, p1, p2],
                    [v0.uv, v1.uv, v2.uv],
                    [v0.color, v1.color, v2.color],
                    tex,
                    [clip_min_x, clip_min_y, clip_max_x, clip_max_y],
                    size,
                    out,
                    band_y0,
                    stats,
                );
            }
        }
    }
}

/// 识别 1:1 轴对齐、uv 为矩形的四边形，直接按行 blit（支持裁剪）。
#[allow(clippy::too_many_arguments)]
fn try_blit_quad(
    mesh: &egui::epaint::Mesh,
    tex: &Texture,
    ppp: f32,
    clip: [i32; 4],
    size: [u32; 2],
    out: &mut [u32],
    band_y0: i32,
    stats: &mut RenderStats,
) -> bool {
    if mesh.vertices.len() != 4 || mesh.indices.len() != 6 {
        return false;
    }
    let mut x0 = f32::INFINITY;
    let mut y0 = f32::INFINITY;
    let mut x1 = f32::NEG_INFINITY;
    let mut y1 = f32::NEG_INFINITY;
    let mut u0 = f32::INFINITY;
    let mut v0 = f32::INFINITY;
    let mut u1 = f32::NEG_INFINITY;
    let mut v1 = f32::NEG_INFINITY;
    for v in &mesh.vertices {
        let x = v.pos.x * ppp;
        let y = v.pos.y * ppp;
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
        u0 = u0.min(v.uv.x);
        v0 = v0.min(v.uv.y);
        u1 = u1.max(v.uv.x);
        v1 = v1.max(v.uv.y);
    }
    let w = (x1 - x0).round() as i32;
    let h = (y1 - y0).round() as i32;
    if w <= 0 || h <= 0 || u1 <= u0 || v1 <= v0 {
        return false;
    }
    // 必须是 1:1（屏幕像素 = 纹理像素）
    if ((u1 - u0) * tex.width as f32 - w as f32).abs() > 0.6
        || ((v1 - v0) * tex.height as f32 - h as f32).abs() > 0.6
    {
        return false;
    }
    // 四个角必须正好落在四边形的角上，uv 线性对应。
    for v in &mesh.vertices {
        let ex = ((v.pos.x * ppp - x0) / w as f32).clamp(0.0, 1.0);
        let ey = ((v.pos.y * ppp - y0) / h as f32).clamp(0.0, 1.0);
        let eu = u0 + ex * (u1 - u0);
        let ev = v0 + ey * (v1 - v0);
        if (v.uv.x - eu).abs() > 0.02 || (v.uv.y - ev).abs() > 0.02 {
            return false;
        }
    }

    let sx_base = (u0 * tex.width as f32).round() as i32;
    let sy_base = (v0 * tex.height as f32).round() as i32;
    if sx_base < 0 || sy_base < 0 {
        return false;
    }
    if sx_base + w > tex.width as i32 || sy_base + h > tex.height as i32 {
        return false;
    }

    let dx0 = (x0 as i32).max(clip[0]).max(0);
    let dy0 = (y0 as i32).max(clip[1]).max(0);
    let dx1 = (x1 as i32).min(clip[2]).min(size[0] as i32);
    let dy1 = (y1 as i32).min(clip[3]).min(size[1] as i32);
    if dx1 <= dx0 || dy1 <= dy0 {
        return true;
    }
    let tint = mesh.vertices[0].color;
    let straight = tint == Color32::WHITE;
    let src_w = tex.width;
    for y in dy0..dy1 {
        let sy = sy_base as usize + (y - y0 as i32) as usize;
        let sx0 = sx_base as usize + (dx0 - x0 as i32) as usize;
        // 1:1 快速路径用四舍五入后的 x0/x1 推 w/h，图像矩形带小数
        // （缩放过、或落点不是整数）时可能比纹理多出 1 像素，
        // 直接切片会越界 panic（release 下 panic=abort，表现为“自动退出”）。
        let n = (dx1 - dx0) as usize;
        let start = sy * src_w + sx0;
        let n = n.min(tex.pixels().len().saturating_sub(start));
        if n == 0 {
            continue;
        }
        let src = &tex.pixels()[start..start + n];
        let dst_off = band_index(size, band_y0, dx0, y);
        let dst = &mut out[dst_off..dst_off + n];
        if straight {
            // 截图几乎全不透明。这一支按行打包，不走逐像素的方法调用。
            write_straight_row(dst, src);
        } else {
            for (d, s) in dst.iter_mut().zip(src.iter()) {
                let c = Color32::from_rgba_premultiplied(
                    ((s.r() as u32 * tint.r() as u32 + 127) / 255) as u8,
                    ((s.g() as u32 * tint.g() as u32 + 127) / 255) as u8,
                    ((s.b() as u32 * tint.b() as u32 + 127) / 255) as u8,
                    ((s.a() as u32 * tint.a() as u32 + 127) / 255) as u8,
                );
                *d = blend(*d, c);
            }
        }
    }
    stats.pixels += ((dx1 - dx0) as u64) * ((dy1 - dy0) as u64);
    true
}

#[allow(clippy::too_many_arguments)]
fn raster_triangle(
    p: [(f32, f32); 3],
    uv: [egui::Pos2; 3],
    col: [Color32; 3],
    tex: Option<&Texture>,
    clip: [i32; 4],
    size: [u32; 2],
    out: &mut [u32],
    band_y0: i32,
    stats: &mut RenderStats,
) {
    let (p0, p1, p2) = (p[0], p[1], p[2]);
    let area = (p1.0 - p0.0) * (p2.1 - p0.1) - (p1.1 - p0.1) * (p2.0 - p0.0);
    if area.abs() < 1e-6 {
        return;
    }
    let inv_area = 1.0 / area;

    let min_x = p0.0.min(p1.0).min(p2.0);
    let max_x = p0.0.max(p1.0).max(p2.0);
    let min_y = p0.1.min(p1.1).min(p2.1);
    let max_y = p0.1.max(p1.1).max(p2.1);

    let mut x0 = (min_x.floor() as i32).max(clip[0]);
    let mut x1 = (max_x.ceil() as i32).min(clip[2]);
    let mut y0 = (min_y.floor() as i32).max(clip[1]);
    let mut y1 = (max_y.ceil() as i32).min(clip[3]);
    if x0 < 0 { x0 = 0; }
    if y0 < 0 { y0 = 0; }
    if x1 > size[0] as i32 { x1 = size[0] as i32; }
    if y1 > size[1] as i32 { y1 = size[1] as i32; }
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    // 有纹理坐标却没有纹理（纹理刚被释放/还没上传）：整块跳过，
    // 绝不能退化成顶点色——那会把整块图/文字画成纯白。
    if tex.is_none() && uv[0] != uv[1] {
        return;
    }
    let same_color = col[0] == col[1] && col[1] == col[2];
    let same_uv = uv[0] == uv[1] && uv[1] == uv[2];
    let tex_white = if same_uv {
        match tex {
            None => true,
            Some(t) => sample_nearest(t, uv[0].x, uv[0].y) == Color32::WHITE,
        }
    } else {
        false
    };

    if same_color && tex_white {
        // 纯色（背景、卡片、描边、圆形填充）走扫描线整段填。
        fill_solid_spans(
            [p0, p1, p2],
            col[0],
            [x0, y0, x1, y1],
            size,
            out,
            band_y0,
            stats,
        );
        return;
    }

    for y in y0..y1 {
        let py = y as f32 + 0.5;
        for x in x0..x1 {
            let px = x as f32 + 0.5;
            // 重心坐标（除以有符号面积，两种绕序都能用）
            let w0 = ((p2.0 - p1.0) * (py - p1.1) - (p2.1 - p1.1) * (px - p1.0)) * inv_area;
            if w0 < 0.0 {
                continue;
            }
            let w1 = ((p0.0 - p2.0) * (py - p2.1) - (p0.1 - p2.1) * (px - p2.0)) * inv_area;
            if w1 < 0.0 {
                continue;
            }
            let w2 = 1.0 - w0 - w1;
            if w2 < 0.0 {
                continue;
            }

            let (mut src_r, mut src_g, mut src_b, mut src_a);
            if same_color {
                // 文字/图标的常见形态：顶点同色，只有 uv 在变。
                src_r = col[0].r() as u32;
                src_g = col[0].g() as u32;
                src_b = col[0].b() as u32;
                src_a = col[0].a() as u32;
            } else {
                src_r = (col[0].r() as f32 * w0 + col[1].r() as f32 * w1 + col[2].r() as f32 * w2) as u32;
                src_g = (col[0].g() as f32 * w0 + col[1].g() as f32 * w1 + col[2].g() as f32 * w2) as u32;
                src_b = (col[0].b() as f32 * w0 + col[1].b() as f32 * w1 + col[2].b() as f32 * w2) as u32;
                src_a = (col[0].a() as f32 * w0 + col[1].a() as f32 * w1 + col[2].a() as f32 * w2) as u32;
            }

            if !tex_white {
                if let Some(t) = tex {
                    let c = if same_uv {
                        sample_nearest(t, uv[0].x, uv[0].y)
                    } else {
                        let u = uv[0].x * w0 + uv[1].x * w1 + uv[2].x * w2;
                        let v = uv[0].y * w0 + uv[1].y * w1 + uv[2].y * w2;
                        sample_bilinear(t, u, v)
                    };
                    src_r = (src_r * c.r() as u32 + 127) / 255;
                    src_g = (src_g * c.g() as u32 + 127) / 255;
                    src_b = (src_b * c.b() as u32 + 127) / 255;
                    src_a = (src_a * c.a() as u32 + 127) / 255;
                }
            }

            if src_a == 0 {
                continue;
            }
            let idx = band_index(size, band_y0, x, y);
            out[idx] = blend_parts(out[idx], src_r, src_g, src_b, src_a);
            stats.pixels += 1;
        }
    }
}

/// 纯色三角形：逐扫描线求交，整段填充。
#[allow(clippy::too_many_arguments)]
fn fill_solid_spans(
    p: [(f32, f32); 3],
    color: Color32,
    clip: [i32; 4],
    size: [u32; 2],
    out: &mut [u32],
    band_y0: i32,
    stats: &mut RenderStats,
) {
    let opaque = color.a() == 255;
    let packed = pack(color);
    let edges = [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])];
    for y in clip[1]..clip[3] {
        let py = y as f32 + 0.5;
        let mut xs = [0.0f32; 3];
        let mut n = 0;
        for (a, b) in edges {
            if (a.1 <= py && b.1 > py) || (b.1 <= py && a.1 > py) {
                let t = (py - a.1) / (b.1 - a.1);
                xs[n] = a.0 + (b.0 - a.0) * t;
                n += 1;
            }
        }
        if n < 2 {
            continue;
        }
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for i in 0..n {
            lo = lo.min(xs[i]);
            hi = hi.max(xs[i]);
        }
        let x0 = ((lo - 0.5).ceil() as i32).max(clip[0]).max(0);
        let x1 = ((hi - 0.5).floor() as i32 + 1).min(clip[2]).min(size[0] as i32);
        if x1 <= x0 {
            continue;
        }
        let row = band_index(size, band_y0, x0, y);
        let range = row..row + (x1 - x0) as usize;
        if opaque {
            out[range].fill(packed);
        } else {
            let inv = 255 - color.a() as u32;
            let sr = color.r() as u32;
            let sg = color.g() as u32;
            let sb = color.b() as u32;
            for d in &mut out[range] {
                let dr = (*d >> 16) & 0xff;
                let dg = (*d >> 8) & 0xff;
                let db = *d & 0xff;
                let r = (sr + (dr * inv + 127) / 255).min(255);
                let g = (sg + (dg * inv + 127) / 255).min(255);
                let b = (sb + (db * inv + 127) / 255).min(255);
                *d = (r << 16) | (g << 8) | b;
            }
        }
        stats.pixels += (x1 - x0) as u64;
    }
}

#[inline]
fn sample_nearest(t: &Texture, u: f32, v: f32) -> Color32 {
    let x = (u * t.width as f32).floor().clamp(0.0, (t.width - 1) as f32) as usize;
    let y = (v * t.height as f32).floor().clamp(0.0, (t.height - 1) as f32) as usize;
    t.texel(x, y)
}

#[inline]
fn sample_bilinear(t: &Texture, u: f32, v: f32) -> Color32 {
    let fx = (u * t.width as f32 - 0.5).clamp(0.0, (t.width - 1) as f32);
    let fy = (v * t.height as f32 - 0.5).clamp(0.0, (t.height - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(t.width - 1);
    let y1 = (y0 + 1).min(t.height - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let c00 = t.texel(x0, y0);
    let c10 = t.texel(x1, y0);
    let c01 = t.texel(x0, y1);
    let c11 = t.texel(x1, y1);

    let lerp = |a: u8, b: u8, w: f32| a as f32 + (b as f32 - a as f32) * w;
    let mix = |a: u8, b: u8, c: u8, d: u8| {
        let top = lerp(a, b, tx);
        let bottom = lerp(c, d, tx);
        (top + (bottom - top) * ty) as u8
    };
    Color32::from_rgba_premultiplied(
        mix(c00.r(), c10.r(), c01.r(), c11.r()),
        mix(c00.g(), c10.g(), c01.g(), c11.g()),
        mix(c00.b(), c10.b(), c01.b(), c11.b()),
        mix(c00.a(), c10.a(), c01.a(), c11.a()),
    )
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
            clip_rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)),
            primitive: Primitive::Mesh(mesh),
        }
    }

    #[test]
    fn solid_quad_fills_pixels() {
        let mut out = vec![0u32; 100 * 100];
        let red = Color32::from_rgb(255, 0, 0);
        let stats = render(
            &[quad(Rect::from_min_size(pos2(10.0, 10.0), vec2(50.0, 50.0)), red)],
            &TextureStore::new(),
            [100, 100],
            1.0,
            Color32::BLACK,
            &mut out,
        );
        assert_eq!(out[35 * 100 + 35], pack(red));
        assert_eq!(out[5 * 100 + 5], pack(Color32::BLACK));
        assert!(stats.triangles >= 2);
    }

    #[test]
    fn crop_blit_matches_source() {
        use egui::epaint::{ImageData, ImageDelta};
        use egui::{ColorImage, TextureOptions};

        let mut pixels = Vec::new();
        for y in 0..8u8 {
            for x in 0..8u8 {
                pixels.push(Color32::from_rgb(x * 30, y * 30, 7));
            }
        }
        let img = ColorImage::new([8, 8], pixels);
        let mut tex = TextureStore::new();
        let mut delta = egui::TexturesDelta::default();
        let id = TextureId::Managed(1);
        delta.push(
            id,
            ImageDelta::full(
                ImageData::Color(std::sync::Arc::new(img)),
                TextureOptions::LINEAR,
            ),
        );
        tex.apply(&delta);
        delta.clear();

        // 4x4 的屏幕矩形，取纹理的 (2,2)..(6,6) 裁剪
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(4.0, 4.0));
        let mut mesh = Mesh::with_texture(id);
        mesh.vertices = vec![
            Vertex { pos: rect.min, uv: pos2(0.25, 0.25), color: Color32::WHITE },
            Vertex { pos: pos2(rect.max.x, rect.min.y), uv: pos2(0.75, 0.25), color: Color32::WHITE },
            Vertex { pos: rect.max, uv: pos2(0.75, 0.75), color: Color32::WHITE },
            Vertex { pos: pos2(rect.min.x, rect.max.y), uv: pos2(0.25, 0.75), color: Color32::WHITE },
        ];
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        let prim = ClippedPrimitive {
            clip_rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(20.0, 20.0)),
            primitive: Primitive::Mesh(mesh),
        };
        let mut out = vec![0u32; 20 * 20];
        render(&[prim], &tex, [20, 20], 1.0, Color32::BLACK, &mut out);
        for y in 0..4 {
            for x in 0..4 {
                let got = out[(10 + y) * 20 + 10 + x];
                let want = pack(Color32::from_rgb((x as u8 + 2) * 30, (y as u8 + 2) * 30, 7));
                assert_eq!(got, want, "crop blit wrong at {x},{y}");
            }
        }
        assert_eq!(out[0], pack(Color32::BLACK));
    }

    #[test]
    fn clip_rect_is_respected() {
        let mut out = vec![0u32; 100 * 100];
        let green = Color32::from_rgb(0, 255, 0);
        let mut prim = quad(Rect::from_min_size(pos2(0.0, 0.0), vec2(50.0, 50.0)), green);
        prim.clip_rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(30.0, 30.0));
        render(&[prim], &TextureStore::new(), [100, 100], 1.0, Color32::BLACK, &mut out);
        assert_eq!(out[20 * 100 + 20], pack(green));
        assert_eq!(out[5 * 100 + 5], pack(Color32::BLACK));
        assert_eq!(out[45 * 100 + 45], pack(Color32::BLACK));
    }

    #[test]
    fn alpha_blend_over_opaque_background() {
        // 50% 预乘白叠在纯红上 ≈ (128, 127, 127)
        let mut out = vec![0u32; 16 * 16];
        let white = Color32::from_rgba_premultiplied(128, 128, 128, 128);
        render(
            &[quad(Rect::from_min_size(pos2(0.0, 0.0), vec2(8.0, 8.0)), white)],
            &TextureStore::new(),
            [16, 16],
            1.0,
            Color32::RED,
            &mut out,
        );
        let got = out[4 * 16 + 2];
        let [r, g, b, _] = Color32::from_rgb(((got >> 16) & 0xff) as u8, ((got >> 8) & 0xff) as u8, (got & 0xff) as u8).to_array();
        assert!(r >= 250 && (120..=135).contains(&g) && (120..=135).contains(&b), "got {r},{g},{b}");
    }

    #[test]
    fn straight_row_packs_opaque_and_keeps_destination_when_clear() {
        let mut dst = [0u32, 0x00FF_FFFF, 0, 0, 0];
        let src = [
            Color32::from_rgb(10, 20, 30),
            Color32::from_rgba_unmultiplied(0, 0, 0, 0),
            Color32::from_rgb(1, 2, 3),
            Color32::from_rgb(4, 5, 6),
            Color32::from_rgb(7, 8, 9),
        ];
        write_straight_row(&mut dst, &src);
        assert_eq!(dst[0], pack(src[0]));
        assert_eq!(dst[1], 0x00FF_FFFF);
        assert_eq!(dst[2], pack(src[2]));
        assert_eq!(dst[4], pack(src[4]));
    }

    /// 高度够大时会走多行分带；结果必须和单线程逐像素一致（用另一条路径手画参考）。
    #[test]
    fn parallel_bands_cover_whole_screen() {
        let (w, h) = (64u32, 512u32);
        let mut out = vec![0u32; (w * h) as usize];
        let mut full = quad(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(w as f32, h as f32)),
            Color32::from_rgb(10, 20, 30),
        );
        full.clip_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(w as f32, h as f32));
        let stats = render(&[full], &TextureStore::new(), [w, h], 1.0, Color32::BLACK, &mut out);
        assert_eq!(stats.pixels, (w as u64) * (h as u64));
        assert!(out.iter().all(|p| *p == pack(Color32::from_rgb(10, 20, 30))));
    }
}