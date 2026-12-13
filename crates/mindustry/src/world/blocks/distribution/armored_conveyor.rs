// Source: core/src/mindustry/world/blocks/distribution/ArmoredConveyor.java

use super::{ConveyorBuild, ItemWorld, TransportKind};
use crate::TilePosition;

pub fn accept_item(
    state: &ConveyorBuild,
    world: &impl ItemWorld,
    position: TilePosition,
    source: TilePosition,
) -> bool {
    state.accept_item(world, position, source)
        && (world.kind(source) == TransportKind::Conveyor
            || world.facing_direction(source, position) == world.building(position).rotation)
}
