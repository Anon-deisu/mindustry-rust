// Source: core/src/mindustry/world/blocks/power/PowerDiode.java

use super::{PowerGraph, PowerWorld};
use crate::{
    TilePosition,
    core::World,
    world::{Block, meta::BlockGroup},
};

#[derive(Debug, Clone, Copy, Default)]
pub struct PowerDiode;

impl PowerDiode {
    pub fn apply(&self, block: &mut Block) {
        block.rotate = true;
        block.update = true;
        block.solid = true;
        block.insulated = true;
        block.group = BlockGroup::Power;
        block.no_update_disabled = true;
        block.schematic_priority = 10;
        block.env_enabled |= crate::world::meta::env::SPACE;
    }

    pub fn bar(world: &World, tile: Option<TilePosition>) -> f32 {
        if let Some(building) = tile.and_then(|position| world.build_at(position)) {
            if world.resolve_block(&building.block).has_power {
                let graph = &world.logistics.graphs[&building.power.as_ref().unwrap().graph];
                return graph.last_power_stored() / graph.total_battery_capacity(world);
            }
        }
        0.0
    }

    pub fn update(world: &mut World, position: TilePosition) {
        let building = world.build_at(position).unwrap();
        let team = building.team;
        let rotation = building.rotation;
        let Some(front) = crate::world::blocks::distribution::TransportWorldView::nearby(
            world, position, rotation,
        ) else {
            return;
        };
        let Some(back) = crate::world::blocks::distribution::TransportWorldView::nearby(
            world,
            position,
            (rotation + 2) % 4,
        ) else {
            return;
        };
        let back = world.build_at(back).unwrap();
        let front = world.build_at(front).unwrap();
        if !world.resolve_block(&back.block).has_power
            || !world.resolve_block(&front.block).has_power
            || back.team != team
            || front.team != team
        {
            return;
        }
        let back_id = back.power.as_ref().unwrap().graph;
        let front_id = front.power.as_ref().unwrap().graph;
        if back_id == front_id {
            return;
        }
        let mut back = world.logistics.graphs.remove(&back_id).unwrap();
        let mut front = world.logistics.graphs.remove(&front_id).unwrap();
        Self::transfer(&mut back, &mut front, world);
        world.logistics.graphs.insert(back_id, back);
        world.logistics.graphs.insert(front_id, front);
    }

    pub fn transfer(
        back: &mut PowerGraph,
        front: &mut PowerGraph,
        world: &mut impl PowerWorld,
    ) -> f32 {
        if back.id() == front.id() {
            return 0.0;
        }
        let back_stored = back.battery_stored(world);
        let back_capacity = back.total_battery_capacity(world);
        let front_stored = front.battery_stored(world);
        let front_capacity = front.total_battery_capacity(world);
        if back_stored / back_capacity <= front_stored / front_capacity {
            return 0.0;
        }
        let target_percentage = (front_stored + back_stored) / (front_capacity + back_capacity);
        let amount = crate::arc::math::Mathf::clamp_range(
            (target_percentage * front_capacity - front_stored) / 2.0,
            0.0,
            front_capacity - front_stored,
        );
        back.transfer_power(world, -amount);
        front.transfer_power(world, amount);
        amount
    }
}
