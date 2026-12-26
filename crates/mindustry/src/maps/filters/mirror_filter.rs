// Source: core/src/mindustry/maps/filters/MirrorFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput};
use crate::{arc::math::Vec2, world::Tiles};

#[derive(Clone, Debug)]
pub struct MirrorFilter {
    pub angle: i32,
    pub rotate: bool,
    pub axis_x: f32,
    pub axis_y: f32,
}

impl Default for MirrorFilter {
    fn default() -> Self {
        Self {
            angle: 45,
            rotate: false,
            axis_x: 0.5,
            axis_y: 0.5,
        }
    }
}

impl MirrorFilter {
    pub fn coord(axis: f32, size: i32) -> f32 {
        if size <= 1 {
            0.0
        } else {
            axis.clamp(0.0, 1.0) * (size as f32 - 1.0)
        }
    }

    pub fn mirror(&self, width: i32, height: i32, point: &mut Vec2, start: Vec2, end: Vec2) {
        if (width != height && self.angle % 90 != 0) || self.rotate {
            point.x = width as f32 - point.x - 1.0;
            point.y = height as f32 - point.y - 1.0;
        } else {
            let (dx, dy) = (end.x - start.x, end.y - start.y);
            let a = (dx * dx - dy * dy) / (dx * dx + dy * dy);
            let b = 2.0 * dx * dy / (dx * dx + dy * dy);
            let (x, y) = (point.x - start.x, point.y - start.y);
            point.x = a * x + b * y + start.x;
            point.y = b * x - a * y + start.y;
        }
    }

    pub fn left(a: Vec2, b: Vec2, c: Vec2) -> bool {
        (b.x - a.x) * (c.y - a.y) > (b.y - a.y) * (c.x - a.x)
    }

    pub fn clip_half_line(vector: &mut Vec2, xmin: f32, ymin: f32, xmax: f32, ymax: f32) {
        let x = if vector.x < 0.0 {
            vector.x / xmin
        } else {
            vector.x / xmax
        };
        let y = if vector.y < 0.0 {
            vector.y / ymin
        } else {
            vector.y / ymax
        };
        let max = if x.is_nan() || y.is_nan() {
            f32::NAN
        } else {
            x.abs().max(y.abs())
        };
        let scale = 1.0 / max;
        vector.x *= scale;
        vector.y *= scale;
    }
}

impl GenerateFilter for MirrorFilter {
    fn apply_tile(&self, input: &mut GenerateInput, tiles: &Tiles, content: &impl FilterContent) {
        let mut direction = Vec2::ZERO;
        direction.trns_exact(self.angle.wrapping_sub(90) as f32, 1.0);
        let (dx, dy) = (direction.x, direction.y);
        let (px, py) = (
            Self::coord(self.axis_x, input.width),
            Self::coord(self.axis_y, input.height),
        );
        let start = Vec2::new(dx + px, dy + py);
        let end = Vec2::new(-dx + px, -dy + py);
        let mut point = Vec2::new(input.x as f32, input.y as f32);
        if !Self::left(start, end, point) {
            self.mirror(input.width, input.height, &mut point, start, end);
            let tile = input.tile(tiles, point.x, point.y);
            input.floor = tile.floor.clone();
            if !content.synthetic(&tile.block) {
                input.block = tile.block.clone();
            }
            input.overlay = tile.overlay.clone();
            input.packed_data =
                GenerateInput::from_tile(tile, input.width, input.height).packed_data;
        }
    }
}
