// Source: core/src/mindustry/world/blocks/environment/TiledFloor.java
use super::Floor;
use crate::{
    core::World,
    graphics::draw::{DrawList, RegionSource},
    world::Tile,
};
use crate::{ctype::ContentRef, world::Block};

#[derive(Debug)]
pub struct TiledFloor {
    pub floor: Floor,
    pub max_size: i32,
    /// ContentParser checks this four-dimensional array before load replaces it.
    pub sized_regions_declared: bool,
}
impl TiledFloor {
    pub fn new(block: &mut Block, air: &ContentRef) -> Self {
        Self {
            floor: Floor::new(block, air),
            max_size: 3,
            sized_regions_declared: false,
        }
    }
    pub fn with_variants(
        block: &mut Block,
        air: &ContentRef,
        variants: i32,
        max_size: i32,
    ) -> Self {
        let mut floor = Self::new(block, air);
        block.variants = variants;
        floor.max_size = max_size;
        floor
    }
    pub fn floor_changed(&self, block: &Block, world: &World, tile: &Tile, headless: bool) {
        if headless {
            return;
        }
        if !world.is_generating()
            && TiledState::changes(world.tiles.get_tmp_floor_state(tile.array(world.width())))
                != world.floor_changes
        {
            scan(
                world,
                tile,
                &block.reference(),
                self.max_size,
                false,
                headless,
            );
        }
    }
    pub fn draw_main(
        &self,
        block: &Block,
        world: &World,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let mut state = world.tiles.get_tmp_floor_state(tile.array(world.width()));
        if TiledState::changes(state) != world.floor_changes {
            scan(world, tile, &block.reference(), self.max_size, false, false);
            state = world.tiles.get_tmp_floor_state(tile.array(world.width()));
        }
        draw_tiled(
            &block.name,
            block.variants,
            self.max_size,
            state,
            tile,
            regions,
            draw,
        );
    }
}
pub struct TiledState;
impl TiledState {
    pub fn x(state: i64) -> i32 {
        (state & 15) as i32
    }
    pub fn y(state: i64) -> i32 {
        ((state as u64 >> 4) & 15) as i32
    }
    pub fn size(state: i64) -> i32 {
        ((state as u64 >> 8) & 255) as i32
    }
    pub fn changes(state: i64) -> i32 {
        (state as u64 >> 16) as i32
    }
    pub fn get(x: i32, y: i32, size: i32, changes: i32) -> i64 {
        (x as i64 & 15)
            | ((y as i64 & 15) << 4)
            | ((size as i64 & 255) << 8)
            | ((changes as u32 as i64) << 16)
    }
}
pub(super) fn scan(
    world: &World,
    tile: &Tile,
    reference: &ContentRef,
    max_size: i32,
    wall: bool,
    headless: bool,
) {
    let mut size = max_size;
    let changes = if wall {
        world.tile_changes
    } else {
        world.floor_changes
    };
    let overlay = &tile.overlay == reference;
    let state = |tile: &Tile| {
        if wall {
            world.tiles.get_tmp_block_state(tile.array(world.width()))
        } else {
            world.tiles.get_tmp_floor_state(tile.array(world.width()))
        }
    };
    let mut cx = 0;
    while cx < size {
        let mut cy = 0;
        while cy < size {
            let other = world.tile(tile.x as i32 + cx, tile.y as i32 + cy);
            if other.is_none_or(|other| {
                (if wall {
                    &other.block
                } else if overlay {
                    &other.overlay
                } else {
                    &other.floor
                }) != reference
                    || TiledState::changes(state(other)) == changes
            }) {
                size = size.min(cx.max(cy));
                size = size.min(cx.max(cy));
            }
            cy += 1;
        }
        cx += 1;
    }
    for cx in 0..size {
        for cy in 0..size {
            if let Some(other) = world.tile(tile.x as i32 + cx, tile.y as i32 + cy) {
                let old = state(other);
                if !headless && TiledState::changes(old) != 0 {
                    if let Some(root) = world.tile(
                        other.x as i32 - TiledState::x(old),
                        other.y as i32 - TiledState::y(old),
                    ) {
                        world
                            .environment
                            .recache_tiles
                            .borrow_mut()
                            .push(root.pos());
                    }
                }
                let new = TiledState::get(cx, cy, size, changes);
                if wall {
                    world
                        .tiles
                        .set_tmp_block_state(other.array(world.width()), new);
                } else {
                    world
                        .tiles
                        .set_tmp_floor_state(other.array(world.width()), new);
                }
                if !headless && old != 0 {
                    world
                        .environment
                        .recache_tiles
                        .borrow_mut()
                        .push(other.pos());
                }
            }
        }
    }
}
pub(super) fn draw_tiled(
    name: &str,
    variants: i32,
    max_size: i32,
    state: i64,
    tile: &Tile,
    regions: &impl RegionSource,
    draw: &mut DrawList,
) {
    let size = TiledState::size(state).clamp(1, max_size);
    let (cx, cy) = (TiledState::x(state), TiledState::y(state));
    let pos =
        (((tile.x as i32 - cx) as i16 as i32) << 16) | ((tile.y as i32 - cy) as i16 as u16 as i32);
    let variant = crate::arc::math::Mathf::random_seed_int(pos as i64, 0, (variants - 1).max(0));
    let variant_name = format!("{name}-{size}-{variant}");
    let size_name = format!("{name}-{size}");
    let (region, actual_size) = if regions.has_region(&variant_name) {
        (regions.region(&variant_name), size)
    } else if regions.has_region(&size_name) {
        (regions.region(&size_name), size)
    } else {
        (
            regions.region(&if variants > 0 {
                format!("{name}1")
            } else {
                name.to_string()
            }),
            1,
        )
    };
    let width = (region.width as i32 / actual_size) as f32;
    let height = (region.height as i32 / actual_size) as f32;
    let columns = (region.width / width) as i32;
    let rows = (region.height / height) as i32;
    let crop = [
        cx.clamp(0, columns - 1) as f32 * width,
        (size - 1 - cy).clamp(0, rows - 1) as f32 * height,
        width,
        height,
    ];
    draw.sprite_slice(
        &region.name,
        crop,
        [tile.worldx(), tile.worldy()],
        [width * region.scale, height * region.scale],
        0.0,
    );
}
