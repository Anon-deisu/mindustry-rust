pub mod bridge_render;
pub mod bridge_runtime;
pub mod buffered_item_bridge;
pub mod conveyor;
pub mod item_bridge;
pub use buffered_item_bridge::{BufferedItemBridge, BufferedItemBridgeBuild};
pub use item_bridge::{ItemBridge, ItemBridgeBuild};
pub mod direction_bridge;
pub mod direction_liquid_bridge;
pub mod directional_unloader;
pub mod duct_bridge;
pub use direction_bridge::{DirectionBridge, DirectionBridgeBuild};
pub use direction_liquid_bridge::DirectionLiquidBridge;
pub use duct_bridge::{DuctBridge, DuctBridgeBuild};
pub mod duct;
pub use directional_unloader::{DirectionalUnloader, DirectionalUnloaderBuild};
pub mod duct_junction;
pub mod duct_router;
pub mod overflow_duct;
pub use duct::{Duct, DuctBuild};
pub use duct_junction::{DuctJunction, DuctJunctionBuild};
pub use duct_router::{DuctRouter, DuctRouterBuild};
pub use overflow_duct::{OverflowDuct, OverflowDuctBuild};
pub mod armored_conveyor;
pub mod junction;
pub mod launch_runtime;
pub mod metadata;
pub mod overflow_gate;
pub mod payload_runtime;
pub mod payload_transfer;
pub mod plan_render;
pub mod render;
pub mod router;
pub mod router_control;
pub mod runtime;
pub(crate) mod transport_init;
pub mod sorter;
pub mod stack_router;
pub mod stack_runtime;
pub use stack_router::{StackRouter, StackRouterBuild};
pub mod stack_conveyor;
pub use stack_conveyor::{StackConveyor, StackConveyorBuild, StackConveyorState};
pub mod state_io;

pub use conveyor::{Conveyor, ConveyorActivity, ConveyorBuild, ConveyorWorld};
pub use junction::{Junction, JunctionBuild};
pub use overflow_gate::{OverflowGate, OverflowGateBuild};
pub use router::{Router, RouterBuild, RouterControl};
pub use sorter::{Sorter, SorterBuild};

use crate::world::{Block, Building};
use crate::{ContentId, TilePosition};

/// Java subclass checks needed by the distribution algorithms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    Other,
    Router,
    OverflowGate,
    Conveyor,
    Duct,
    Junction,
}

/// Spatial transport queries, independent of item acceptance or mutation.
/// Rendering, power and liquid bridge links do not need a transfer context.
pub trait TransportWorldView<K: Copy + Eq = TilePosition> {
    fn building(&self, position: K) -> &Building;
    fn same_at(&self, object: K, tile: TilePosition) -> bool;
    fn block(&self, reference: &crate::ctype::ContentRef) -> &Block;
    fn kind(&self, position: K) -> TransportKind;
    fn nearby(&self, position: K, direction: i32) -> Option<K>;
    fn facing_direction(&self, source: K, destination: K) -> i32;
}

/// Building.relativeToEdge uses the receiver's absolute direction to the
/// facing tile of the other block, including links spanning several tiles.
fn relative_to_edge<K: Copy + Eq>(
    world: &impl TransportWorldView<K>,
    position: K,
    other: K,
) -> i32 {
    let receiver = world.building(position);
    let source = world.building(other);
    let size = world.block(&source.block).size;
    let edge = |from: i32, to: i32| from + (to - from).clamp(-(size - 1) / 2, size / 2);
    item_bridge::relative_coordinates(
        world,
        position,
        edge(source.tile_x(), receiver.tile_x()),
        edge(source.tile_y(), receiver.tile_y()),
    )
}

/// Building.nearby(int) steps from the anchor, even for a multiblock.
fn nearby_tile<'a>(
    world: &'a crate::core::World,
    building: &Building,
    direction: i32,
) -> Option<&'a crate::world::Tile> {
    let (dx, dy) = match direction {
        0 => (1, 0),
        1 => (0, 1),
        2 => (-1, 0),
        3 => (0, -1),
        _ => return None,
    };
    world.tile(building.tile_x() + dx, building.tile_y() + dy)
}

// Existing canonical item views are also spatial views. Forwarding preserves
// their reference resolver rather than rebuilding identities from tile slots.
impl<K: Copy + Eq, T: ItemWorldView<K> + ?Sized> TransportWorldView<K> for T {
    fn building(&self, position: K) -> &Building {
        ItemWorldView::building(self, position)
    }
    fn same_at(&self, object: K, tile: TilePosition) -> bool {
        ItemWorldView::same_at(self, object, tile)
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &Block {
        ItemWorldView::block(self, reference)
    }
    fn kind(&self, position: K) -> TransportKind {
        ItemWorldView::kind(self, position)
    }
    fn nearby(&self, position: K, direction: i32) -> Option<K> {
        ItemWorldView::nearby(self, position, direction)
    }
    fn facing_direction(&self, source: K, destination: K) -> i32 {
        ItemWorldView::facing_direction(self, source, destination)
    }
}

/// Runtime dispatch boundary for actual building subclasses. Accept/handle
/// calls must dispatch to the destination's implementation, not just inventory.
pub trait ItemWorldView<K: Copy + Eq = TilePosition> {
    fn items(&self) -> &crate::type_::ItemStore;
    fn building(&self, position: K) -> &Building;
    /// Compare a cached tile target with the actual source object.
    fn same_at(&self, object: K, tile: TilePosition) -> bool {
        self.building(object).tile == tile
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &Block;
    fn kind(&self, position: K) -> TransportKind;
    fn nearby(&self, position: K, direction: i32) -> Option<K>;
    fn proximity(&self, position: K) -> Vec<K>;
    /// Direction from the source's facing edge toward the destination (0 E, 1 N, 2 W, 3 S).
    fn facing_direction(&self, source: K, destination: K) -> i32;
    /// Building.relativeTo uses the source center, not its nearest facing edge.
    fn relative_direction(&self, source: K, destination: K) -> i32;
    fn accept_item(
        &self,
        destination: K,
        source: K,
        item: &crate::ctype::ContentRef,
        item_context: crate::world::ItemContext<'_>,
    ) -> bool;
}

pub trait ItemWorld<K: Copy + Eq = TilePosition>: ItemWorldView<K> {
    fn building_mut(&mut self, position: K) -> &mut Building;
    fn handle_item(
        &mut self,
        destination: K,
        source: K,
        item: &crate::ctype::ContentRef,
        item_context: crate::world::ItemContext<'_>,
    );
}

pub mod mass_driver;
pub use mass_driver::{MassDriver, MassDriverBuild};

pub mod mass_driver_runtime;

pub mod transfer_refs;

pub mod state_refs;
pub mod state_store;

pub mod payload_render;
pub mod stack_refs;

pub mod generic_proximity;
