// Source: core/src/mindustry/world/blocks/environment/ColoredFloor.java
use super::Floor;
use crate::{
    arc::graphics::Color,
    core::World,
    graphics::draw::{DrawList, RegionSource},
    io::type_io::Object,
    world::{blocks::tile_bitmask::TileBitmask, Tile, TILE_SIZE},
    ContentId,
};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct ColoredFloor {
    pub floor: Floor,
    pub default_color: Color,
    pub default_color_rgba: i32,
}
impl ColoredFloor {
    pub const FLAG_IGNORE_DIFFERENT_COLOR: i32 = 1;
    pub const FLAG_SMOOTH_BLEND: i32 = 2;
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut floor = Floor::new(id, name);
        floor.block.save_data = true;
        floor.block.editor_configurable = true;
        floor.block.save_config = true;
        Self {
            floor,
            default_color: Color::WHITE,
            default_color_rgba: 0,
        }
    }
    pub fn init(&mut self) {
        self.default_color_rgba = self.default_color.rgba() as i32;
        self.floor.block.last_config = Some(Rc::new(Object::Integer(self.default_color_rgba)));
    }
    pub fn get_config(&self, tile: &Tile) -> i32 {
        tile.extra_data
    }
    pub fn floor_changed(&self, tile: &mut Tile) {
        if tile.extra_data == 0 {
            tile.extra_data = self.default_color_rgba;
        }
    }
    pub fn place_ended(&self, tile: &mut Tile, config: Option<i32>) {
        if let Some(color) = config {
            tile.extra_data = color;
        }
    }
    pub fn editor_picked(&mut self, tile: &Tile) {
        self.floor.block.last_config = Some(Rc::new(Object::Integer(tile.extra_data)));
    }
    pub fn minimap_color(&self, tile: &Tile) -> i32 {
        tile.extra_data | 0xff
    }
    pub fn check_autotile_same(&self, world: &World, tile: &Tile, other: Option<&Tile>) -> bool {
        other.is_some_and(|other| {
            let id = if self.floor.block.id == tile.floor {
                other.floor
            } else {
                other.overlay
            };
            world.floors[&id].blend_group == self.floor.blend_group
                && ((tile.extra_data & 0xff) == Self::FLAG_IGNORE_DIFFERENT_COLOR
                    || tile.extra_data == other.extra_data)
        })
    }
    /// Returns true for the original smooth drawBase branch, which intentionally
    /// does not call Floor.drawBase/drawOverlay or its edge rendering.
    pub fn draw_smooth(
        &self,
        world: &World,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        if (tile.extra_data & 0xff) != Self::FLAG_SMOOTH_BLEND || !self.floor.autotile {
            return false;
        }
        let (x, y) = (tile.x as i32, tile.y as i32);
        let mut bits = 0;
        for (index, (dx, dy)) in [
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
        ]
        .into_iter()
        .enumerate()
        {
            if world.tile(x + dx, y + dy).is_some_and(|other| {
                world.floors[&other.floor].blend_group == self.floor.blend_group
            }) {
                bits |= 1 << index;
            }
        }
        let region = regions.region(&format!(
            "{}-{}",
            self.floor.block.name,
            TileBitmask::VALUES[bits]
        ));
        let half = TILE_SIZE / 2.0;
        let colors = [
            self.sample(world, [(x, y), (x - 1, y - 1), (x, y - 1), (x - 1, y)]),
            self.sample(world, [(x, y), (x, y - 1), (x + 1, y - 1), (x + 1, y)]),
            self.sample(world, [(x, y), (x + 1, y + 1), (x, y + 1), (x + 1, y)]),
            self.sample(world, [(x, y), (x - 1, y + 1), (x, y + 1), (x - 1, y)]),
        ];
        let (x, y) = (tile.worldx(), tile.worldy());
        draw.textured_quad(
            &region.name,
            [
                [x - half, y - half],
                [x + half, y - half],
                [x + half, y + half],
                [x - half, y + half],
            ],
            colors,
        );
        true
    }
    fn sample(&self, world: &World, points: [(i32, i32); 4]) -> Color {
        let (mut red, mut green, mut blue, mut total) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for (x, y) in points {
            if let Some(tile) = world
                .tile(x, y)
                .filter(|tile| tile.floor == self.floor.block.id)
            {
                total += 1.0;
                red += ((tile.extra_data as u32 >> 24) & 255) as f32;
                green += ((tile.extra_data as u32 >> 16) & 255) as f32;
                blue += ((tile.extra_data as u32 >> 8) & 255) as f32;
            }
        }
        Color::new(
            (red / total) as i32 as f32 / 255.0,
            (green / total) as i32 as f32 / 255.0,
            (blue / total) as i32 as f32 / 255.0,
            1.0,
        )
    }
}
