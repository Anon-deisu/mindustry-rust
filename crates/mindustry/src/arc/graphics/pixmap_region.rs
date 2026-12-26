// Source: Arc/arc-core/src/arc/graphics/g2d/PixmapRegion.java
// Source: Arc/arc-core/src/arc/graphics/Pixmaps.java (crop)
use crate::{arc::graphics::Color, graphics::unit_icons::RgbaImage};

/// A non-owning rectangle over the pixels of a Pixmap-compatible RGBA image.
#[derive(Clone, Copy, Debug)]
pub struct PixmapRegion<'a> {
    pixmap: &'a RgbaImage,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl<'a> PixmapRegion<'a> {
    pub fn new(pixmap: &'a RgbaImage) -> Self {
        Self::with_bounds(pixmap, 0, 0, pixmap.width, pixmap.height)
    }

    pub fn with_bounds(pixmap: &'a RgbaImage, x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            pixmap,
            x,
            y,
            width,
            height,
        }
    }

    pub fn set(
        &mut self,
        pixmap: &'a RgbaImage,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> &mut Self {
        self.pixmap = pixmap;
        self.x = x;
        self.y = y;
        self.width = width;
        self.height = height;
        self
    }

    pub fn set_full(&mut self, pixmap: &'a RgbaImage) -> &mut Self {
        self.set(pixmap, 0, 0, pixmap.width, pixmap.height)
    }

    pub fn pixmap(&self) -> &'a RgbaImage {
        self.pixmap
    }

    /// RGBA byte channels at a region-local coordinate. Out-of-range reads
    /// return transparent black, matching Pixmap.get.
    pub fn get(&self, x: i32, y: i32) -> [u8; 4] {
        self.pixmap.get(self.x + x, self.y + y)
    }

    fn byte_offset(&self, x: i32, y: i32) -> usize {
        ((self.x + x + (self.y + y) * self.pixmap.width as i32) * 4) as usize
    }

    /// Raw reads address the backing pixmap, not the region's clipped rectangle.
    pub fn get_raw(&self, x: i32, y: i32) -> [u8; 4] {
        let offset = self.byte_offset(x, y);
        self.pixmap.pixels[offset..offset + 4].try_into().unwrap()
    }

    pub fn get_alpha(&self, x: i32, y: i32) -> u8 {
        self.pixmap.pixels[self.byte_offset(x, y) + 3]
    }

    pub fn get_with_color(&self, x: i32, y: i32, color: &mut Color) -> [u8; 4] {
        let rgba = self.get(x, y);
        *color = Color::rgba8888(u32::from_be_bytes(rgba));
        rgba
    }

    pub fn crop(&self) -> RgbaImage {
        self.pixmap.crop(self.x, self.y, self.width, self.height)
    }

    pub fn crop_rect(&self, x: i32, y: i32, width: u32, height: u32) -> RgbaImage {
        self.pixmap.crop(self.x + x, self.y + y, width, height)
    }
}
