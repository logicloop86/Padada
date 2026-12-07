//! 滚动截图拼接：只用重叠带匹配，不猜滚动距离。
//!
//! 输入是同一选区在不同滚动位置的等尺寸帧。算法先比较「上一帧底部」与
//! 「下一帧顶部」的行签名，找到最大重叠行数，再把非重叠部分接到底部。
//! 纯像素运算，可单测；不依赖 UI/平台。

use image::RgbaImage;

/// 行签名采样列数。太少会被渐变骗，太多没必要。
const SAMPLES: u32 = 16;
/// 单通道允许的差值（截图可能有 1–2 的抗锯齿/缩放误差）。
const TOLERANCE: i16 = 8;
/// 上/下帧尺寸不同、或重叠不足这个比例，视为没匹配上。
const MIN_OVERLAP_RATIO: f32 = 0.05;

pub enum Step {
    /// 拼上了，参数是 (新图, 新增行数)。
    Appended(RgbaImage, u32),
    /// 两帧完全一样（没滚动），不追加。
    Unchanged,
    /// 找不到足够重叠（滚动太快/内容变化太大），调用方应停止或提示。
    NoOverlap,
}

/// 把 next 接在 prev 下方。
pub fn step(prev: &RgbaImage, next: &RgbaImage) -> Step {
    if prev.dimensions() != next.dimensions() {
        return Step::NoOverlap;
    }
    let h = prev.height();
    if h == 0 {
        return Step::NoOverlap;
    }
    if prev.as_raw() == next.as_raw() {
        return Step::Unchanged;
    }
    let Some(overlap) = find_overlap(prev, next) else {
        return Step::NoOverlap;
    };
    if overlap >= h {
        return Step::Unchanged;
    }
    let new_h = h + h - overlap;
    let mut out = RgbaImage::new(prev.width(), new_h);
    image::imageops::overlay(&mut out, prev, 0, 0);
    image::imageops::overlay(&mut out, next, 0, (h - overlap) as i64);
    Step::Appended(out, h - overlap)
}

/// next 顶部有多少行与 prev 底部重合。
pub fn find_overlap(prev: &RgbaImage, next: &RgbaImage) -> Option<u32> {
    let h = prev.height();
    if h != next.height() || prev.width() != next.width() || h == 0 {
        return None;
    }
    let prev_rows: Vec<Vec<u8>> = (0..h).map(|y| signature(prev, y)).collect();
    let next_rows: Vec<Vec<u8>> = (0..h).map(|y| signature(next, y)).collect();
    let min_overlap = ((h as f32 * MIN_OVERLAP_RATIO) as u32).max(4).min(h);
    if min_overlap >= h {
        return None;
    }
    // 取「平均差异最小」的对齐，而不是第一个通过阈值的。
    // 否则低对比渐变背景上，差 1 个像素的重叠也会被当成匹配。
    let mut best: Option<(u32, f32)> = None;
    for overlap in min_overlap..h {
        let step_rows = (overlap / 40).max(1) as usize;
        let mut sum = 0u64;
        let mut samples = 0u64;
        let mut i = 0usize;
        while i < overlap as usize {
            let a = &prev_rows[h as usize - overlap as usize + i];
            let b = &next_rows[i];
            for (x, y) in a.iter().zip(b.iter()) {
                sum += (*x as i16 - *y as i16).unsigned_abs() as u64;
                samples += 1;
            }
            i += step_rows;
        }
        if samples == 0 {
            continue;
        }
        let mean = sum as f32 / samples as f32;
        if mean > TOLERANCE as f32 {
            continue;
        }
        let better = match best {
            None => true,
            Some((best_overlap, best_mean)) => {
                mean < best_mean - 0.5
                    || ((mean - best_mean).abs() <= 0.5 && overlap > best_overlap)
            }
        };
        if better {
            best = Some((overlap, mean));
        }
    }
    best.map(|(overlap, _)| overlap)
}

fn signature(img: &RgbaImage, y: u32) -> Vec<u8> {
    let w = img.width();
    let mut out = Vec::with_capacity(SAMPLES as usize);
    if w == 0 {
        return out;
    }
    for i in 0..SAMPLES {
        let x = ((i as u64 + 1) * w as u64 / (SAMPLES as u64 + 1)) as u32;
        let p = img.get_pixel(x.min(w - 1), y);
        // 灰度近似，足够比较内容是否同一段。
        out.push(((p[0] as u16 + p[1] as u16 + p[2] as u16) / 3) as u8);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn gradient(start: u32, height: u32) -> RgbaImage {
        let mut img = RgbaImage::new(32, height);
        for y in 0..height {
            let v = ((start + y).min(255)) as u8;
            for x in 0..32 {
                img.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        img
    }

    #[test]
    fn finds_scroll_overlap() {
        let prev = gradient(0, 100);
        let next = gradient(30, 100);
        assert_eq!(find_overlap(&prev, &next), Some(70));
        match step(&prev, &next) {
            Step::Appended(img, added) => {
                assert_eq!(added, 30);
                assert_eq!(img.height(), 130);
                assert_eq!(img.get_pixel(0, 129)[0], 129);
            }
            _ => panic!("should append"),
        }
    }

    #[test]
    fn identical_frames_are_unchanged() {
        let a = gradient(0, 50);
        assert!(matches!(step(&a, &a.clone()), Step::Unchanged));
    }

    #[test]
    fn unrelated_frames_do_not_stitch() {
        let a = gradient(0, 50);
        let mut b = RgbaImage::new(32, 50);
        for y in 0..50 {
            for x in 0..32 {
                b.put_pixel(x, y, Rgba([((x * 7 + y * 13) % 255) as u8, 0, 0, 255]));
            }
        }
        assert!(matches!(step(&a, &b), Step::NoOverlap));
    }
}
