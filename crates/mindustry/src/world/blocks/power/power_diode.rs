// Source: core/src/mindustry/world/blocks/power/PowerDiode.java

use super::{PowerGraph, PowerWorld};
use crate::{
    TilePosition,
    arc::math::geom::Geometry,
    core::World,
    entities::{Unit, UnitCombatAccess},
    world::{Block, Building, BuildingRef, meta::BlockGroup},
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
                let graph = world.power_graph(building.power.as_ref().unwrap().graph);
                return graph.last_power_stored() / graph.total_battery_capacity(world);
            }
        }
        0.0
    }

    pub fn update(world: &mut World, position: TilePosition) {
        let building = world.build_at(position).unwrap();
        if let Some((back, front)) = Self::endpoints(world, building) {
            Self::update_graphs(world, back, front);
        }
    }

    pub(crate) fn update_ref(
        world: &mut World,
        access: &UnitCombatAccess<'_>,
        receiver: &BuildingRef,
        detached_unit: Option<&Unit>,
    ) {
        let building = crate::world::blocks::defense::block_unit_world::resolve_building(
            world, access, receiver, detached_unit, None,
        );
        if let Some((back, front)) = Self::endpoints(world, building) {
            Self::update_graphs(world, back, front);
        }
    }

    /// Building.front/back use the original receiver's tile, including
    /// Vars.emptyTile on a payload. It need not occupy that tile in World.
    fn endpoints(world: &World, building: &Building) -> Option<(i32, i32)> {
        let distance = world.resolve_block(&building.block).size / 2 + 1;
        let direction = Geometry::d4(building.rotation);
        let dx = direction.x * distance;
        let dy = direction.y * distance;
        let front = world.build(building.tile_x() + dx, building.tile_y() + dy)?;
        let back = world.build(building.tile_x() - dx, building.tile_y() - dy)?;
        if !world.resolve_block(&back.block).has_power
            || !world.resolve_block(&front.block).has_power
            || back.team != building.team
            || front.team != building.team
        {
            return None;
        }
        let back_id = back.power.as_ref().unwrap().graph;
        let front_id = front.power.as_ref().unwrap().graph;
        (back_id != front_id).then_some((back_id, front_id))
    }

    fn update_graphs(world: &mut World, back_id: i32, front_id: i32) {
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
