// Source: core/src/mindustry/maps/filters/GenerateFilter.java
use super::FilterContentView;
use crate::{
    ContentId,
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    world::{Tile, Tiles},
};

/// Queries borrow original content objects. Current lookup is used only at the
/// source algorithm's explicit PackTile/IntSeq decoding boundaries.
pub trait FilterContent {
    fn air(&self) -> ContentRef;
    fn spawn(&self) -> ContentRef;
    fn current_ref(&self, id: ContentId) -> ContentRef;
    fn block_id(&self, block: &ContentRef) -> ContentId;
    fn is_floor(&self, block: &ContentRef) -> bool;
    fn is_overlay(&self, block: &ContentRef) -> bool;
    fn is_ore(&self, block: &ContentRef) -> bool;
    fn is_static(&self, block: &ContentRef) -> bool;
    fn synthetic(&self, block: &ContentRef) -> bool;
    fn solid(&self, block: &ContentRef) -> bool;
    fn has_surface(&self, floor: &ContentRef) -> bool;
    fn needs_surface(&self, overlay: &ContentRef) -> bool;
}

pub(super) fn noise(
    seed: i32,
    x: f32,
    y: f32,
    scale: f32,
    magnitude: f32,
    octaves: f32,
    persistence: f32,
) -> f32 {
    crate::arc::util::noise::Simplex::noise2d(
        seed,
        octaves as f64,
        persistence as f64,
        (1.0f32 / scale) as f64,
        (x + 10.0) as f64,
        (y + 10.0) as f64,
    ) * magnitude
}

pub struct PackTile;

impl PackTile {
    pub fn get(block: ContentId, floor: ContentId, overlay: ContentId) -> i64 {
        block as u16 as i64 | ((floor as u16 as i64) << 16) | ((overlay as u16 as i64) << 32)
    }
    pub fn block(value: i64) -> ContentId {
        value as i16
    }
    pub fn floor(value: i64) -> ContentId {
        (value >> 16) as i16
    }
    pub fn overlay(value: i64) -> ContentId {
        (value >> 32) as i16
    }
}

#[derive(Clone, Debug)]
pub struct GenerateInput {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub floor: ContentRef,
    pub block: ContentRef,
    pub overlay: ContentRef,
    pub packed_data: i64,
}

impl GenerateInput {
    pub fn from_tile(tile: &Tile, width: i32, height: i32) -> Self {
        Self {
            x: tile.x as i32,
            y: tile.y as i32,
            width,
            height,
            floor: tile.floor.clone(),
            block: tile.block.clone(),
            overlay: tile.overlay.clone(),
            packed_data: tile.get_packed_data(),
        }
    }

    pub fn tile<'a>(&self, tiles: &'a Tiles, x: f32, y: f32) -> &'a Tile {
        tiles.getn(
            (x as i32).clamp(0, self.width - 1),
            (y as i32).clamp(0, self.height - 1),
        )
    }
}

pub trait GenerateFilter {
    fn is_buffered(&self) -> bool {
        false
    }
    fn apply_tile(&self, input: &mut GenerateInput, tiles: &Tiles, content: &impl FilterContent);

    fn apply(
        &self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if self.is_buffered() {
            let buffer = {
                let content = content_view(world);
                let mut buffer = Vec::with_capacity(world.tiles.array.len());
                for tile in &world.tiles.array {
                    let mut input = GenerateInput::from_tile(tile, world.width(), world.height());
                    self.apply_tile(&mut input, &world.tiles, &content);
                    buffer.push(PackTile::get(
                        content.block_id(&input.block),
                        content.block_id(&input.floor),
                        content.block_id(&input.overlay),
                    ));
                }
                buffer
            };
            for (index, packed) in buffer.into_iter().enumerate() {
                let tile = world.tiles.geti(index).object_ref();
                let block = world.block_ref(PackTile::block(packed));
                let floor = world.block_ref(PackTile::floor(packed));
                let overlay = world.block_ref(PackTile::overlay(packed));
                write_layers(world, &tile, block, floor, overlay, combat, access, frame)?;
            }
        } else {
            for index in 0..world.tiles.array.len() {
                let tile = world.tiles.geti(index).object_ref();
                let mut input = GenerateInput::from_tile(
                    world.resolve_tile(&tile),
                    world.width(),
                    world.height(),
                );
                self.apply_tile(&mut input, &world.tiles, &content_view(world));
                write_layers(
                    world,
                    &tile,
                    input.block,
                    input.floor,
                    input.overlay,
                    combat,
                    access,
                    frame,
                )?;
                world
                    .resolve_tile_mut(&tile)
                    .set_packed_data(input.packed_data);
            }
        }
        Ok(())
    }
}

fn content_view(world: &World) -> FilterContentView<'_> {
    FilterContentView {
        blocks: &world.blocks,
        environment: &world.environment,
        air: world.block_ref(Blocks::AIR),
        spawn: world.block_ref(Blocks::SPAWN),
    }
}

fn write_layers(
    world: &mut World,
    tile: &crate::world::TileRef,
    block: ContentRef,
    floor: ContentRef,
    overlay: ContentRef,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    if content_view(world).is_floor(&floor) {
        world.set_floor_on_tile(tile, floor.clone(), access, combat, frame, None)?;
        let overlay = {
            let content = content_view(world);
            if !content.has_surface(&floor)
                && content.needs_surface(&overlay)
                && content.is_ore(&overlay)
            {
                content.air()
            } else {
                overlay
            }
        };
        world.set_overlay_on_tile(tile, overlay, access, combat, frame, None)?;
    }
    let change_block = {
        let content = content_view(world);
        !content.synthetic(&world.resolve_tile(tile).block) && !content.synthetic(&block)
    };
    if change_block {
        world.set_block_on_tile(
            tile,
            block,
            crate::game::team::DERELICT,
            0,
            combat,
            access,
            frame,
            None,
        )?;
    }
    Ok(())
}
