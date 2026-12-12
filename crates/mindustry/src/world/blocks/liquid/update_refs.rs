// Source: core/src/mindustry/world/blocks/distribution/DirectionLiquidBridge.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
use crate::{
    arc::math::Mathf,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        BuildingRef,
        blocks::{
            defense::block_unit_world::{resolve_building, resolve_building_mut},
            distribution::{
                direction_bridge::DirectionBridgeBuild, runtime::LogisticsState, state_refs,
            },
        },
    },
};
use std::io;

fn bridge_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    receiver: &BuildingRef,
) -> &'a DirectionBridgeBuild {
    match state_refs::state(world, access, receiver, None, None).unwrap() {
        LogisticsState::DuctBridge(state) => &state.bridge,
        LogisticsState::DirectionLiquidBridge(state) => state,
        _ => unreachable!(),
    }
}
fn bridge_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    receiver: &BuildingRef,
) -> &'a mut DirectionBridgeBuild {
    match state_refs::state_mut(world, access, receiver, None, None).unwrap() {
        LogisticsState::DuctBridge(state) => &mut state.bridge,
        LogisticsState::DirectionLiquidBridge(state) => state,
        _ => unreachable!(),
    }
}

/// Both DirectionBridge subclasses retain their actual occupied receivers.
pub fn clean_occupied(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    receiver: &BuildingRef,
) {
    for direction in 0..4 {
        let occupied = bridge_state(world, access, receiver).occupied[direction].clone();
        if let Some(other) = occupied {
            let building = resolve_building(world, access, &other, None, None);
            let valid = building.rotation == direction as i32
                && world.building_is_valid(building)
                && bridge_state(world, access, &other).last_link.as_ref() == Some(receiver);
            if !valid {
                bridge_state_mut(world, access, receiver).occupied[direction] = None;
            }
        }
    }
}

pub fn direction_bridge(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    range: i32,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let link = crate::world::blocks::distribution::direction_bridge::DirectionBridge::find_link_ref(
        world, access, receiver, range,
    );
    bridge_state_mut(world, access, receiver).last_link = link.clone();
    if let Some(target) = link.as_ref() {
        let current = resolve_building(world, access, receiver, None, None)
            .liquids
            .as_ref()
            .unwrap()
            .current().clone();
        super::transfer_refs::move_liquid_ref(
            world, combat, access, frame, receiver, target, &current, delta, detached_unit.as_deref_mut(), None,
        )?;
        // Source evaluates rotation after the synchronous moveLiquid call.
        let rotation = resolve_building(world, access, receiver, None, None).rotation;
        bridge_state_mut(world, access, target).occupied[(rotation % 4) as usize] =
            Some(receiver.clone());
    }
    if link.is_none()
        && resolve_building(world, access, receiver, None, None)
            .liquids
            .as_ref()
            .unwrap()
            .current_amount()
            > 0.0001
    {
        // timerFlow is allocated by the constructor, not by the current timers capacity.
        let timer_flow =
            crate::world::blocks::distribution::DirectionLiquidBridge::TIMER_FLOW;
        let time = world.time;
        if resolve_building_mut(world, access, receiver, None, None).timer(timer_flow, 1.0, time) {
            let current = resolve_building(world, access, receiver, None, None)
                .liquids
                .as_ref()
                .unwrap()
                .current().clone();
            super::transfer_refs::move_liquid_forward_ref(
                world, combat, access, frame, receiver, false, &current, delta, detached_unit, None,
            )?;
        }
    }
    clean_occupied(world, access, receiver);
    Ok(())
}

pub fn conduit(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    leaks: bool,
    delta: f32,
) -> io::Result<()> {
    let building = resolve_building(world, access, receiver, None, None);
    let fraction = building.liquids.as_ref().unwrap().current_amount()
        / world.resolve_block(&building.block).liquid_capacity;
    let LogisticsState::Conduit(state) =
        state_refs::state_mut(world, access, receiver, None, None).unwrap()
    else {
        unreachable!()
    };
    state.smooth_liquid = Mathf::lerp_delta(state.smooth_liquid, fraction, 0.05, delta);
    let timer_flow = super::conduit::TIMER_FLOW;
    let time = world.time;
    if resolve_building(world, access, receiver, None, None)
        .liquids
        .as_ref()
        .unwrap()
        .current_amount()
        > 0.0001
        && resolve_building_mut(world, access, receiver, None, None).timer(timer_flow, 1.0, time)
    {
        let current = resolve_building(world, access, receiver, None, None)
            .liquids
            .as_ref()
            .unwrap()
            .current().clone();
        super::transfer_refs::move_liquid_forward_ref(
            world, combat, access, frame, receiver, leaks, &current, delta, None, None,
        )?;
        resolve_building_mut(world, access, receiver, None, None).no_sleep();
    } else {
        resolve_building_mut(world, access, receiver, None, None).sleep(delta);
    }
    Ok(())
}
