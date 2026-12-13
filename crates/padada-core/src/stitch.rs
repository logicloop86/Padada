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

/// 固定在画面上的页头 / 页脚高度（像素）。
///
/// 网页里常见「导航栏吸顶」「页脚常驻」：相邻两帧的**顶部条带**或
/// **底部条带**逐行相同，而中间内容在滚动。拼接时如果不识别它们，
/// 这两块会被当成新内容一遍遍接进长图。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixedBands {
    pub header: u32,
    pub footer: u32,
}

impl FixedBands {
    pub fn any(&self) -> bool {
        self.header > 0 || self.footer > 0
    }
}

/// 页头/页脚最多占画面的比例。超过这个比例就无法区分「固定条带」与
/// 「大段空白背景」，宁可放弃去重，也不能把真实内容裁掉。
const BAND_MAX_RATIO: f32 = 0.30;

/// 对比相邻两帧，找出逐行相同的顶部/底部条带。
///
/// 只比较「上一帧的顶部 vs 这一帧的顶部」和「上一帧的底部 vs 这一帧的底部」：
/// 固定条带在时间上不变，滚动内容会变。整段都相同（达到上限）时返回 0，
/// 因为此时无法判断条带真正的边界。
pub fn detect_fixed_bands(prev: &RgbaImage, next: &RgbaImage) -> FixedBands {
    if prev.dimensions() != next.dimensions() {
        return FixedBands::default();
    }
    let h = prev.height();
    if h < 12 {
        return FixedBands::default();
    }
    let max = ((h as f32 * BAND_MAX_RATIO) as u32).clamp(1, h / 2);
    let header = count_equal_rows(prev, next, max, true);
    let footer = count_equal_rows(prev, next, max, false);
    FixedBands {
        header: if header >= max { 0 } else { header },
        footer: if footer >= max { 0 } else { footer },
    }
}

fn count_equal_rows(prev: &RgbaImage, next: &RgbaImage, max: u32, from_top: bool) -> u32 {
    let h = prev.height();
    let mut n = 0;
    while n < max {
        let y = if from_top { n } else { h - 1 - n };
        if row_diff(prev, next, y) > TOLERANCE as f32 {
            break;
        }
        n += 1;
    }
    n
}

fn row_diff(a: &RgbaImage, b: &RgbaImage, y: u32) -> f32 {
    let sa = signature(a, y);
    let sb = signature(b, y);
    if sa.is_empty() || sa.len() != sb.len() {
        return f32::INFINITY;
    }
    let sum: u64 = sa
        .iter()
        .zip(sb.iter())
        .map(|(x, y)| (*x as i16 - *y as i16).unsigned_abs() as u64)
        .sum();
    sum as f32 / sa.len() as f32
}

/// 在去掉固定页头/页脚后的内容区里找重叠行数。
pub fn find_overlap_with_bands(
    prev: &RgbaImage,
    next: &RgbaImage,
    bands: FixedBands,
) -> Option<u32> {
    let h = prev.height();
    if h != next.height() || prev.width() != next.width() || h == 0 {
        return None;
    }
    let ct = bands.header.min(h);
    let cb = h.saturating_sub(bands.footer);
    let content_h = cb.saturating_sub(ct);
    if content_h < 4 {
        return None;
    }
    let min_overlap = ((content_h as f32 * MIN_OVERLAP_RATIO) as u32)
        .max(4)
        .min(content_h - 1);
    if min_overlap >= content_h {
        return None;
    }
    let prev_rows: Vec<Vec<u8>> = (0..h).map(|y| signature(prev, y)).collect();
    let next_rows: Vec<Vec<u8>> = (0..h).map(|y| signature(next, y)).collect();
    let mut best: Option<(u32, f32)> = None;
    for overlap in min_overlap..content_h {
        let step_rows = (overlap / 40).max(1) as usize;
        let mut sum = 0u64;
        let mut samples = 0u64;
        let mut i = 0usize;
        while i < overlap as usize {
            // prev 内容区末尾 overlap 行 vs next 内容区开头 overlap 行。
            let a = &prev_rows[(cb as usize) - overlap as usize + i];
            let b = &next_rows[ct as usize + i];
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

/// 有状态的长图拼接器。
///
/// 与原来的 `step` 相比，它在「相邻帧有固定页头/页脚」时：
/// 1. 只在内容区里做重叠匹配；
/// 2. 第一帧的页脚先裁掉，拼接过程中不再重复接页头/页脚；
/// 3. 结束时把页脚接到长图最底部一次。
///
/// 检测不到固定条带时，退化成与 `step` 完全相同的整帧重叠匹配。
pub struct Stitcher {
    image: RgbaImage,
    prev: RgbaImage,
    bands: FixedBands,
    dedup_active: bool,
    fixed_footer: u32,
    footer_applied: bool,
    /// 最近一次追加是不是「整帧兜底」。整帧兜底已经带页脚，收尾不能再补一次。
    last_whole: bool,
}

impl Stitcher {
    pub fn new(first: RgbaImage) -> Self {
        Self {
            prev: first.clone(),
            image: first,
            bands: FixedBands::default(),
            dedup_active: false,
            fixed_footer: 0,
            footer_applied: false,
            last_whole: false,
        }
    }

    pub fn image(&self) -> &RgbaImage {
        &self.image
    }

    pub fn height(&self) -> u32 {
        self.image.height()
    }

    pub fn bands(&self) -> FixedBands {
        self.bands
    }

    /// 当前是否正在做固定页头/页脚去重（供 UI 提示用）。
    pub fn dedup_active(&self) -> bool {
        self.dedup_active
    }

    pub fn push(&mut self, next: &RgbaImage) -> Step {
        if self.prev.dimensions() != next.dimensions() {
            return Step::NoOverlap;
        }
        let h = self.prev.height();
        if h == 0 {
            return Step::NoOverlap;
        }
        if self.prev.as_raw() == next.as_raw() {
            return Step::Unchanged;
        }
        let bands = detect_fixed_bands(&self.prev, next);
        self.bands = bands;
        if bands.any() {
            if let Some(overlap) = find_overlap_with_bands(&self.prev, next, bands) {
                let ct = bands.header.min(h);
                let cb = h.saturating_sub(bands.footer);
                let content_h = cb.saturating_sub(ct);
                if overlap >= content_h {
                    self.prev = next.clone();
                    return Step::Unchanged;
                }
                if !self.dedup_active {
                    // 第一帧此时还带着页脚；只在画面仍是「第一帧原样」时裁剪，
                    // 避免早先整帧回退已经追加过内容后误裁真实图片。
                    if self.image.height() == h && bands.footer > 0 {
                        self.image = image::imageops::crop_imm(
                            &self.image,
                            0,
                            0,
                            self.image.width(),
                            h - bands.footer,
                        )
                        .to_image();
                        self.fixed_footer = bands.footer;
                    } else if self.image.height() == h {
                        self.fixed_footer = 0;
                    }
                    self.dedup_active = true;
                } else if bands.footer > 0 && !self.footer_applied {
                    self.fixed_footer = self.fixed_footer.max(bands.footer);
                }
                let from = ct + overlap;
                let rows = cb.saturating_sub(from);
                if rows == 0 {
                    self.prev = next.clone();
                    return Step::Unchanged;
                }
                self.append_rows(next, from, rows);
                self.prev = next.clone();
                self.last_whole = false;
                return Step::Appended(rows);
            }
        }
        let Some(overlap) = find_overlap(&self.prev, next) else {
            return Step::NoOverlap;
        };
        if overlap >= h {
            self.prev = next.clone();
            return Step::Unchanged;
        }
        let added = h - overlap;
        // 前 overlap 行是上一帧已有的内容；从 next 的 overlap 行开始才是新内容。
        self.append_rows(next, overlap, added);
        self.prev = next.clone();
        self.last_whole = false;
        Step::Appended(added)
    }

    /// 重叠不足时的兜底：整帧接上去，宁可重复一屏也不丢内容。
    pub fn append_whole(&mut self, next: &RgbaImage) {
        self.append_rows(next, 0, next.height());
        self.prev = next.clone();
        self.last_whole = true;
    }

    /// 收尾：把固定页脚接回长图最底部一次。
    pub fn into_finished(mut self) -> RgbaImage {
        if self.dedup_active
            && self.fixed_footer > 0
            && !self.footer_applied
            && !self.last_whole
        {
            let h = self.prev.height();
            let footer = self.fixed_footer.min(h);
            if footer > 0 {
                self.append_rows(&self.prev.clone(), h - footer, footer);
                self.footer_applied = true;
            }
        }
        self.image
    }

    fn append_rows(&mut self, src: &RgbaImage, from_row: u32, rows: u32) {
        if rows == 0 {
            return;
        }
        let w = self.image.width().min(src.width());
        let from_row = from_row.min(src.height());
        let rows = rows.min(src.height().saturating_sub(from_row));
        if w == 0 || rows == 0 {
            return;
        }
        let strip = image::imageops::crop_imm(src, 0, from_row, w, rows).to_image();
        let mut out = RgbaImage::new(w, self.image.height() + rows);
        image::imageops::overlay(&mut out, &self.image, 0, 0);
        image::imageops::overlay(&mut out, &strip, 0, self.image.height() as i64);
        self.image = out;
    }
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

    // ---------- 固定页头 / 页脚去重 ----------

    const W: u32 = 32;

    fn fill_row(img: &mut RgbaImage, y: u32, gray: u8) {
        for x in 0..W {
            img.put_pixel(x, y, Rgba([gray, gray, gray, 255]));
        }
    }

    /// 滚动源图：每一行的灰度唯一，便于逐行核对。
    fn scroll_source(height: u32) -> RgbaImage {
        let mut img = RgbaImage::new(W, height);
        for y in 0..height {
            fill_row(&mut img, y, (10 + y).min(255) as u8);
        }
        img
    }

    /// 一帧 = 固定页头 + 源图的一段 + 固定页脚。
    fn framed(source: &RgbaImage, offset: u32, header: u32, footer: u32, h: u32) -> RgbaImage {
        let mut img = RgbaImage::new(W, h);
        for y in 0..header {
            fill_row(&mut img, y, 3);
        }
        let content_h = h.saturating_sub(header + footer);
        for y in 0..content_h {
            let src_y = (offset + y).min(source.height().saturating_sub(1));
            for x in 0..W {
                img.put_pixel(x, header + y, *source.get_pixel(x, src_y));
            }
        }
        for y in 0..footer {
            fill_row(&mut img, h - 1 - y, 2);
        }
        img
    }

    #[test]
    fn detects_fixed_header_and_footer_bands() {
        let src = scroll_source(300);
        let prev = framed(&src, 0, 12, 6, 100);
        let next = framed(&src, 40, 12, 6, 100);
        assert_eq!(
            detect_fixed_bands(&prev, &next),
            FixedBands {
                header: 12,
                footer: 6
            }
        );
    }

    #[test]
    fn overlap_is_measured_inside_content_only() {
        let src = scroll_source(300);
        let prev = framed(&src, 0, 12, 6, 100);
        let next = framed(&src, 40, 12, 6, 100);
        let bands = detect_fixed_bands(&prev, &next);
        assert_eq!(find_overlap_with_bands(&prev, &next, bands), Some(42));
    }

    #[test]
    fn fixed_bands_are_stitched_once() {
        let src = scroll_source(300);
        let first = framed(&src, 0, 12, 6, 100);
        let second = framed(&src, 40, 12, 6, 100);
        let mut stitcher = Stitcher::new(first);
        match stitcher.push(&second) {
            Step::Appended(added) => assert_eq!(added, 40),
            _ => panic!("expected appended content"),
        }
        assert!(stitcher.dedup_active());
        assert_eq!(stitcher.bands(), FixedBands {
            header: 12,
            footer: 6
        });
        let out = stitcher.into_finished();
        // 12 行页头 + 122 行源内容 + 6 行页脚，页头/页脚各只出现一次。
        assert_eq!(out.height(), 12 + 122 + 6);
        for y in 0..12 {
            assert_eq!(out.get_pixel(0, y)[0], 3, "header row {y}");
        }
        for y in 0..122 {
            assert_eq!(
                out.get_pixel(0, 12 + y)[0],
                (10 + y).min(255) as u8,
                "content row {y}"
            );
        }
        for y in 0..6 {
            assert_eq!(out.get_pixel(0, 134 + y)[0], 2, "footer row {y}");
        }
    }

    #[test]
    fn without_fixed_bands_behavior_matches_plain_step() {
        let src = scroll_source(300);
        let prev = framed(&src, 0, 0, 0, 100);
        let next = framed(&src, 40, 0, 0, 100);
        assert_eq!(detect_fixed_bands(&prev, &next), FixedBands::default());
        let mut stitcher = Stitcher::new(prev.clone());
        match stitcher.push(&next.clone()) {
            Step::Appended(added) => assert_eq!(added, 40),
            _ => panic!("expected appended content"),
        }
        assert!(!stitcher.dedup_active());
        // 普通重叠拼接：直接接 next 末尾 40 行，内容与源图 0..140 一致。
        let out = stitcher.into_finished();
        assert_eq!(out.height(), 140);
        for y in 0..140 {
            assert_eq!(out.get_pixel(0, y)[0], (10 + y) as u8, "row {y}");
        }
        match step(&prev, &next) {
            Step::Appended(added) => assert_eq!(added, 40),
            _ => panic!("plain step should also append"),
        }
    }

    #[test]
    fn fixed_footer_only_is_deduped_once() {
        let src = scroll_source(300);
        let first = framed(&src, 0, 0, 6, 100);
        let second = framed(&src, 40, 0, 6, 100);
        let mut stitcher = Stitcher::new(first);
        match stitcher.push(&second) {
            Step::Appended(added) => assert_eq!(added, 40),
            _ => panic!("expected appended content"),
        }
        let out = stitcher.into_finished();
        assert_eq!(out.height(), 94 + 40 + 6);
        for y in 0..6 {
            assert_eq!(out.get_pixel(0, 134 + y)[0], 2, "footer row {y}");
        }
    }

    #[test]
    fn identical_framed_frames_are_unchanged() {
        let src = scroll_source(100);
        let frame = framed(&src, 0, 12, 6, 100);
        let mut stitcher = Stitcher::new(frame.clone());
        assert!(matches!(stitcher.push(&frame), Step::Unchanged));
    }

    #[test]
    fn unrelated_frames_still_report_no_overlap() {
        let a = gradient(0, 50);
        let mut b = RgbaImage::new(32, 50);
        for y in 0..50 {
            for x in 0..32 {
                b.put_pixel(x, y, Rgba([((x * 7 + y * 13) % 255) as u8, 0, 0, 255]));
            }
        }
        let mut stitcher = Stitcher::new(a);
        assert!(matches!(stitcher.push(&b), Step::NoOverlap));
    }
}