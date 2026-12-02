//! Geometry shared by the native Arc scene element ports.

use crate::arc::graphics::Color;
use crate::graphics::draw::FontKind;

/// Glyph measurements supplied by the same font backend that executes DrawList text.
pub trait TextMetrics {
    fn width(&self, text: &str, font: FontKind, scale: f32) -> f32;
    fn line_height(&self, font: FontKind, scale: f32) -> f32;
    fn wrapped_height(&self, text: &str, font: FontKind, scale: f32, width: f32) -> f32;
}

pub const WHITE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Bounds {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }
    pub fn rect(self) -> [f32; 4] {
        [self.x, self.y, self.width, self.height]
    }
}

pub fn rgba(hex: u32) -> Color {
    Color {
        r: ((hex >> 24) & 255) as f32 / 255.0,
        g: ((hex >> 16) & 255) as f32 / 255.0,
        b: ((hex >> 8) & 255) as f32 / 255.0,
        a: (hex & 255) as f32 / 255.0,
    }
}

pub fn alpha(mut color: Color, value: f32) -> Color {
    color.a = value;
    color
}

pub fn lerp_color(from: Color, to: Color, value: f32) -> Color {
    Color {
        r: from.r + (to.r - from.r) * value,
        g: from.g + (to.g - from.g) * value,
        b: from.b + (to.b - from.b) * value,
        a: from.a + (to.a - from.a) * value,
    }
}
