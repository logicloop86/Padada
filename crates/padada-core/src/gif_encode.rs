//! GIF 编码：帧序列 -> .gif。纯 CPU，后台线程调用。

use std::path::Path;

use image::{imageops, RgbaImage};

/// 单帧延迟（1/100 秒）：GIF 的 delay 单位是 10ms。
pub fn frame_delay_cs(fps: u32) -> u16 {
    ((100.0 / fps.clamp(1, 50) as f32).round() as u16).max(2)
}

/// 等比缩到最长边 <= max_side；不放大。
pub fn fit_max_side(img: &RgbaImage, max_side: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let longest = w.max(h);
    if max_side == 0 || longest <= max_side {
        return img.clone();
    }
    let scale = max_side as f32 / longest as f32;
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    imageops::resize(img, nw, nh, imageops::FilterType::Triangle)
}

/// 把 RGBA 帧编码成 GIF；空帧返回错误。
pub fn save_gif(frames: &[RgbaImage], fps: u32, path: &Path) -> Result<(), String> {
    if frames.is_empty() {
        return Err("没有抓到任何帧".to_owned());
    }
    let (w, h) = frames[0].dimensions();
    if w == 0 || h == 0 {
        return Err("帧尺寸为 0".to_owned());
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = gif::Encoder::new(
        std::io::BufWriter::new(file),
        w.min(u16::MAX as u32) as u16,
        h.min(u16::MAX as u32) as u16,
        &[],
    )
    .map_err(|e| e.to_string())?;
    enc.set_repeat(gif::Repeat::Infinite).map_err(|e| e.to_string())?;
    let delay = frame_delay_cs(fps);
    for img in frames {
        let (fw, fh) = img.dimensions();
        if (fw, fh) != (w, h) {
            continue;
        }
        let mut rgba = img.as_raw().clone();
        let mut frame = gif::Frame::from_rgba_speed(
            w.min(u16::MAX as u32) as u16,
            h.min(u16::MAX as u32) as u16,
            &mut rgba,
            10,
        );
        frame.delay = delay;
        enc.write_frame(&frame).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn frame(c: u8) -> RgbaImage {
        RgbaImage::from_pixel(32, 24, Rgba([c, 20, 30, 255]))
    }

    #[test]
    fn gif_has_frames_dimensions_and_delay() {
        let dir = std::env::temp_dir().join(format!(
            "padada-gif-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.gif");
        save_gif(&[frame(0), frame(80), frame(160)], 10, &path).unwrap();
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::Indexed);
        let mut dec = opts.read_info(std::fs::File::open(&path).unwrap()).unwrap();
        assert_eq!(dec.width(), 32);
        assert_eq!(dec.height(), 24);
        let mut n = 0;
        while let Some(f) = dec.read_next_frame().unwrap() {
            assert_eq!(f.delay, 10);
            n += 1;
        }
        assert_eq!(n, 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_frames_are_rejected_and_fit_preserves_aspect() {
        assert!(save_gif(&[], 10, Path::new("x.gif")).is_err());
        let img = frame(1);
        let big = RgbaImage::from_pixel(1600, 800, Rgba([1, 2, 3, 255]));
        let fit = fit_max_side(&big, 800);
        assert_eq!(fit.dimensions(), (800, 400));
        assert_eq!(fit_max_side(&img, 800).dimensions(), (32, 24));
    }
}
