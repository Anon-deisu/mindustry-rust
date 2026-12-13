// Source: core/src/mindustry/world/blocks/liquid/ArmoredConduit.java

use super::ConduitBuild;
use crate::ctype::ContentRef;

pub fn defaults() -> super::Conduit {
    super::Conduit {
        pad_corners: true,
        leaks: false,
        ..super::Conduit::default()
    }
}

pub fn accept_liquid<K: Copy + Eq>(
    state: &ConduitBuild,
    world: &impl super::LiquidWorldView<K>,
    position: K,
    source: K,
    liquid: &ContentRef,
) -> bool {
    let from = world.building(source);
    let to = world.building(position);
    state.accept_liquid(world, position, source, liquid)
        && (to.tile_ref_opt().is_none()
            || world.is_conduit(source)
            || world.is_liquid_junction(source)
            || world.block(&from.block).subclass.as_deref() == Some("DirectionLiquidBridge")
            || world.relative_direction(source, position) == to.rotation
            || !world.proximity_contains(source, position))
}
