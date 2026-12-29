// Source: core/src/mindustry/maps/filters/GenerateFilter.java
use super::FilterContentView;
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    game::team::DERELICT,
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
    pub fn unpack(value: i64, world: &World) -> (ContentRef, ContentRef, ContentRef) {
        (
            world.block_ref(Self::block(value)),
            world.block_ref(Self::floor(value)),
            world.block_ref(Self::overlay(value)),
        )
    }
}

/// GenerateInput.TileProvider may read live tiles or the editor's packed preview.
pub trait TileProvider {
    fn sample(&self, x: i32, y: i32) -> TileSample<'_>;
}

pub struct TileSample<'a> {
    pub block: &'a ContentRef,
    pub floor: &'a ContentRef,
    pub overlay: &'a ContentRef,
    pub packed_data: i64,
}

impl TileProvider for Tiles {
    fn sample(&self, x: i32, y: i32) -> TileSample<'_> {
        let tile = self.getn(x, y);
        TileSample {
            block: &tile.block,
            floor: &tile.floor,
            overlay: &tile.overlay,
            packed_data: tile.get_packed_data(),
        }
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

    pub fn tile<'a>(&self, tiles: &'a impl TileProvider, x: f32, y: f32) -> TileSample<'a> {
        tiles.sample(
            (x as i32).clamp(0, self.width - 1),
            (y as i32).clamp(0, self.height - 1),
        )
    }

    pub fn pack(&self, content: &impl FilterContent) -> i64 {
        PackTile::get(
            content.block_id(&self.block),
            content.block_id(&self.floor),
            content.block_id(&self.overlay),
        )
    }
}

pub trait GenerateFilter {
    fn is_buffered(&self) -> bool {
        false
    }
    fn apply_tile(
        &self,
        input: &mut GenerateInput,
        tiles: &impl TileProvider,
        content: &impl FilterContent,
    );

    fn apply(
        &self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> Result<(), String> {
        let (width, height) = (world.width(), world.height());
        if self.is_buffered() {
            let content = FilterContentView::new(world);
            let mut buffer = Vec::with_capacity(world.tiles.array.len());
            for tile in &world.tiles {
                let mut input = GenerateInput::from_tile(tile, width, height);
                self.apply_tile(&mut input, &world.tiles, &content);
                buffer.push(input.pack(&content));
            }
            // PackTile stores content IDs only; unlike the in-place pass, it
            // does not restore tile data after floorChanged/blockChanged.
            for (index, packed) in buffer.into_iter().enumerate() {
                let (block, floor, overlay) = PackTile::unpack(packed, world);
                write_layers(world, index, block, floor, overlay, combat, access, frame)?;
            }
        } else {
            for index in 0..world.tiles.array.len() {
                let mut input = GenerateInput::from_tile(world.tiles.geti(index), width, height);
                self.apply_tile(&mut input, &world.tiles, &FilterContentView::new(world));
                write_layers(
                    world, index, input.block, input.floor, input.overlay, combat, access, frame,
                )?;
                world.tiles.geti_mut(index).set_packed_data(input.packed_data);
            }
        }
        Ok(())
    }
}

fn write_layers(
    world: &mut World,
    index: usize,
    block: ContentRef,
    floor: ContentRef,
    overlay: ContentRef,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> Result<(), String> {
    let tile = world.tiles.geti(index).object_ref();
    if world.resolve_block(&floor).is_floor() {
        world
            .set_floor_on_tile_with_context(&tile, floor.clone(), access, frame)
            .map_err(|error| error.to_string())?;
        let content = FilterContentView::new(world);
        let overlay = if !content.has_surface(&floor)
            && content.needs_surface(&overlay)
            && content.is_ore(&overlay)
        {
            content.air()
        } else {
            overlay
        };
        world
            .set_overlay_on_tile_with_context(&tile, overlay, access, frame)
            .map_err(|error| error.to_string())?;
    }
    if !world.resolve_block(&world.resolve_tile(&tile).block).synthetic()
        && !world.resolve_block(&block).synthetic()
    {
        world
            .set_block_on_tile(&tile, block, DERELICT, 0, combat, access, frame, None)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}
