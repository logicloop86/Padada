//! 马赛克与模糊：选区级像素处理与盒式模糊。

use tiny_skia::Pixmap;

use super::shapes::clamp_rect;

/// 马赛克：按块取均值再回填（块边界对齐图片网格，移动标注后重心化也能正确重算）。
pub(super) fn pixelate(pixmap: &mut Pixmap, rect: crate::geometry::Rect, block: f32) {
    let (w, h) = (pixmap.width(), pixmap.height());
    let Some((x0, y0, x1, y1)) = clamp_rect(rect, w, h) else {
        return;
    };
    let bs = block.round().max(2.0) as u32;
    let data = pixmap.data_mut();
    let stride = w as usize * 4;

    let mut by = y0;
    while by < y1 {
        let mut bx = x0;
        while bx < x1 {
            let ex = (bx + bs).min(x1);
            let ey = (by + bs).min(y1);
            let mut acc = [0u64; 4];
            let mut cnt = 0u64;
            for y in by..ey {
                for x in bx..ex {
                    let i = y as usize * stride + x as usize * 4;
                    for c in 0..4 {
                        acc[c] += data[i + c] as u64;
                    }
                    cnt += 1;
                }
            }
            if cnt > 0 {
                let avg: [u8; 4] = [
                    (acc[0] / cnt) as u8,
                    (acc[1] / cnt) as u8,
                    (acc[2] / cnt) as u8,
                    (acc[3] / cnt) as u8,
                ];
                for y in by..ey {
                    for x in bx..ex {
                        let i = y as usize * stride + x as usize * 4;
                        data[i..i + 4].copy_from_slice(&avg);
                    }
                }
            }
            bx += bs;
        }
        by += bs;
    }
}

/// 高斯模糊的近似：三次盒式模糊，效果足够，复杂度 O(n)。
pub(super) fn blur_region(pixmap: &mut Pixmap, rect: crate::geometry::Rect, radius: f32) {
    let (w, h) = (pixmap.width(), pixmap.height());
    let Some((x0, y0, x1, y1)) = clamp_rect(rect, w, h) else {
        return;
    };
    let rw = (x1 - x0) as usize;
    let rh = (y1 - y0) as usize;
    if rw == 0 || rh == 0 {
        return;
    }
    let stride = w as usize * 4;
    // 拷出区域
    let mut buf = vec![0u8; rw * rh * 4];
    {
        let data = pixmap.data();
        for y in 0..rh {
            let src = (y0 as usize + y) * stride + x0 as usize * 4;
            let dst = y * rw * 4;
            buf[dst..dst + rw * 4].copy_from_slice(&data[src..src + rw * 4]);
        }
    }
    let rad = radius.round().max(1.0) as usize;
    for _ in 0..2 {
        box_blur_h(&mut buf, rw, rh, rad);
        box_blur_v(&mut buf, rw, rh, rad);
    }
    let data = pixmap.data_mut();
    for y in 0..rh {
        let dst = (y0 as usize + y) * stride + x0 as usize * 4;
        let src = y * rw * 4;
        data[dst..dst + rw * 4].copy_from_slice(&buf[src..src + rw * 4]);
    }
}

fn box_blur_h(buf: &mut [u8], w: usize, h: usize, r: usize) {
    let mut out = vec![0u8; buf.len()];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            let lo = x.saturating_sub(r);
            let hi = (x + r).min(w - 1);
            for sx in lo..=hi {
                let i = (y * w + sx) * 4;
                for c in 0..4 {
                    acc[c] += buf[i + c] as u32;
                }
                n += 1;
            }
            let o = (y * w + x) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / n.max(1)) as u8;
            }
        }
    }
    buf.copy_from_slice(&out);
}

fn box_blur_v(buf: &mut [u8], w: usize, h: usize, r: usize) {
    let mut out = vec![0u8; buf.len()];
    for x in 0..w {
        for y in 0..h {
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            let lo = y.saturating_sub(r);
            let hi = (y + r).min(h - 1);
            for sy in lo..=hi {
                let i = (sy * w + x) * 4;
                for c in 0..4 {
                    acc[c] += buf[i + c] as u32;
                }
                n += 1;
            }
            let o = (y * w + x) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / n.max(1)) as u8;
            }
        }
    }
    buf.copy_from_slice(&out);
}
