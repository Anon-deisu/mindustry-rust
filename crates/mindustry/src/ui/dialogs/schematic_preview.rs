// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java (SchematicImage)
use crate::{
    game::Schematic,
    graphics::{Pal, draw::{DrawList, Primitive}},
    ui::element::{Bounds, WHITE},
};

pub const SCHEMATIC_BACKGROUND: &str = "sprites/schematic-background.png";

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
    pub fn draw(
        &self,
        list: &mut DrawList,
        schematic: &Schematic,
        bounds: Bounds,
        scale: f32,
        hovered: bool,
        render: &mut impl FnMut(&Schematic, &mut DrawList, Bounds),
    ) {
        let [x, y, width, height] = bounds.rect();
        list.color = WHITE;
        list.push(Primitive::TextureSprite {
            texture_path: SCHEMATIC_BACKGROUND.into(),
            center: [x + width / 2.0, y + height / 2.0],
            size: [width, height],
            uv: [0.0, 0.0, width / self.scaling, height / self.scaling],
            rotation: 0.0,
        });
        let z = list.z;
        render(schematic, list, bounds);
        list.z = z;
        list.color = if hovered {
            Pal::ACCENT
        } else {
            self.border_color
        };
        // Arc Lines.rect keeps all four strips inside the image.
        let stroke = self.thickness * scale;
        list.rect(x, y, width, stroke);
        list.rect(x, y + height - stroke, width, stroke);
        list.rect(x + width - stroke, y, stroke, height);
        list.rect(x, y, stroke, height);
        list.reset();
    }
}
