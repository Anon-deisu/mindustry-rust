// Source: core/src/mindustry/world/blocks/environment/SteamVent.java
use super::Floor;
use crate::{
    ContentId,
    arc::graphics::Color,
    content::Blocks,
    core::World,
    graphics::{
        Pal,
        draw::{DrawList, RegionSource},
        floor_renderer::FloorRenderer,
    },
    world::{TILE_SIZE, Tile, Tiles, meta::BlockFlag},
};

#[derive(Clone, Debug)]
pub struct SteamVent {
    pub floor: Floor,
    pub parent: ContentId,
    pub effect: String,
    pub effect_color: Color,
    pub effect_spacing: f32,
}
impl SteamVent {
    pub const OFFSETS: [(i32, i32); 9] = [
        (-1, -1),
        (0, -1),
        (0, 0),
        (-1, 0),
        (-2, 0),
        (-2, -1),
        (-2, -2),
        (-1, -2),
        (0, -2),
    ];
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut floor = Floor::new(id, name);
        floor.block.variants = 2;
        floor.block.flags = vec![BlockFlag::SteamVent];
        Self {
            floor,
            parent: Blocks::AIR,
            effect: "ventSteam".into(),
            effect_color: Pal::VENT,
            effect_spacing: 15.0,
        }
    }

    pub fn draw_main(
        &self,
        world: &World,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if let Some(parent) = world.floors.get(&self.parent) {
            FloorRenderer::draw_main(world, parent, tile, regions, draw);
        }
        if self.check_adjacent(&world.tiles, tile.x as i32, tile.y as i32) {
            let region_name = if self.floor.block.variants > 0 {
                let index =
                    self.floor
                        .variant(tile.x as i32, tile.y as i32, self.floor.block.variants);
                format!("{}{}", self.floor.block.name, index + 1)
            } else {
                self.floor.block.name.clone()
            };
            let region = regions.region(&region_name);
            draw.sprite(
                region.name,
                tile.worldx() - TILE_SIZE,
                tile.worldy() - TILE_SIZE,
                region.width * region.scale,
                region.height * region.scale,
                0.0,
            );
        }
    }

    pub fn update_render(&self, tiles: &Tiles, x: i32, y: i32) -> bool {
        self.check_adjacent(tiles, x, y)
    }

    pub fn should_index(&self, tiles: &Tiles, x: i32, y: i32) -> bool {
        self.is_center_vent(tiles, x, y)
    }

    pub fn check_adjacent(&self, tiles: &Tiles, x: i32, y: i32) -> bool {
        Self::OFFSETS.iter().all(|&(dx, dy)| {
            tiles
                .get(x + dx, y + dy)
                .is_some_and(|tile| tile.floor == self.floor.block.id)
        })
    }
    pub fn is_center_vent(&self, tiles: &Tiles, x: i32, y: i32) -> bool {
        let tile = tiles.getn(x, y);
        tiles.get(x + 1, y + 1).is_some_and(|top_right| {
            top_right.floor == tile.floor && self.check_adjacent(tiles, x + 1, y + 1)
        })
    }
    pub fn render_update(
        &self,
        tiles: &Tiles,
        x: i32,
        y: i32,
        data: &mut f32,
        delta: f32,
    ) -> Option<(f32, f32)> {
        if tiles
            .get(x - 1, y - 1)
            .is_some_and(|tile| tile.block == Blocks::AIR)
        {
            *data += delta;
            if *data >= self.effect_spacing {
                *data = 0.0;
                return Some((
                    x as f32 * TILE_SIZE - TILE_SIZE,
                    y as f32 * TILE_SIZE - TILE_SIZE,
                ));
            }
        }
        None
    }
}
