// Source: core/src/mindustry/ui/Fonts.java
//! Native rasterization of the exact font files shipped by Mindustry.
use ab_glyph::{Font, FontArc, GlyphId, PxScale, ScaleFont, point};
use mindustry::graphics::draw::FontKind;
use std::{
    fs,
    io::{self, Read},
    path::Path,
};

pub struct Fonts {
    default: FontArc,
    icon: FontArc,
    tech: FontArc,
    monospace: FontArc,
    logic: FontArc,
}
pub struct RasterGlyph {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub offset: [f32; 2],
    pub advance: f32,
}

impl mindustry::ui::element::TextMetrics for Fonts {
    fn width(&self, text: &str, font: FontKind, scale: f32) -> f32 {
        let size = font_size(font) * scale;
        let chars = crate::renderer::markup(text, mindustry::arc::graphics::Color::WHITE);
        let mut width = 0.0_f32;
        let mut max = 0.0_f32;
        let mut previous = None;
        for (ch, _) in chars {
            if ch == '\n' {
                max = max.max(width);
                width = 0.0;
                previous = None;
                continue;
            }
            if let Some(prev) = previous {
                width += self.kern(font, prev, ch, size);
            }
            width += self.advance(font, ch, size);
            previous = Some(ch);
        }
        max.max(width)
    }
    fn line_height(&self, font: FontKind, scale: f32) -> f32 {
        Fonts::line_height(self, font, font_size(font) * scale)
    }
    fn wrapped_height(&self, text: &str, font: FontKind, scale: f32, width: f32) -> f32 {
        let size = font_size(font) * scale;
        let chars = crate::renderer::markup(text, mindustry::arc::graphics::Color::WHITE);
        let mut lines = 1;
        let mut line = 0.0_f32;
        let mut word = 0.0_f32;
        let mut previous = None;
        for (ch, _) in chars {
            if ch == '\n' {
                lines += 1;
                line = 0.0;
                word = 0.0;
                previous = None;
                continue;
            }
            let advance = self.advance(font, ch, size)
                + previous.map_or(0.0, |prev| self.kern(font, prev, ch, size));
            if ch.is_whitespace() {
                word = 0.0;
            } else {
                word += advance;
            }
            if line + advance > width && line > 0.0 {
                lines += 1;
                line = if word < width { word } else { advance };
            } else {
                line += advance;
            }
            previous = Some(ch);
        }
        lines as f32 * Fonts::line_height(self, font, size)
    }
}
fn font_size(kind: FontKind) -> f32 {
    match kind {
        FontKind::Icon => 30.0,
        FontKind::Logic | FontKind::Monospace => 16.0,
        _ => 18.0,
    }
}

impl Fonts {
    pub fn load(assets: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            default: FontArc::try_from_vec(decode_woff(&fs::read(
                assets.join("fonts/font.woff"),
            )?)?)?,
            icon: FontArc::try_from_vec(fs::read(assets.join("fonts/icon.ttf"))?)?,
            tech: FontArc::try_from_vec(fs::read(assets.join("fonts/tech.ttf"))?)?,
            monospace: FontArc::try_from_vec(decode_woff(&fs::read(
                assets.join("fonts/monospace.woff"),
            )?)?)?,
            logic: FontArc::try_from_vec(fs::read(assets.join("fonts/logic.ttf"))?)?,
        })
    }
    fn font(&self, kind: FontKind) -> &FontArc {
        match kind {
            FontKind::Default | FontKind::Outline => &self.default,
            FontKind::Icon => &self.icon,
            FontKind::Tech => &self.tech,
            FontKind::Monospace => &self.monospace,
            FontKind::Logic => &self.logic,
        }
    }
    pub fn glyph_id(&self, kind: FontKind, ch: char) -> GlyphId {
        self.font(kind).glyph_id(ch)
    }
    pub fn line_height(&self, kind: FontKind, size: f32) -> f32 {
        let f = self.font(kind).as_scaled(PxScale::from(size));
        f.height() + f.line_gap()
    }
    pub fn ascent(&self, kind: FontKind, size: f32) -> f32 {
        self.font(kind).as_scaled(PxScale::from(size)).ascent()
    }
    pub fn advance(&self, kind: FontKind, ch: char, size: f32) -> f32 {
        self.font(kind)
            .as_scaled(PxScale::from(size))
            .h_advance(self.glyph_id(kind, ch))
    }
    pub fn kern(&self, kind: FontKind, a: char, b: char, size: f32) -> f32 {
        self.font(kind)
            .as_scaled(PxScale::from(size))
            .kern(self.glyph_id(kind, a), self.glyph_id(kind, b))
    }
    pub fn rasterize(&self, kind: FontKind, ch: char, size: f32) -> RasterGlyph {
        let font = self.font(kind);
        let scaled = font.as_scaled(PxScale::from(size));
        let glyph = scaled.scaled_glyph(ch);
        let advance = scaled.h_advance(glyph.id);
        let Some(outlined) = font.outline_glyph(glyph) else {
            return RasterGlyph {
                pixels: Vec::new(),
                width: 0,
                height: 0,
                offset: [0.0; 2],
                advance,
            };
        };
        let bounds = outlined.px_bounds();
        let width = bounds.width() as u32;
        let height = bounds.height() as u32;
        let mut pixels = vec![255; (width * height * 4) as usize];
        outlined.draw(|x, y, coverage| {
            pixels[((y * width + x) * 4 + 3) as usize] = (coverage * 255.0) as u8;
        });
        let offset = point(bounds.min.x, bounds.min.y);
        RasterGlyph {
            pixels,
            width,
            height,
            offset: [offset.x, offset.y],
            advance,
        }
    }
}

/// Reconstructs the SFNT table directory from WOFF1 without changing font data.
fn decode_woff(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    if bytes.len() < 44 || &bytes[..4] != b"wOFF" {
        return Err(invalid("Expected a WOFF1 font"));
    }
    let u16_at = |offset| u16::from_be_bytes(bytes[offset..offset + 2].try_into().unwrap());
    let u32_at = |offset| u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap());
    let count = u16_at(12) as usize;
    let size = u32_at(16) as usize;
    if bytes.len() < 44 + 20 * count {
        return Err(invalid("Truncated WOFF table directory"));
    }
    let mut result = vec![0u8; size];
    result[..4].copy_from_slice(&bytes[4..8]);
    result[4..6].copy_from_slice(&(count as u16).to_be_bytes());
    let selector = count.ilog2() as u16;
    let search_range = (1u16 << selector) * 16;
    result[6..8].copy_from_slice(&search_range.to_be_bytes());
    result[8..10].copy_from_slice(&selector.to_be_bytes());
    result[10..12].copy_from_slice(&((count as u16) * 16 - search_range).to_be_bytes());
    let mut output = 12 + 16 * count;
    for index in 0..count {
        let source = 44 + index * 20;
        let target = 12 + index * 16;
        let offset = u32_at(source + 4) as usize;
        let compressed = u32_at(source + 8) as usize;
        let original = u32_at(source + 12) as usize;
        if offset + compressed > bytes.len() || output + original > result.len() {
            return Err(invalid("WOFF table outside file"));
        }
        result[target..target + 4].copy_from_slice(&bytes[source..source + 4]);
        result[target + 4..target + 8].copy_from_slice(&bytes[source + 16..source + 20]);
        result[target + 8..target + 12].copy_from_slice(&(output as u32).to_be_bytes());
        result[target + 12..target + 16].copy_from_slice(&(original as u32).to_be_bytes());
        if compressed == original {
            result[output..output + original].copy_from_slice(&bytes[offset..offset + compressed]);
        } else {
            let mut zlib = flate2::read::ZlibDecoder::new(&bytes[offset..offset + compressed]);
            zlib.read_exact(&mut result[output..output + original])?;
        }
        output = (output + original + 3) & !3;
    }
    Ok(result)
}
