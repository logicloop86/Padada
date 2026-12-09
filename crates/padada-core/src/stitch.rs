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
    /// 拼上了，参数是新增的行数（调用方把 next 的末尾 added 行接到长图底部）。
    Appended(u32),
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
    Step::Appended(h - overlap)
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
    // 只取中间 60% 的列：网页/资源管理器两侧常有固定侧栏、滚动条，
    // 整行采样会被这些不动的区域带偏，找不到真正的重叠。
    let x0 = w / 5;
    let span = (w as u64 * 3 / 5).max(1);
    for i in 0..SAMPLES {
        let x = x0 + ((i as u64 + 1) * span / (SAMPLES as u64 + 1)) as u32;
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
            Step::Appended(added) => assert_eq!(added, 30),
            _ => panic!("should append"),
        }
    }


    #[test]
    fn accumulates_frames_into_long_image() {
        // 400 行的源图，每行颜色唯一；按滚动截图的方式一帧帧接起来。
        // 每行一条随机的黑白指纹（16 列采样后几乎不会撞行）。
        let mut src = RgbaImage::new(32, 460);
        for y in 0..460u32 {
            let mut seed = y
                .wrapping_mul(2_654_435_761)
                .wrapping_add(0x9E37_79B9);
            for x in 0..32 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let v = if seed & 0x8000_0000 != 0 { 255 } else { 0 };
                src.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        let h = 100u32;
        let mut stitched = image::imageops::crop_imm(&src, 0, 0, 32, h).to_image();
        let mut prev = stitched.clone();
        let mut y = 0u32;
        while y + 40 + h <= 460 {
            let next_y = y + 40;
            let next = image::imageops::crop_imm(&src, 0, next_y, 32, h).to_image();
            match step(&prev, &next) {
                Step::Appended(added) => {
                    assert_eq!(added, 40, "scroll step at {y}");
                    let strip =
                        image::imageops::crop_imm(&next, 0, h - added, 32, added).to_image();
                    let mut out = RgbaImage::new(32, stitched.height() + added);
                    image::imageops::overlay(&mut out, &stitched, 0, 0);
                    image::imageops::overlay(&mut out, &strip, 0, stitched.height() as i64);
                    stitched = out;
                    prev = next;
                    y = next_y;
                }
                _ => panic!("step failed at {y}"),
            }
        }
        assert_eq!(stitched.height(), 460);
        assert!(stitched.as_raw() == src.as_raw());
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