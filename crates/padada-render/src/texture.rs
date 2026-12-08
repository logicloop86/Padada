//! egui 纹理的 CPU 侧存储。

use std::collections::HashMap;

use egui::{Color32, ImageData, TexturesDelta, TextureId};

/// 一张 CPU 纹理（premultiplied RGBA）。
pub struct Texture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Color32>,
}

impl Texture {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![Color32::TRANSPARENT; width * height],
        }
    }

    #[inline]
    pub fn texel(&self, x: usize, y: usize) -> Color32 {
        self.pixels[y * self.width + x]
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
                        self.map.insert(
                            *id,
                            Texture {
                                width: img.size[0],
                                height: img.size[1],
                                pixels: img.pixels.clone(),
                            },
                        );
                    }
                    Some([px, py]) => {
                        let tex = self
                            .map
                            .entry(*id)
                            .or_insert_with(|| Texture::new(img.size[0] + px, img.size[1] + py));
                        // 字体图集增长时，可能先给一小块再给大块；保证尺寸够。
                        if tex.width < px + img.size[0] || tex.height < py + img.size[1] {
                            let w = (px + img.size[0]).max(tex.width);
                            let h = (py + img.size[1]).max(tex.height);
                            let mut next = Texture::new(w, h);
                            for y in 0..tex.height {
                                let src = &tex.pixels[y * tex.width..(y + 1) * tex.width];
                                next.pixels[y * w..y * w + tex.width].copy_from_slice(src);
                            }
                            *tex = next;
                        }
                        for y in 0..img.size[1] {
                            let dst = (py + y) * tex.width + px;
                            let src = &img.pixels[y * img.size[0]..(y + 1) * img.size[0]];
                            tex.pixels[dst..dst + img.size[0]].copy_from_slice(src);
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

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}
