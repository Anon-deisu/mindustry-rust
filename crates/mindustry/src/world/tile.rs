// Source: core/src/mindustry/world/Tile.java
use super::{Block, BuildingRef, TILE_SIZE};
use std::{
    hash::{Hash, Hasher},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TILE_OBJECT: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
struct TileIdentity {
    object_id: u64,
    x: std::cell::Cell<i16>,
    y: std::cell::Cell<i16>,
}

/// Strong reference to the same original Tile, independent of the current grid.
#[derive(Clone, Debug)]
pub struct TileRef(Rc<TileIdentity>);
impl TileRef {
    fn new(x: i16, y: i16) -> Self {
        Self(Rc::new(TileIdentity {
            object_id: NEXT_TILE_OBJECT.fetch_add(1, Ordering::Relaxed),
            x: std::cell::Cell::new(x),
            y: std::cell::Cell::new(y),
        }))
    }
    pub fn object_id(&self) -> u64 {
        self.0.object_id
    }
    pub fn pos(&self) -> TilePosition {
        (self.x() << 16) | self.y() as u16 as i32
    }
    pub fn x(&self) -> i32 {
        self.0.x.get() as i32
    }
    pub fn y(&self) -> i32 {
        self.0.y.get() as i32
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    pub fn reference_count(&self) -> usize {
        Rc::strong_count(&self.0)
    }
}
impl PartialEq for TileRef {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}
impl Eq for TileRef {}
impl Hash for TileRef {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.object_id().hash(state);
    }
}
use crate::{EntityId, TilePosition, ctype::ContentRef};

/// The actual Tile/EditorTile runtime class, independent of current game rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileKind {
    #[default]
    Normal,
    Editor,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Tile {
    reference: TileRef,
    pub kind: TileKind,
    pub changing: bool,
    pub x: i16,
    pub y: i16,
    pub block: ContentRef,
    pub floor: ContentRef,
    pub overlay: ContentRef,
    pub build: Option<BuildingRef>,
    pub data: i8,
    pub floor_data: i8,
    pub overlay_data: i8,
    pub extra_data: i32,
}

impl crate::core::World {
    /// Flammability includes the shared inventory of the center building.
    pub fn tile_flammability(&self, reference: &TileRef, units: &crate::entities::UnitWorld) -> f32 {
        let tile = self.resolve_tile(reference);
        let block = self.resolve_block(&tile.block);
        if block.is_air() {
            return self
                .floor(&tile.floor)
                .unwrap()
                .liquid_drop
                .map_or(0.0, |liquid| self.liquids[liquid as usize].flammability);
        }
        let Some(reference) = &tile.build else {
            return 0.0;
        };
        let building = self.resolve_building_ref(units, reference, None);
        let mut result = 0.0;
        if block.has_items && building.items.as_ref().unwrap().total() > 0 {
            result += building
                .items
                .as_ref()
                .unwrap()
                .sum(|item, amount| self.items[item as usize].flammability * amount as f32)
                / block.item_capacity.max(1) as f32
                * (block.item_capacity as f32 / 2.4).clamp(1.0, 3.0);
        }
        if block.has_liquids {
            result +=
                building.liquids.as_ref().unwrap().sum(|liquid, amount| {
                    self.liquids[liquid as usize].flammability * amount / 1.6
                }) / block.liquid_capacity.max(1.0)
                    * (block.liquid_capacity / 30.0).clamp(1.0, 2.0);
        }
        result
    }
}
impl Tile {
    /// MapEditor.resize moves this same Tile; every existing TileRef observes its coordinates.
    pub(crate) fn set_coordinates(&mut self, x: i32, y: i32) {
        self.x = x as i16;
        self.y = y as i16;
        self.reference.0.x.set(self.x);
        self.reference.0.y.set(self.y);
    }
    pub fn object_ref(&self) -> TileRef {
        self.reference.clone()
    }
    pub fn object_id(&self) -> u64 {
        self.reference.object_id()
    }
    pub fn reference_count(&self) -> usize {
        self.reference.reference_count()
    }
    pub fn build_id(&self) -> Option<EntityId> {
        self.build.as_ref().map(BuildingRef::current_id)
    }

    /// DataPatcher's original Tile.updateBlockReference: only the Tile's block
    /// reference changes. This is not placement and does not reinitialize build.
    pub(crate) fn update_block_reference(&mut self, block: ContentRef) {
        self.block = block;
    }

    pub fn new(x: i32, y: i32, air: ContentRef) -> Self {
        Self::with_blocks(x, y, air.clone(), air.clone(), air)
    }
    pub fn with_blocks(
        x: i32,
        y: i32,
        floor: ContentRef,
        overlay: ContentRef,
        block: ContentRef,
    ) -> Self {
        Self {
            reference: TileRef::new(x as i16, y as i16),
            kind: TileKind::Normal,
            changing: false,
            x: x as i16,
            y: y as i16,
            block,
            floor,
            overlay,
            build: None,
            data: 0,
            floor_data: 0,
            overlay_data: 0,
            extra_data: 0,
        }
    }
    pub fn with_editor_blocks(
        x: i32,
        y: i32,
        floor: ContentRef,
        overlay: ContentRef,
        block: ContentRef,
    ) -> Self {
        Self {
            kind: TileKind::Editor,
            ..Self::with_blocks(x, y, floor, overlay, block)
        }
    }
    pub fn is_editor_tile(&self) -> bool {
        self.kind == TileKind::Editor
    }
    pub fn pos(&self) -> TilePosition {
        ((self.x as i32) << 16) | (self.y as u16 as i32)
    }
    pub fn array(&self, world_width: i32) -> usize {
        (self.x as i32 + self.y as i32 * world_width) as usize
    }
    pub fn worldx(&self) -> f32 {
        self.x as f32 * TILE_SIZE
    }
    pub fn worldy(&self) -> f32 {
        self.y as f32 * TILE_SIZE
    }
    pub fn drawx(&self, block: &Block) -> f32 {
        self.worldx() + block.offset
    }
    pub fn drawy(&self, block: &Block) -> f32 {
        self.worldy() + block.offset
    }
    pub fn relative_to(&self, x: i32, y: i32) -> i8 {
        Self::relative(self.x as i32, self.y as i32, x, y)
    }
    pub fn relative(x: i32, y: i32, cx: i32, cy: i32) -> i8 {
        if x == cx && y == cy - 1 {
            1
        } else if x == cx && y == cy + 1 {
            3
        } else if x == cx - 1 && y == cy {
            0
        } else if x == cx + 1 && y == cy {
            2
        } else {
            -1
        }
    }
    pub fn relative_float(x: f32, y: f32, cx: f32, cy: f32) -> i8 {
        if (x - cx).abs() > (y - cy).abs() {
            if x <= cx - 1.0 {
                return 0;
            }
            if x >= cx + 1.0 {
                return 2;
            }
        } else {
            if y <= cy - 1.0 {
                return 1;
            }
            if y >= cy + 1.0 {
                return 3;
            }
        }
        -1
    }
    pub fn absolute_relative_to(&self, cx: i32, cy: i32, size: i32) -> i8 {
        let offset = if size % 2 == 1 { 0.0 } else { 0.5 };
        Self::relative_float(
            self.x as f32 + offset,
            self.y as f32 + offset,
            cx as f32,
            cy as f32,
        )
    }
    pub fn adjacent_to(&self, other: &Self) -> bool {
        self.relative_to(other.x as i32, other.y as i32) != -1
    }
    pub fn passable(&self, block: &Block, floor: &Block) -> bool {
        !((floor.solid && (block.is_air() || block.solidifes))
            || (block.solid && !block.destructible && !block.update))
    }
    pub fn solid(&self, block: &Block, floor: &Block, building_solid: bool) -> bool {
        block.solid || floor.solid || (self.build.is_some() && building_solid)
    }
    pub fn breakable(&self, block: &Block) -> bool {
        block.destructible || block.breakable || block.update
    }
    pub fn static_darkness(&self, block: &Block) -> i8 {
        if block.solid && block.fills_tile && !block.synthetic() {
            self.data
        } else {
            0
        }
    }
    pub fn leg_solid(&self, block: &Block, floor: &Block) -> bool {
        self.static_darkness(block) >= 2 || (floor.solid && block.is_air())
    }
    pub fn get_packed_data(&self) -> i64 {
        (self.extra_data as u32 as i64)
            | ((self.data as u8 as i64) << 32)
            | ((self.floor_data as u8 as i64) << 40)
            | ((self.overlay_data as u8 as i64) << 48)
    }
    pub fn set_packed_data(&mut self, packed: i64) {
        self.extra_data = packed as i32;
        self.data = (packed >> 32) as i8;
        self.floor_data = (packed >> 40) as i8;
        self.overlay_data = (packed >> 48) as i8;
    }
}
