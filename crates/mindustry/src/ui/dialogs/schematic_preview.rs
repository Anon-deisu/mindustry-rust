// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java (SchematicImage)
use crate::{
    game::Schematic,
    graphics::{Pal, draw::DrawList},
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
    pub fn draw(
        &self,
        list: &mut DrawList,
        schematic: &Schematic,
        bounds: Bounds,
        scale: f32,
        hovered: bool,
        render: &mut impl FnMut(&Schematic, &mut DrawList, Bounds),
    ) {
        list.push_clip(bounds.rect());
        list.color = WHITE;
        let columns = (bounds.width / self.scaling).ceil() as usize;
        let rows = (bounds.height / self.scaling).ceil() as usize;
        for y in 0..rows {
            for x in 0..columns {
                list.sprite(
                    "schematic-background",
                    bounds.x + (x as f32 + 0.5) * self.scaling,
                    bounds.y + (y as f32 + 0.5) * self.scaling,
                    self.scaling,
                    self.scaling,
                    0.0,
                );
            }
        }
        let z = list.z;
        render(schematic, list, bounds);
        list.z = z;
        list.pop_clip();
        list.color = if hovered {
            Pal::ACCENT
        } else {
            self.border_color
        };
        list.stroke = self.thickness * scale;
        list.line([bounds.x, bounds.y], [bounds.x + bounds.width, bounds.y]);
        list.line(
            [bounds.x + bounds.width, bounds.y],
            [bounds.x + bounds.width, bounds.y + bounds.height],
        );
        list.line(
            [bounds.x + bounds.width, bounds.y + bounds.height],
            [bounds.x, bounds.y + bounds.height],
        );
        list.line([bounds.x, bounds.y + bounds.height], [bounds.x, bounds.y]);
        list.color = WHITE;
    }
}
