// Source: core/src/mindustry/maps/filters/GenerateFilter.java
use crate::{
    ContentId,
    ctype::ContentRef,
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

    fn apply(&self, tiles: &mut Tiles, content: &impl FilterContent) {
        if self.is_buffered() {
            let mut buffer = Vec::with_capacity(tiles.array.len());
            for tile in &tiles.array {
                let mut input = GenerateInput::from_tile(tile, tiles.width, tiles.height);
                self.apply_tile(&mut input, tiles, content);
                buffer.push(PackTile::get(
                    content.block_id(&input.block),
                    content.block_id(&input.floor),
                    content.block_id(&input.overlay),
                ));
            }
            for (tile, packed) in tiles.array.iter_mut().zip(buffer) {
                write_layers(
                    tile,
                    content.current_ref(PackTile::block(packed)),
                    content.current_ref(PackTile::floor(packed)),
                    content.current_ref(PackTile::overlay(packed)),
                    content,
                );
            }
        } else {
            for index in 0..tiles.array.len() {
                let mut input =
                    GenerateInput::from_tile(&tiles.array[index], tiles.width, tiles.height);
                self.apply_tile(&mut input, tiles, content);
                let tile = &mut tiles.array[index];
                write_layers(tile, input.block, input.floor, input.overlay, content);
                tile.set_packed_data(input.packed_data);
            }
        }
    }
}

fn write_layers(
    tile: &mut Tile,
    block: ContentRef,
    floor: ContentRef,
    overlay: ContentRef,
    content: &impl FilterContent,
) {
    if content.is_floor(&floor) {
        tile.floor = floor.clone();
        tile.overlay = if !content.has_surface(&floor)
            && content.needs_surface(&overlay)
            && content.is_ore(&overlay)
        {
            content.air()
        } else {
            overlay
        };
    }
    if !content.synthetic(&tile.block) && !content.synthetic(&block) {
        tile.block = block;
    }
}
