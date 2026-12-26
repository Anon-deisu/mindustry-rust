// Source: core/src/mindustry/world/blocks/liquid/ArmoredConduit.java

use super::ConduitBuild;
use crate::world::blocks::distribution::runtime::LogisticsState;
use crate::{ContentId, TilePosition, core::World};

pub fn defaults() -> super::Conduit {
    super::Conduit {
        pad_corners: true,
        leaks: false,
        ..super::Conduit::default()
    }
}

pub fn accept_liquid(
    state: &ConduitBuild,
    world: &World,
    position: TilePosition,
    source: TilePosition,
    liquid: ContentId,
) -> bool {
    let from = world.build_at(source).unwrap();
    let to = world.build_at(position).unwrap();
    state.accept_liquid(world, position, source, liquid)
        && (matches!(
            world.logistics.states.get(&source),
            Some(LogisticsState::Conduit(_) | LogisticsState::LiquidJunction)
        ) || world.block(from.block).subclass.as_deref() == Some("DirectionLiquidBridge")
            || world.tile_at(from.tile).unwrap().absolute_relative_to(
                to.tile_x(),
                to.tile_y(),
                world.block(from.block).size,
            ) as i32
                == to.rotation
            || !from.proximity.contains(&position))
}
