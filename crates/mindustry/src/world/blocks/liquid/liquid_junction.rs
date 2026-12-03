// Source: core/src/mindustry/world/blocks/liquid/LiquidJunction.java
use super::LiquidWorldView;

use crate::ContentId;

#[derive(Debug, Clone, Copy, Default)]
pub struct LiquidJunctionBuild;
impl LiquidJunctionBuild {
    pub fn liquid_destination<K: Copy + Eq>(
        world: &impl LiquidWorldView<K>,
        position: K,
        source: K,
        liquid: ContentId,
    ) -> K {
        if !world.building(position).enabled {
            return position;
        }
        let direction = (world.relative_direction(source, position) + 4) % 4;
        if let Some(next) = world.nearby(position, direction) {
            if world.accept_liquid(next, position, liquid) || world.is_liquid_junction(next) {
                return world.liquid_destination(next, position, liquid);
            }
        }
        position
    }
}
