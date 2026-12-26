// Source: core/src/mindustry/world/blocks/distribution/OverflowGate.java
use super::ItemWorldView;
use crate::world::ItemContext;

use super::ItemWorld;
use crate::ContentId;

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

    pub fn tile_target<K: Copy + Eq>(
        block: &OverflowGate,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
        item: ContentId,
        rotation: &mut i32,
        flip: bool,
        item_context: ItemContext<'_>,
    ) -> Option<K> {
        let incoming = world.facing_direction(source, position);
        if incoming == -1 {
            return None;
        }
        let direction = (incoming + 2) % 4;
        let b = world.building(position);
        let from_instant = world.block(&world.building(source).block).instant_transfer;
        let can_accept = |id: K| {
            world.building(id).team == b.team
                && !(from_instant && world.block(&world.building(id).block).instant_transfer)
                && world.accept_item(id, position, item, item_context)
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

    pub fn accept_item<K: Copy + Eq>(
        block: &OverflowGate,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
        item: ContentId,
        item_context: ItemContext<'_>,
    ) -> bool {
        let mut rotation = world.building(position).rotation;
        Self::tile_target(
            block,
            world,
            position,
            source,
            item,
            &mut rotation,
            false,
            item_context,
        )
        .is_some_and(|target| {
            world.accept_item(target, position, item, item_context)
                && world.building(target).team == world.building(position).team
        })
    }

    pub fn handle_item<K: Copy + Eq>(
        block: &OverflowGate,
        world: &mut impl ItemWorld<K>,
        position: K,
        source: K,
        item: ContentId,
        item_context: ItemContext<'_>,
    ) {
        let mut rotation = world.building(position).rotation;
        let target = Self::tile_target(
            block,
            world,
            position,
            source,
            item,
            &mut rotation,
            true,
            item_context,
        );
        world.building_mut(position).rotation = rotation;
        if let Some(target) = target {
            world.handle_item(target, position, item, item_context);
        }
    }
}
