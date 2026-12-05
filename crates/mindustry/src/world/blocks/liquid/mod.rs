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

pub trait LiquidWorldView<K: Copy + Eq = TilePosition> {
    fn building(&self, position: K) -> &Building;
    fn block(&self, reference: &crate::ctype::ContentRef) -> &Block;
    fn nearby(&self, position: K, direction: i32) -> Option<K>;
    fn relative_direction(&self, source: K, destination: K) -> i32;
    fn proximity_contains(&self, source: K, destination: K) -> bool {
        self.building(source)
            .proximity
            .contains(&self.building(destination).object_ref())
    }
    fn is_conduit(&self, position: K) -> bool {
        matches!(self.block(&self.building(position).block).subclass.as_deref(), Some("Conduit" | "ArmoredConduit"))
    }
    fn is_liquid_junction(&self, position: K) -> bool;
    fn accept_liquid(
        &self,
        destination: K,
        source: K,
        liquid: ContentId,
    ) -> bool;
    fn liquid_destination(
        &self,
        destination: K,
        source: K,
        liquid: ContentId,
    ) -> K;
}

pub trait LiquidWorld<K: Copy + Eq = TilePosition>: LiquidWorldView<K> {
    fn building_mut(&mut self, position: K) -> &mut Building;
    fn move_liquid_forward(&mut self, position: K, leaks: bool, liquid: ContentId, frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>);
    fn flow_timer(&mut self, position: K, interval: f32) -> bool;
}

pub mod transfer_refs;

pub mod update_refs;
