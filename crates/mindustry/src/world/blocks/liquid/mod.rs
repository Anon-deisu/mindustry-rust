pub mod armored_conduit;
pub mod conduit;
pub mod liquid_block;
pub mod liquid_bridge;
pub use liquid_bridge::LiquidBridge;
pub mod liquid_junction;
pub mod liquid_router;
pub mod render;
pub mod runtime;

pub use conduit::{Conduit, ConduitBuild};
pub use liquid_block::{LiquidTileDraw, tiled_frames};
pub use liquid_junction::LiquidJunctionBuild;
pub use liquid_router::{LiquidRouter, LiquidRouterBuild};

use crate::world::{Block, Building};
use crate::{ContentId, TilePosition};

pub trait LiquidWorld {
    fn building(&self, position: TilePosition) -> &Building;
    fn building_mut(&mut self, position: TilePosition) -> &mut Building;
    fn block(&self, id: ContentId) -> &Block;
    fn nearby(&self, position: TilePosition, direction: i32) -> Option<TilePosition>;
    fn relative_direction(&self, source: TilePosition, destination: TilePosition) -> i32;
    fn is_liquid_junction(&self, position: TilePosition) -> bool;
    fn accept_liquid(
        &self,
        destination: TilePosition,
        source: TilePosition,
        liquid: ContentId,
    ) -> bool;
    fn liquid_destination(
        &self,
        destination: TilePosition,
        source: TilePosition,
        liquid: ContentId,
    ) -> TilePosition;
    fn move_liquid_forward(&mut self, position: TilePosition, leaks: bool, liquid: ContentId);
    fn dump_liquid(&mut self, position: TilePosition, liquid: ContentId);
    fn flow_timer(&mut self, position: TilePosition, interval: f32) -> bool;
}
