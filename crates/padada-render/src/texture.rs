//! egui 纹理的 CPU 侧存储。
//!
//! 整图更新直接共享 egui 的 Arc<ColorImage>，不再复制一份像素：
//! 4K 冻结帧能省 23.6MB，也省掉上传时的整块拷贝。

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, ColorImage, ImageData, TextureId, TexturesDelta};

/// 一张 CPU 纹理（premultiplied RGBA）。
pub struct Texture {
    pub width: usize,
    pub height: usize,
    image: Arc<ColorImage>,
    options: egui::TextureOptions,
}

impl Texture {
    fn from_image(image: Arc<ColorImage>) -> Self {
        Self {
            width: image.size[0],
            height: image.size[1],
            image,
            options: egui::TextureOptions::LINEAR,
        }
    }

    fn new(width: usize, height: usize) -> Self {
        Self::from_image(Arc::new(ColorImage::new(
            [width, height],
            vec![Color32::TRANSPARENT; width * height],
        )))
    }

    #[inline]
    pub fn texel(&self, x: usize, y: usize) -> Color32 {
        self.image.pixels[y * self.width + x]
    }

    #[inline]
    pub fn pixels(&self) -> &[Color32] {
        &self.image.pixels
    }

    /// 只有局部更新（字体图集增长等）才会走到：共享中的 Arc 会在这里复制一次。
    fn pixels_mut(&mut self) -> &mut [Color32] {
        Arc::make_mut(&mut self.image).pixels.as_mut_slice()
    }
}

/// 所有 egui 纹理的 CPU 副本。
#[derive(Default)]
pub struct TextureStore {
    map: HashMap<TextureId, Texture>,
}

impl TextureStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 应用一帧的纹理增量（整图或局部更新）。
    pub fn apply(&mut self, delta: &TexturesDelta) {
        for (id, deltas) in &delta.set {
            for d in deltas {
                let ImageData::Color(img) = &d.image;
                match d.pos {
                    None => {
                        // 整图：和 egui 共用同一份像素，零拷贝。
                        let mut tex = Texture::from_image(img.clone());
                        tex.options = d.options;
                        self.map.insert(*id, tex);
                    }
                    Some([px, py]) => {
                        let need_w = px + img.size[0];
                        let need_h = py + img.size[1];
                        let tex = self
                            .map
                            .entry(*id)
                            .or_insert_with(|| Texture::new(need_w, need_h));
                        // 字体图集增长时，可能先给一小块再给大块；保证尺寸够。
                        if tex.width < need_w || tex.height < need_h {
                            let w = need_w.max(tex.width);
                            let h = need_h.max(tex.height);
                            let mut image = ColorImage::new([w, h], vec![Color32::TRANSPARENT; w * h]);
                            for y in 0..tex.height {
                                let src = &tex.pixels()[y * tex.width..(y + 1) * tex.width];
                                image.pixels[y * w..y * w + tex.width].copy_from_slice(src);
                            }
                            *tex = Texture::from_image(Arc::new(image));
                        }
                        tex.options = d.options;
                        let width = tex.width;
                        let data = tex.pixels_mut();
                        for y in 0..img.size[1] {
                            let dst = (py + y) * width + px;
                            let src = &img.pixels[y * img.size[0]..(y + 1) * img.size[0]];
                            data[dst..dst + img.size[0]].copy_from_slice(src);
                        }
                    }
                }
            }
        }
        for id in &delta.free {
            self.map.remove(id);
        }
    }

    pub fn get(&self, id: TextureId) -> Option<&Texture> {
        self.map.get(&id)
    }

    /// Share the live images when a new presentation backend takes over.
    pub fn snapshot(&self) -> impl Iterator<Item = (TextureId, egui::epaint::ImageDelta)> + '_ {
        self.map.iter().map(|(&id, tex)| {
            (id, egui::epaint::ImageDelta::full(tex.image.clone(), tex.options))
        })
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}
