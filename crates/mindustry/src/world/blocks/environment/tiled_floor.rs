// Source: core/src/mindustry/world/blocks/environment/TiledFloor.java
use super::Floor;
use crate::{
    core::World,
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    world::Tile,
};
use crate::{ctype::ContentRef, world::Block};

#[derive(Debug)]
pub struct TiledFloor {
    pub floor: Floor,
    pub max_size: i32,
    pub(crate) declared_regions: Option<Vec<String>>,
    sized_regions: Vec<Vec<TileSheet>>,
}
impl TiledFloor {
    pub fn new(block: &mut Block, air: &ContentRef, registry: &crate::content::ContentRegistry) -> Self {
        Self {
            floor: Floor::new(block, air, registry),
            max_size: 3,
            declared_regions: None,
            sized_regions: Vec::new(),
        }
    }
    pub fn with_variants(
        block: &mut Block,
        air: &ContentRef,
        variants: i32,
        max_size: i32,
        registry: &crate::content::ContentRegistry,
    ) -> Self {
        let mut floor = Self::new(block, air, registry);
        block.variants = variants;
        floor.max_size = max_size;
        floor
    }
    /// Called after Floor.load has applied the autotile variant rule, both
    /// for the mod shadow atlas and when the final or editor atlas is rebound.
    pub(super) fn load(&mut self, block: &Block, regions: &impl RegionSource) {
        self.sized_regions = load_sheets(block, self.max_size, &mut self.declared_regions, regions);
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
        _regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let mut state = world.tiles.get_tmp_floor_state(tile.array(world.width()));
        if TiledState::changes(state) != world.floor_changes {
            scan(world, tile, &block.reference(), self.max_size, false, false);
            state = world.tiles.get_tmp_floor_state(tile.array(world.width()));
        }
        let size = TiledState::size(state).clamp(1, self.max_size);
        let (cx, cy) = (TiledState::x(state), TiledState::y(state));
        let variant = self.floor.variant(tile.x as i32 - cx, tile.y as i32 - cy, block.variants);
        self.sized_regions[(size - 1) as usize][variant as usize].draw(size, cx, cy, tile, draw);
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
// TiledFloor.load and TiledWall.load use the same atlas order and split.
pub(super) fn load_sheets(
    block: &Block,
    max_size: i32,
    declared_regions: &mut Option<Vec<String>>,
    regions: &impl RegionSource,
) -> Vec<Vec<TileSheet>> {
    if let Some(declared) = declared_regions {
        for name in declared.drain(..) {
            if !regions.is_found(&regions.region(&name)) {
                eprintln!("Sprite not found: '{name}'");
            }
        }
    }
    (1..=max_size).map(|size| {
        (0..block.variants.max(1)).map(|variant| {
            let (region, actual_size) =
                tile_region(&block.name, block.variants, size, variant, regions);
            // Arc TextureRegion.split constructs new regions with scale 1,
            // so only Draw.scl applies to the cells of a split sheet.
            TileSheet::split(region, actual_size, 0.25)
        }).collect()
    }).collect()
}

fn tile_region(
    name: &str,
    variants: i32,
    size: i32,
    variant: i32,
    regions: &impl RegionSource,
) -> (TextureRegion, i32) {
    let mut region = regions.region(&format!("{name}-{size}-{variant}"));
    if !regions.is_found(&region) {
        region = regions.region(&format!("{name}-{size}"));
    }
    if regions.is_found(&region) {
        (region, size)
    } else {
        // Block.region is the first variant, or the unsuffixed single tile.
        let single = if variants > 0 { format!("{name}1") } else { name.to_owned() };
        (regions.region(&single), 1)
    }
}

// DrawList addresses a packed region by name and pixel crop. Store the split
// geometry for this sheet; the live atlas still owns the texture and its UVs.
#[derive(Debug)]
pub(super) struct TileSheet {
    name: String,
    width: f32,
    height: f32,
    columns: i32,
    rows: i32,
    scale: f32,
}

impl TileSheet {
    fn split(region: TextureRegion, actual_size: i32, scale: f32) -> Self {
        let width = (region.width as i32 / actual_size) as f32;
        let height = (region.height as i32 / actual_size) as f32;
        Self {
            name: region.name,
            width,
            height,
            columns: (region.width / width) as i32,
            rows: (region.height / height) as i32,
            scale,
        }
    }

    pub(super) fn draw(&self, size: i32, cx: i32, cy: i32, tile: &Tile, draw: &mut DrawList) {
        let crop = [
            cx.clamp(0, self.columns - 1) as f32 * self.width,
            (size - 1 - cy).clamp(0, self.rows - 1) as f32 * self.height,
            self.width,
            self.height,
        ];
        draw.sprite_slice(
            &self.name,
            crop,
            [tile.worldx(), tile.worldy()],
            [self.width * self.scale, self.height * self.scale],
            0.0,
        );
    }
}
