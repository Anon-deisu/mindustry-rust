// Source: core/src/mindustry/world/blocks/distribution/OverflowGate.java

use super::ItemWorld;
use crate::{ContentId, TilePosition};

#[derive(Debug, Clone, Copy)]
pub struct OverflowGate {
    pub speed: f32,
    pub invert: bool,
}
impl Default for OverflowGate {
    fn default() -> Self {
        Self {
            speed: 1.0,
            invert: false,
        }
    }
}

pub struct OverflowGateBuild;

impl OverflowGateBuild {
    pub const VERSION: u8 = 4;

    pub fn tile_target(
        block: &OverflowGate,
        world: &impl ItemWorld,
        position: TilePosition,
        source: TilePosition,
        item: ContentId,
        rotation: &mut i32,
        flip: bool,
    ) -> Option<TilePosition> {
        let incoming = world.facing_direction(source, position);
        if incoming == -1 {
            return None;
        }
        let direction = (incoming + 2) % 4;
        let b = world.building(position);
        let from_instant = world.block(world.building(source).block).instant_transfer;
        let can_accept = |id: TilePosition| {
            world.building(id).team == b.team
                && !(from_instant && world.block(world.building(id).block).instant_transfer)
                && world.accept_item(id, position, item)
        };
        let forward = world.nearby(position, (direction + 2) % 4);
        let can_forward = forward.is_some_and(can_accept);
        let inverted = block.invert == b.enabled;
        if !can_forward || inverted {
            let a = world.nearby(position, (direction - 1).rem_euclid(4));
            let b = world.nearby(position, (direction + 1).rem_euclid(4));
            let accepts_a = a.is_some_and(can_accept);
            let accepts_b = b.is_some_and(can_accept);
            match (accepts_a, accepts_b) {
                (false, false) => {
                    if inverted && can_forward {
                        forward
                    } else {
                        None
                    }
                }
                (true, false) => a,
                (false, true) => b,
                (true, true) => {
                    let result = if *rotation & (1 << direction) == 0 {
                        a
                    } else {
                        b
                    };
                    if flip {
                        *rotation ^= 1 << direction;
                    }
                    result
                }
            }
        } else {
            forward
        }
    }

    pub fn accept_item(
        block: &OverflowGate,
        world: &impl ItemWorld,
        position: TilePosition,
        source: TilePosition,
        item: ContentId,
    ) -> bool {
        let mut rotation = world.building(position).rotation;
        Self::tile_target(block, world, position, source, item, &mut rotation, false).is_some_and(
            |target| {
                world.accept_item(target, position, item)
                    && world.building(target).team == world.building(position).team
            },
        )
    }

    pub fn handle_item(
        block: &OverflowGate,
        world: &mut impl ItemWorld,
        position: TilePosition,
        source: TilePosition,
        item: ContentId,
    ) {
        let mut rotation = world.building(position).rotation;
        let target = Self::tile_target(block, world, position, source, item, &mut rotation, true);
        world.building_mut(position).rotation = rotation;
        if let Some(target) = target {
            world.handle_item(target, position, item);
        }
    }
}
