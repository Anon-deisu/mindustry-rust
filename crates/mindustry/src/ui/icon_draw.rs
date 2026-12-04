//! Standalone UI images use `Fonts.getGlyph`, not a font baseline.
// Source: core/src/mindustry/ui/Fonts.java (getGlyph)
use crate::graphics::draw::{DrawList, FontKind};

/// Draws the native glyph bitmap at the center of its Image layout box.
/// The icon font is rasterized at the UI scale already; cell size does not
/// rescale Fonts.getGlyph's bitmap. Inline glyphs remain ordinary text.
pub fn centered(list: &mut DrawList, character: char, center: [f32; 2]) {
    centered_font(list, character, FontKind::Icon, center);
}

/// Small generated icons use Fonts.def, while normal icons use Fonts.icon.
pub fn centered_font(list: &mut DrawList, character: char, font: FontKind, center: [f32; 2]) {
    list.glyph_drawable(character, font, [center[0], center[1], 0.0, 0.0]);
}
