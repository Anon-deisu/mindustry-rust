// Source: core/src/mindustry/ui/BorderImage.java
use super::element::{Bounds, WHITE};
use crate::{
    arc::graphics::Color,
    graphics::{
        Pal,
        draw::{DrawList, glyph_drawable_rect},
    },
};

pub(crate) struct BorderImage {
    pub bounds: Bounds,
    pub color: Color,
    pub thickness: f32,
    pub pad: f32,
}

impl BorderImage {
    pub fn fit(cell: Bounds, width: f32, height: f32, thickness: f32) -> Self {
        // Arc Image.layout truncates the centered offsets in the cell's local coordinates.
        let [x, y, w, h] = glyph_drawable_rect(cell.rect(), [width, height], true);
        Self {
            bounds: Bounds::new(x, y, w, h),
            color: Pal::GRAY,
            thickness,
            pad: 0.0,
        }
    }

    pub fn draw(&self, list: &mut DrawList, region: &str) {
        let b = self.bounds;
        list.color = WHITE;
        list.sprite(
            region,
            b.x + b.width / 2.0,
            b.y + b.height / 2.0,
            b.width,
            b.height,
            0.0,
        );
        self.draw_border(list);
    }

    pub fn draw_border(&self, list: &mut DrawList) {
        let x = self.bounds.x - self.pad;
        let y = self.bounds.y - self.pad;
        let w = self.bounds.width + 2.0 * self.pad;
        let h = self.bounds.height + 2.0 * self.pad;
        let stroke = self.thickness;
        // Arc Lines.rect fills four strips inside the padded image bounds.
        list.color = self.color;
        list.rect(x, y, w, stroke);
        list.rect(x, y + h - stroke, w, stroke);
        list.rect(x + w - stroke, y, stroke, h);
        list.rect(x, y, stroke, h);
        list.color = WHITE;
    }
}
