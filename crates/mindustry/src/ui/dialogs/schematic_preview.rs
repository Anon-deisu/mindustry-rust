// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java (SchematicImage)
use crate::{
    game::SchematicHandle,
    graphics::{
        Pal,
        draw::{DrawList, RawVertex, TextureBinding},
    },
    ui::element::{Bounds, WHITE},
};

/// The image widget owns no schematic or preview cache. The renderer supplied by
/// the desktop draws the canonical schematic using its block-plan renderer.
pub struct SchematicImage {
    pub scaling: f32,
    pub thickness: f32,
    pub border_color: crate::arc::graphics::Color,
}

impl Default for SchematicImage {
    fn default() -> Self {
        Self {
            scaling: 16.0,
            thickness: 4.0,
            border_color: Pal::GRAY,
        }
    }
}

impl SchematicImage {
    pub const BACKGROUND: &'static str = "sprites/schematic-background.png";

    pub fn draw(
        &self,
        list: &mut DrawList,
        schematic: &SchematicHandle,
        bounds: Bounds,
        scale: f32,
        hovered: bool,
        render: &mut impl FnMut(&SchematicHandle, &mut DrawList, Bounds),
    ) {
        list.color = WHITE;
        let [x, y, width, height] = bounds.rect();
        let u = width / self.scaling;
        let v = height / self.scaling;
        let vertex = |position, uv| RawVertex {
            position,
            color: WHITE,
            uv,
            mix: list.mix,
        };
        list.raw_texture_quad(
            TextureBinding::Standalone(Self::BACKGROUND.into()),
            [
                vertex([x, y], [0.0, v]),
                vertex([x + width, y], [u, v]),
                vertex([x + width, y + height], [u, 0.0]),
                vertex([x, y + height], [0.0, 0.0]),
            ],
            false,
        );
        render(schematic, list, bounds);
        list.color = if hovered {
            Pal::ACCENT
        } else {
            self.border_color
        };
        // Lines.rect uses four inward Fill.crect strips, not centered line caps.
        let stroke = self.thickness * scale;
        list.rect(x, y, width, stroke);
        list.rect(x, y + height, width, -stroke);
        list.rect(x + width, y, -stroke, height);
        list.rect(x, y, stroke, height);
        list.color = WHITE;
    }
}
