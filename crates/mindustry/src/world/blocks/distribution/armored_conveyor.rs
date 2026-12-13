// Source: core/src/mindustry/world/blocks/distribution/ArmoredConveyor.java
use super::ItemWorldView;

use super::{ConveyorBuild, TransportKind};

pub fn accept_item<K: Copy + Eq>(
    state: &ConveyorBuild,
    world: &impl ItemWorldView<K>,
    position: K,
    source: K,
) -> bool {
    state.accept_item(world, position, source)
        && (world.kind(source) == TransportKind::Conveyor
            || world.facing_direction(source, position) == world.building(position).rotation)
}
