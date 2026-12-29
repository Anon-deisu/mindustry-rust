//! Geometry shared by the native Arc scene element ports.

use crate::arc::graphics::Color;
use crate::graphics::draw::FontKind;

/// Arc TextField.updateDisplayText's glyph layout. The caller has already projected each
/// Java UTF-16 code unit to a supported BMP glyph (or the source space/password character).
/// `positions` includes the initial zero and one boundary for every projected code unit.
#[derive(Clone, Debug)]
pub struct TextFieldLayout {
    pub positions: Vec<f32>,
    pub font_offset: f32,
    pub cursor_x: f32,
    pub cap_height: f32,
    pub descent: f32,
    pub line_height: f32,
}

/// Glyph measurements supplied by the same font backend that executes DrawList text.
pub trait TextMetrics {
    fn width(&self, text: &str, font: FontKind, scale: f32) -> f32;
    fn line_height(&self, font: FontKind, scale: f32) -> f32;
    fn wrapped_height(&self, text: &str, font: FontKind, scale: f32, width: f32) -> f32;
    fn has_glyph(&self, character: u16, font: FontKind) -> bool;
    fn text_field_layout(&self, text: &[u16], font: FontKind, scale: f32) -> TextFieldLayout;
}

/// Arc GlyphLayout.truncate reserves the suffix advances without its initial
/// bearing, then keeps the original run up to the last fitting glyph position.
pub fn ellipsis(
    text: &str,
    width: f32,
    font: FontKind,
    metrics: &impl TextMetrics,
    scale: f32,
) -> String {
    if metrics.width(text, font, scale) <= width {
        return text.to_owned();
    }
    let suffix = metrics.text_field_layout(&[46; 3], font, scale);
    let target = width - suffix.positions[3];
    let markup = matches!(font, FontKind::Default | FontKind::Outline);
    let mut units = Vec::new();
    let mut boundaries = Vec::new();
    let mut index = 0;
    while index < text.len() {
        let start = index;
        let ch = text[index..].chars().next().unwrap();
        if ch == '[' && markup {
            if text[index..].starts_with("[[") {
                index += 1;
            } else if let Some(len) =
                crate::arc::util::strings::parse_color_markup(text, index + 1, &|name| {
                    crate::arc::graphics::Colors::get(name).is_some()
                })
            {
                index += len + 2;
                continue;
            }
        }
        boundaries.push((units.len(), start));
        units.extend_from_slice(ch.encode_utf16(&mut [0; 2]));
        index += ch.len_utf8();
    }
    let layout = metrics.text_field_layout(&units, font, scale);
    let end = boundaries
        .into_iter()
        .take_while(|(unit, _)| layout.font_offset + layout.positions[*unit] <= target)
        .last()
        .map_or(0, |(_, start)| start);
    format!("{}...", &text[..end])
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
