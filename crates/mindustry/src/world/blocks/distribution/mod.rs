pub mod bridge_runtime;
pub mod bridge_render;
pub mod buffered_item_bridge;
pub mod conveyor;
pub mod item_bridge;
pub use buffered_item_bridge::{BufferedItemBridge, BufferedItemBridgeBuild};
pub use item_bridge::{ItemBridge, ItemBridgeBuild};
pub mod directional_unloader;
pub mod direction_bridge;
pub mod duct_bridge;
pub mod direction_liquid_bridge;
pub use direction_bridge::{DirectionBridge,DirectionBridgeBuild};
pub use duct_bridge::{DuctBridge,DuctBridgeBuild};
pub use direction_liquid_bridge::DirectionLiquidBridge;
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
pub mod metadata;
pub mod overflow_gate;
pub mod payload_runtime;
pub mod payload_transfer;
pub mod render;
pub mod router;
pub mod runtime;
pub mod sorter;
pub mod stack_runtime;
pub mod stack_router;
pub use stack_router::{StackRouter, StackRouterBuild};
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

/// Runtime dispatch boundary for actual building subclasses. Accept/handle
/// calls must dispatch to the destination's implementation, not just inventory.
pub trait ItemWorld {
    fn building(&self, position: TilePosition) -> &Building;
    fn building_mut(&mut self, position: TilePosition) -> &mut Building;
    fn block(&self, id: ContentId) -> &Block;
    fn kind(&self, position: TilePosition) -> TransportKind;
    fn nearby(&self, position: TilePosition, direction: i32) -> Option<TilePosition>;
    fn proximity(&self, position: TilePosition) -> Vec<TilePosition>;
    /// Direction from the source's facing edge toward the destination (0 E, 1 N, 2 W, 3 S).
    fn facing_direction(&self, source: TilePosition, destination: TilePosition) -> i32;
    fn accept_item(&self, destination: TilePosition, source: TilePosition, item: ContentId)
    -> bool;
    fn handle_item(&mut self, destination: TilePosition, source: TilePosition, item: ContentId);
}
