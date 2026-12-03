// Source: core/src/mindustry/world/blocks/power/VariableReactor.java
use crate::{
    arc::math::Mathf,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
    world::{
        BuildingRef,
        blocks::{
            defense::block_unit_world,
            distribution::runtime::{LogisticsBlock, LogisticsState},
        },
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
    let (heat, side_heat, _) =
        crate::world::blocks::heat::runtime::calculate_heat_ref(world, access, receiver);
    let unstable = super::reactor_runtime::with_reactor(
        world,
        access,
        receiver,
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
        block_unit_world::kill_building_ref(world, combat, access, frame, receiver, None, None)?;
    }
    let effect = super::reactor_runtime::with_reactor(
        world,
        access,
        receiver,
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
