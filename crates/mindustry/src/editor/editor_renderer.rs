// Source: core/src/mindustry/editor/EditorRenderer.java
// Source: core/src/mindustry/editor/EditorSpriteCache.java
//! Editor-owned chunk geometry. Clean frames retain the same mesh allocations;
//! the native backend uploads each allocation once and draws it with the view matrix.
use super::EditorInvalidations;
use crate::{
    arc::graphics::Color,
    core::World,
    entities::UnitWorld,
    game::Rules,
    graphics::{
        FloorRenderer, Viewport,
        block_shadow::{BlockMaskBackend, BlockMaskRect, BlockMaskUpdate, BlockShadows},
        cache_layer::CacheLayer,
        draw::{DrawCommand, DrawList, RegionSource},
    },
    world::TILE_SIZE,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    io,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_MESH: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct EditorMesh {
    pub id: u64,
    pub commands: Vec<DrawCommand>,
    /// True selects EditorSpriteCache block geometry; false selects FloorRenderer geometry.
    /// Both source caches upload packed XY/color/UV vertices.
    pub packed: bool,
    pub pack_offset: [f32; 2],
    pub pack_size: [f32; 2],
}
impl PartialEq for EditorMesh {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditorDraw {
    pub floors: Vec<Rc<EditorMesh>>,
    pub walls: Vec<Rc<EditorMesh>>,
    pub blocks: Vec<Rc<EditorMesh>>,
    pub world_size: [f32; 2],
}

pub struct EditorPrepared {
    pub draw: EditorDraw,
    pub masks: Vec<BlockMaskUpdate>,
}

#[derive(Default)]
struct MaskQueue(RefCell<Vec<BlockMaskUpdate>>);
impl BlockMaskBackend for MaskQueue {
    fn update(&self, update: &BlockMaskUpdate) -> io::Result<()> {
        self.0.borrow_mut().push(BlockMaskUpdate {
            kind: update.kind,
            size: update.size,
            clear: update.clear,
            rects: update
                .rects
                .iter()
                .map(|rect| BlockMaskRect {
                    bounds: rect.bounds,
                    color: rect.color,
                })
                .collect(),
        });
        Ok(())
    }
}

pub struct EditorRenderer {
    width: i32,
    height: i32,
    floor: FloorRenderer,
    recache_requested: bool,
    /// Layer first, then source x/y chunk order, matching drawLayer.
    terrain: BTreeMap<(i32, i32, i32), Rc<EditorMesh>>,
    blocks: BTreeMap<(i32, i32), Rc<EditorMesh>>,
    dirty_blocks: BTreeSet<(i32, i32)>,
    dirty_floor: BTreeSet<(i32, i32)>,
    shadows: BlockShadows,
    masks: Rc<MaskQueue>,
    show_terrain: bool,
    show_buildings: bool,
}
impl Default for EditorRenderer {
    fn default() -> Self {
        let masks = Rc::new(MaskQueue::default());
        let mut shadows = BlockShadows::default();
        shadows.attach_backend(masks.clone());
        Self {
            width: 0,
            height: 0,
            floor: FloorRenderer::for_editor(),
            recache_requested: false,
            terrain: BTreeMap::new(),
            blocks: BTreeMap::new(),
            dirty_blocks: BTreeSet::new(),
            dirty_floor: BTreeSet::new(),
            shadows,
            masks,
            show_terrain: true,
            show_buildings: true,
        }
    }
}
impl std::fmt::Debug for EditorRenderer {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("EditorRenderer")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("terrain_meshes", &self.terrain.len())
            .field("block_meshes", &self.blocks.len())
            .finish()
    }
}

impl EditorRenderer {
    pub const CHUNK_SIZE: i32 = 60;
    pub const PACK_PAD: f32 = TILE_SIZE * 10.0;

    pub fn dispose(&mut self) {
        *self = Self::default();
    }

    fn mesh(&self, commands: Vec<DrawCommand>, packed: bool) -> Rc<EditorMesh> {
        let pad = if packed { Self::PACK_PAD } else { TILE_SIZE * 8.0 };
        Rc::new(EditorMesh {
            id: NEXT_MESH.fetch_add(1, Ordering::Relaxed),
            commands,
            packed,
            pack_offset: [pad; 2],
            pack_size: [
                self.width as f32 * TILE_SIZE + pad * 2.0,
                self.height as f32 * TILE_SIZE + pad * 2.0,
            ],
        })
    }

    fn copy_floor_chunk(&mut self, x: i32, y: i32) {
        self.terrain.retain(|&(_, cx, cy), _| cx != x || cy != y);
        for (&layer, list) in self.floor.cached_chunk(x, y) {
            if !list.commands.is_empty() {
                self.terrain
                    .insert((layer, x, y), self.mesh(list.commands.clone(), false));
            }
        }
    }

    fn reload_floor(&mut self, world: &World, regions: &impl RegionSource) {
        self.floor.reload(world, regions, !self.show_terrain);
        self.terrain.clear();
        self.dirty_floor.clear();
        let size = FloorRenderer::CHUNK_SIZE;
        for x in 0..(self.width + size - 1) / size {
            for y in 0..(self.height + size - 1) / size {
                self.copy_floor_chunk(x, y);
            }
        }
    }

    fn reload_shadows(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
    ) -> io::Result<()> {
        self.shadows.begin_reload(self.width, self.height, rules);
        let tiles: Vec<_> = world.tiles.iter().map(|tile| tile.object_ref()).collect();
        for tile in tiles {
            self.shadows
                .reload_tile(world, units, rules, rules.default_team, &tile);
        }
        self.shadows.finish_reload_shadows()?;
        if !self.show_buildings || !self.show_terrain {
            self.shadows
                .update_shadows(world, units, !self.show_buildings, !self.show_terrain)?;
        }
        Ok(())
    }

    pub(crate) fn request_recache(&mut self) {
        self.recache_requested = true;
    }

    fn resize(&mut self, world: &mut World) {
        self.width = world.width();
        self.height = world.height();
        // EditorRenderer.resize clears only StaticWall subclasses' darkness.
        let static_tiles: Vec<_> = world
            .tiles
            .iter()
            .filter(|tile| world.static_wall(&tile.block).is_some())
            .map(|tile| tile.object_ref())
            .collect();
        for tile in static_tiles {
            world.resolve_tile_mut(&tile).data = 0;
        }
    }

    fn recache(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
        regions: &impl RegionSource,
    ) -> io::Result<()> {
        self.blocks.clear();
        self.dirty_blocks.clear();
        self.reload_floor(world, regions);
        self.reload_shadows(world, units, rules)?;
        for x in 0..(self.width + Self::CHUNK_SIZE - 1) / Self::CHUNK_SIZE {
            for y in 0..(self.height + Self::CHUNK_SIZE - 1) / Self::CHUNK_SIZE {
                self.recache_block_chunk(x, y, world, units, regions);
            }
        }
        Ok(())
    }

    fn recache_block_chunk(
        &mut self,
        cx: i32,
        cy: i32,
        world: &World,
        units: &UnitWorld,
        regions: &impl RegionSource,
    ) {
        self.blocks.remove(&(cx, cy));
        let mut tiles = Vec::new();
        for x in cx * Self::CHUNK_SIZE..((cx + 1) * Self::CHUNK_SIZE).min(self.width) {
            for y in cy * Self::CHUNK_SIZE..((cy + 1) * Self::CHUNK_SIZE).min(self.height) {
                let tile = world.raw_tile(x, y);
                let block = world.resolve_block(&tile.block);
                let center = tile.build.as_ref().is_none_or(|reference| {
                    world.resolve_building_ref(units, reference, None).tile == tile.pos()
                });
                if !block.is_air() && block.cache_layer == CacheLayer::NORMAL && center {
                    tiles.push(tile);
                }
            }
        }
        // Structs.comparingBool(!synthetic): false sorts first; sort is stable.
        tiles.sort_by_key(|tile| !world.resolve_block(&tile.block).synthetic());
        let border = regions.region("block-border");
        let mut draw = DrawList::new();
        for tile in tiles {
            let block = world.resolve_block(&tile.block);
            let icon = block.content.full_icon.as_ref().unwrap();
            let width = icon.width * icon.scale;
            let height = icon.height * icon.scale;
            let x = tile.worldx() + block.offset;
            let y = tile.worldy() + block.offset;
            let building = tile
                .build
                .as_ref()
                .map(|reference| world.resolve_building_ref(units, reference, None));
            let rotation = if block.rotate && block.rotate_draw_editor {
                building.map_or(0.0, |build| build.rotation as f32 * 90.0)
            } else {
                0.0
            };
            draw.color = Color::WHITE;
            draw.sprite(&icon.name, x, y, width, height, rotation);
            if let Some(building) = building {
                let border_width = border.width * border.scale;
                let border_height = border.height * border.scale;
                draw.color = crate::game::Team::get(building.team as i32).color;
                draw.sprite(
                    &border.name,
                    x - width / 2.0 + border_width / 2.0,
                    y - height / 2.0 + border_height / 2.0,
                    border_width,
                    border_height,
                    0.0,
                );
            }
        }
        if !draw.commands.is_empty() {
            self.blocks.insert((cx, cy), self.mesh(draw.commands, true));
        }
    }

    fn recache_tile(&mut self, x: i32, y: i32) {
        self.floor.recache_tile(x, y);
        self.dirty_floor
            .insert((x / FloorRenderer::CHUNK_SIZE, y / FloorRenderer::CHUNK_SIZE));
    }

    fn invalidate_static(&mut self, x: i32, y: i32) {
        for (x, y) in [(x, y), (x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if x >= 0 && y >= 0 && x < self.width && y < self.height {
                self.recache_tile(x, y);
            }
        }
    }

    pub fn prepare(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
        regions: &impl RegionSource,
        invalidations: &mut EditorInvalidations,
        show_floor: bool,
        show_terrain: bool,
        show_buildings: bool,
        frame_id: u64,
    ) -> io::Result<EditorPrepared> {
        let resized = invalidations.resized.take().is_some()
            || self.width != world.width()
            || self.height != world.height();
        let terrain_changed = show_terrain != self.show_terrain;
        let buildings_changed = show_buildings != self.show_buildings;
        self.show_terrain = show_terrain;
        self.show_buildings = show_buildings;
        // Tile.recache and posted tiling updates already name the exact tiles.
        // Scans during this draw post into the next frame's queue.
        let recache_tiles = world.environment.take_recache_tiles();
        if resized {
            self.resize(world);
        }
        if std::mem::take(&mut self.recache_requested) || resized {
            self.recache(world, units, rules, regions)?;
            invalidations.static_tiles.clear();
            invalidations.block_tiles.clear();
        } else {
            for position in recache_tiles {
                self.recache_tile(position >> 16, position as i16 as i32);
            }
            for position in std::mem::take(&mut invalidations.static_tiles) {
                self.invalidate_static(position >> 16, position as i16 as i32);
            }
            for position in std::mem::take(&mut invalidations.block_tiles) {
                let x = position >> 16;
                let y = position as i16 as i32;
                self.dirty_blocks
                    .insert((x / Self::CHUNK_SIZE, y / Self::CHUNK_SIZE));
                self.shadows
                    .update_shadow_tile(world.tile_at(position).map(|tile| tile.object_ref()));
            }
            if terrain_changed {
                self.reload_floor(world, regions);
                self.reload_shadows(world, units, rules)?;
            } else if buildings_changed {
                self.shadows
                    .update_shadows(world, units, !show_buildings, !show_terrain)?;
            }
        }
        if frame_id % 2 == 0 {
            if show_floor || show_terrain {
                self.floor.prepare_layers(
                    world,
                    regions,
                    Viewport {
                        x: self.width as f32 * TILE_SIZE / 2.0,
                        y: self.height as f32 * TILE_SIZE / 2.0,
                        width: 999_999.0,
                        height: 999_999.0,
                    },
                    true,
                    !show_terrain,
                );
                for (x, y) in std::mem::take(&mut self.dirty_floor) {
                    self.copy_floor_chunk(x, y);
                }
            }
            self.masks
                .0
                .borrow_mut()
                .extend(self.shadows.prepare_shadows(
                    world,
                    units,
                    rules,
                    !show_buildings,
                    !show_terrain,
                ));
            for (x, y) in std::mem::take(&mut self.dirty_blocks) {
                self.recache_block_chunk(x, y, world, units, regions);
            }
        }
        let mut draw = EditorDraw {
            world_size: [
                self.width as f32 * TILE_SIZE,
                self.height as f32 * TILE_SIZE,
            ],
            ..EditorDraw::default()
        };
        for (&(layer, _, _), mesh) in &self.terrain {
            if layer == CacheLayer::WALLS {
                if show_terrain {
                    draw.walls.push(mesh.clone());
                }
            } else if show_floor {
                draw.floors.push(mesh.clone());
            }
        }
        if show_buildings {
            draw.blocks.extend(self.blocks.values().cloned());
        }
        Ok(EditorPrepared {
            draw,
            masks: self.masks.0.take(),
        })
    }
}
