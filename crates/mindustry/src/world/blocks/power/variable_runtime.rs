// Source: core/src/mindustry/world/blocks/power/VariableReactor.java
use crate::{
    arc::math::Mathf,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        BuildingRef,
        blocks::{
            defense::block_unit_world,
            distribution::runtime::{LogisticsBlock, LogisticsState},
        },
        consumers::ConsumptionState,
    },
};
use std::io;

pub fn update(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
) -> io::Result<()> {
    update_ref(world, combat, access, frame, receiver, delta, None)
}

/// Building.updatePayload invokes the same Building.update consumption pass,
/// with the reactor's complete state still owned by its real carrier.
pub fn update_payload_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let pass = super::reactor_runtime::with_reactor_detached(
        world,
        access,
        receiver,
        detached_unit.as_deref_mut(),
        |building, state, block, config, content, _, _| {
            let LogisticsBlock::VariableReactor(config) = config else {
                unreachable!()
            };
            let LogisticsState::VariableReactor(state) = state else {
                unreachable!()
            };
            building.update_time_scale(delta);
            let mut consumption = ConsumptionState::base(building);
            consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
            building.update_consumption_with_multiplier(
                block,
                delta,
                consumption,
                content,
                |building| state.update_efficiency_multiplier(config, building, delta),
            )
        },
    );
    if let Some(pass) = pass {
        pass.finish(
            world,
            combat,
            access,
            frame,
            detached_unit.as_deref_mut(),
            None,
        )?;
    }
    let building =
        block_unit_world::resolve_building(world, access, receiver, detached_unit.as_deref(), None);
    if building.enabled || !world.resolve_block(&building.block).no_update_disabled {
        update_ref(world, combat, access, frame, receiver, delta, detached_unit)?;
    }
    Ok(())
}

fn update_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let (heat, side_heat, _) =
        crate::world::blocks::heat::runtime::calculate_heat_ref_with_detached(
            world,
            access,
            receiver,
            detached_unit.as_deref_mut(),
        );
    let unstable = super::reactor_runtime::with_reactor_detached(
        world,
        access,
        receiver,
        detached_unit.as_deref_mut(),
        |building, state, _, config, _, _, _| {
            let LogisticsBlock::VariableReactor(config) = config else {
                unreachable!()
            };
            let LogisticsState::VariableReactor(state) = state else {
                unreachable!()
            };
            state.heat = heat;
            state.side_heat = side_heat;
            state.base.production_efficiency = building.efficiency;
            state.warmup = Mathf::lerp_delta(
                state.warmup,
                if state.base.production_efficiency > 0.0 {
                    1.0
                } else {
                    0.0
                },
                config.warmup_speed,
                delta,
            );
            state.instability >= 1.0
        },
    );
    if unstable {
        block_unit_world::kill_building_ref(
            world,
            combat,
            access,
            frame,
            receiver,
            detached_unit.as_deref_mut(),
            None,
        )?;
    }
    let effect = super::reactor_runtime::with_reactor_detached(
        world,
        access,
        receiver,
        detached_unit,
        |building, state, _, config, _, _, random| {
            let LogisticsBlock::VariableReactor(config) = config else {
                unreachable!()
            };
            let LogisticsState::VariableReactor(state) = state else {
                unreachable!()
            };
            state.total_progress += state.base.production_efficiency * delta;
            if Mathf::chance_delta(random, (config.effect_chance * state.warmup) as f64, delta) {
                Some((
                    building.x,
                    building.y,
                    config.effect.clone(),
                    config.effect_color,
                ))
            } else {
                None
            }
        },
    );
    if let Some((x, y, name, color)) = effect {
        frame.emit_position_effect(world, &name, x, y, 0.0, color);
    }
    Ok(())
}
