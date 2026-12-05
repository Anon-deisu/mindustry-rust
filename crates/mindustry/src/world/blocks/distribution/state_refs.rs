// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/world/blocks/storage/StorageBlock.java
use super::runtime::{LogisticsBlock, LogisticsState};
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{Unit, UnitCombatAccess},
    world::{
        Building, BuildingRef,
        blocks::defense::block_unit_world,
        building_ref::{BuildingRefParts, BuildingRefPartsMut, find_in_unit},
    },
};

pub fn state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a Unit>,
    _detached_building: Option<&'a Building>,
) -> Option<&'a LogisticsState> {
    if let Some(state) = world.logistics.states.get_ref(reference) {
        return Some(state);
    }
    let parts = BuildingRefParts {
        buildings: &world.buildings,
        retired_buildings: &world.retired_buildings,
        payloads: &world.payloads.states,
        units: &access.units,
        block_units: &access.block_units,
        retired_units: &access.retired_units,
    };
    detached_unit
        .and_then(|unit| find_in_unit(unit, reference))
        .or_else(|| parts.find_payload(reference))
        .and_then(|payload| payload.logistics.as_deref())
}
pub fn state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a mut Unit>,
    _detached_building: Option<&'a mut Building>,
) -> Option<&'a mut LogisticsState> {
    if world.logistics.states.get_ref(reference).is_some() {
        return world.logistics.states.get_ref_mut(reference);
    }
    let units = &mut *access.world;
    BuildingRefPartsMut {
        buildings: &mut world.buildings,
        retired_buildings: &mut world.retired_buildings,
        payloads: &mut world.payloads.states,
        units: &mut units.units,
        block_units: &mut units.block_units,
        retired_units: &mut units.retired_units,
    }
    .find_payload(reference, detached_unit, None)
    .and_then(|payload| payload.logistics.as_deref_mut())
}

pub fn incinerate_effect(
    world: &mut World,
    access: &UnitCombatAccess<'_>,
    destination: &BuildingRef,
    source: &BuildingRef,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) {
    if !crate::arc::math::Mathf::chance(&mut world.rng, 0.3) {
        return;
    }
    let building = block_unit_world::resolve_building(
        world,
        access,
        destination,
        detached_unit,
        detached_building,
    );
    let from =
        block_unit_world::resolve_building(world, access, source, detached_unit, detached_building);
    let edge = crate::world::edges::get_facing_edge(
        &world.tiles,
        world.resolve_block(&from.block).size,
        from.tile_x(),
        from.tile_y(),
        building.tile_x(),
        building.tile_y(),
    );
    let edge2 = crate::world::edges::get_facing_edge(
        &world.tiles,
        world.resolve_block(&building.block).size,
        building.tile_x(),
        building.tile_y(),
        from.tile_x(),
        from.tile_y(),
    );
    if let (Some(edge), Some(edge2)) = (edge, edge2) {
        if building.was_visible {
            let (position, x, y) = (
                building.tile,
                (edge.worldx() + edge2.worldx()) / 2.0,
                (edge.worldy() + edge2.worldy()) / 2.0,
            );
            world
                .logistics
                .power_events
                .push(crate::world::blocks::power::PowerEvent::Effect {
                    position,
                    name: "coreBurn".into(),
                    x,
                    y,
                });
        }
    }
}
pub fn handle_core_item(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    destination: &BuildingRef,
    source: &BuildingRef,
    item: ContentId,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) {
    let building = block_unit_world::resolve_building(
        world,
        access,
        destination,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let definition = world.logistics.definitions[&building.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::Core(config) = &*definition_body else {
        unreachable!()
    };
    let incinerate = config.incinerate_non_buildable && !world.items[item as usize].buildable;
    drop(definition_body);
    let team = building.team;
    if team == frame.state.rules.default_team {
        *frame.state.stats.core_item_count.entry(item).or_insert(0) += 1;
    }
    let LogisticsState::Core(core) = state(
        world,
        access,
        destination,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .unwrap() else {
        unreachable!()
    };
    let full = building.items.as_ref().unwrap().get(item) >= core.storage_capacity;
    let no_effect = core.no_effect;
    if frame.services.net.server() || !frame.services.net.active() {
        if team == frame.state.rules.default_team && frame.state.is_campaign() && !incinerate {
            let sector = frame.state.rules.sector.unwrap();
            frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
                .info
                .handle_core_item(item, 1, world.item_count);
        }
        if full || incinerate {
            if !no_effect {
                incinerate_effect(
                    world,
                    access,
                    destination,
                    source,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
            }
            let LogisticsState::Core(core) = state_mut(
                world,
                access,
                destination,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )
            .unwrap() else {
                unreachable!()
            };
            core.no_effect = false;
        } else {
            block_unit_world::resolve_building_mut(
                world,
                access,
                destination,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )
            .handle_item(item);
        }
    } else if ((frame.state.rules.core_incinerates && full) || incinerate) && !no_effect {
        incinerate_effect(
            world,
            access,
            destination,
            source,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let LogisticsState::Core(core) =
            state_mut(world, access, destination, detached_unit, detached_building).unwrap()
        else {
            unreachable!()
        };
        core.no_effect = false;
    }
}
pub fn stack_load_effect(
    world: &mut World,
    access: &UnitCombatAccess<'_>,
    destination: &BuildingRef,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) {
    let building = block_unit_world::resolve_building(
        world,
        access,
        destination,
        detached_unit,
        detached_building,
    );
    let definition = world.logistics.definitions[&building.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::StackConveyor(config) = &*definition_body else {
        unreachable!()
    };
    let (position, x, y, name) = (
        building.tile,
        building.x,
        building.y,
        config.load_effect.clone(),
    );
    world
        .logistics
        .power_events
        .push(crate::world::blocks::power::PowerEvent::Effect {
            position,
            x,
            y,
            name,
        });
}

fn core_account(
    world: &World,
    frame: &mut UnitFrameContext<'_, '_>,
    team: crate::TeamId,
    item: ContentId,
    amount: i32,
) {
    if team == frame.state.rules.default_team && frame.state.is_campaign() {
        let sector = frame.state.rules.sector.unwrap();
        frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
            .info
            .handle_core_item(item, amount, world.item_count);
    }
}

pub fn handle_core_stack(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    amount: i32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) {
    let building = block_unit_world::resolve_building(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let definition = world.logistics.definitions[&building.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::Core(config) = &*definition_body else {
        unreachable!()
    };
    let incinerate = config.incinerate_non_buildable && !world.items[item as usize].buildable;
    drop(definition_body);
    let LogisticsState::Core(core) = state(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .unwrap() else {
        unreachable!()
    };
    let real_amount = core.stack_amount(
        building.items.as_ref().unwrap().get(item),
        amount,
        incinerate,
    );
    let (team, was_visible, position, x, y) = (
        building.team,
        building.was_visible,
        building.tile,
        building.x,
        building.y,
    );
    block_unit_world::resolve_building_mut(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )
    .handle_stack(item, real_amount);
    if team == frame.state.rules.default_team && frame.state.is_campaign() {
        if !incinerate {
            core_account(world, frame, team, item, amount);
        }
        if real_amount == 0 && was_visible {
            world
                .logistics
                .power_events
                .push(crate::world::blocks::power::PowerEvent::Effect {
                    position,
                    name: "coreBurn".into(),
                    x,
                    y,
                });
        }
    }
}

pub fn remove_core_stack(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    amount: i32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> i32 {
    let building = block_unit_world::resolve_building_mut(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    );
    let result = building.remove_stack(item, amount);
    let team = building.team;
    core_account(world, frame, team, item, -result);
    result
}

pub fn core_item_taken(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) {
    let team = block_unit_world::resolve_building(
        world,
        access,
        reference,
        detached_unit,
        detached_building,
    )
    .team;
    core_account(world, frame, team, item, -1);
}

/// Borrow the original body and subclass slot together for a callback-free stage.
/// Synchronous transfers/events run after this borrow ends and re-resolve the reference.
pub fn with_build_state<R>(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
    visit: impl FnOnce(&mut Building, Option<&mut LogisticsState>) -> R,
) -> R {
    if let Some(building) = detached_building.filter(|building| building.reference == *reference) {
        return visit(building, world.logistics.states.get_ref_mut(reference));
    }
    let live = world
        .buildings
        .values()
        .find(|building| building.reference == *reference)
        .map(|building| building.id);
    if let Some(id) = live {
        return visit(
            world.buildings.get_mut(&id).unwrap(),
            world.logistics.states.get_ref_mut(reference),
        );
    }
    let units = &mut *access.world;
    let payload = BuildingRefPartsMut {
        buildings: &mut world.buildings,
        retired_buildings: &mut world.retired_buildings,
        payloads: &mut world.payloads.states,
        units: &mut units.units,
        block_units: &mut units.block_units,
        retired_units: &mut units.retired_units,
    }
    .find_payload(reference, detached_unit, None)
    .unwrap();
    visit(&mut payload.build, payload.logistics.as_deref_mut())
}
