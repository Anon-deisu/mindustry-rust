// Source: core/src/mindustry/ui/fragments/HudFragment.java:showUnlock
// Source: arc-core/src/arc/scene/ui/layout/Table.java:layout
// Source: arc-core/src/arc/scene/ui/Image.java:layout
//! The retained image table inside HudFragment's unlock notification.
use crate::graphics::draw::{
    DrawList, FontKind, Primitive, TextureRegion, glyph_drawable_rect,
};
use crate::ui::fonts::icon_code;

#[derive(Clone, Debug)]
enum UnlockIcon {
    Content(TextureRegion),
    More,
}

/// The first eight cells retain the original content images. The ninth cell
/// becomes Icon.add, after which showUnlock leaves this table unchanged.
#[derive(Clone, Debug)]
pub struct UnlockNotification {
    icons: Vec<UnlockIcon>,
}

impl UnlockNotification {
    pub fn new(region: TextureRegion) -> Self {
        Self { icons: vec![UnlockIcon::Content(region)] }
    }

    pub fn append(&mut self, region: TextureRegion) -> bool {
        if self.icons.len() > 8 {
            return false;
        }
        self.icons.push(if self.icons.len() < 8 {
            UnlockIcon::Content(region)
        } else {
            UnlockIcon::More
        });
        true
    }

    /// Only the inner Table's preferred size. Its enclosing notification adds
    /// margin12, padRight8 and the ordinary, unwrapped "unlocked" label.
    pub fn preferred_size(&self, scale: f32) -> [f32; 2] {
        let columns = self.icons.len().min(3);
        let rows = self.icons.len().div_ceil(3);
        let step = (48.0 / columns as f32 + 4.0) * scale;
        [columns as f32 * step, rows as f32 * step]
    }

    /// Draws in the original Table's top-to-bottom, left-to-right cell order.
    /// The caller owns panel position, animation, color and label rendering.
    pub fn draw(&self, list: &mut DrawList, bottom_left: [f32; 2], scale: f32) {
        let columns = self.icons.len().min(3);
        let cell_size = 48.0 / columns as f32 * scale;
        let step = cell_size + 4.0 * scale;
        let height = self.preferred_size(scale)[1];
        for (index, icon) in self.icons.iter().enumerate() {
            // Arc Table.round is enabled. It rounds cell coordinates locally
            // before Image.layout applies its own centered-offset truncation.
            let x = (index % 3) as f32 * step + 2.0 * scale;
            let top = (index / 3) as f32 * step + 2.0 * scale;
            let bounds = [
                bottom_left[0] + x.round(),
                bottom_left[1] + height - top.round() - cell_size.round(),
                cell_size.round(),
                cell_size.round(),
            ];
            match icon {
                UnlockIcon::Content(region) => {
                    let rect = glyph_drawable_rect(
                        bounds, [region.width * scale, region.height * scale], true,
                    );
                    draw_content_icon(list, region, rect);
                }
                // Image(Icon.add) uses Scaling.stretch, while Fonts.getGlyph's
                // Drawable centers its native glyph without resizing it.
                UnlockIcon::More => {
                    list.glyph_drawable(icon_code("add").unwrap(), FontKind::Icon, bounds);
                }
            }
        }
    }
}

pub(crate) fn draw_content_icon(list: &mut DrawList, region: &TextureRegion, rect: [f32; 4]) {
    let [x, y, width, height] = rect;
    if let Some(native) = &region.native {
        let [u, v, u2, v2] = native.uv;
        let color = list.color.to_float_bits();
        let mix = list.mix.to_float_bits();
        list.push(Primitive::RawTextureVertices {
            texture: native.texture.clone(),
            vertices: vec![
                x, y, color, u, v2, mix,
                x + width, y, color, u2, v2, mix,
                x + width, y + height, color, u2, v, mix,
                x, y + height, color, u, v, mix,
            ],
        });
    } else {
        list.sprite(&region.name, x + width / 2.0, y + height / 2.0, width, height, 0.0);
    }
}
