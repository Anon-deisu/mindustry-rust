// Source: core/src/mindustry/world/blocks/liquid/LiquidRouter.java

use super::LiquidWorld;

#[derive(Debug, Clone, Copy, Default)]
pub struct LiquidRouter {
    pub liquid_padding: f32,
}
use crate::{ContentId, TilePosition};

#[derive(Debug, Clone, Copy, Default)]
pub struct LiquidRouterBuild;
impl LiquidRouterBuild {
    pub fn accept_liquid(
        world: &impl LiquidWorld,
        position: TilePosition,
        liquid: ContentId,
    ) -> bool {
        let liquids = world.building(position).liquids.as_ref().unwrap();
        liquids.current() == liquid || liquids.current_amount() < 0.2
    }
    pub fn update(world: &mut impl LiquidWorld, position: TilePosition) {
        let current = world.building(position).liquids.as_ref().unwrap().current();
        world.dump_liquid(position, current);
    }
}
