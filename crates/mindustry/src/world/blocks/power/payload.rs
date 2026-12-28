// Source: core/src/mindustry/entities/comp/BuildingComp.java (updatePayload)
// Source: core/src/mindustry/world/blocks/power/PowerGenerator.java
// Source: core/src/mindustry/world/blocks/power/SolarGenerator.java
// Source: core/src/mindustry/world/blocks/power/LongPowerNode.java
use super::{PowerEnvironment, reactor_runtime::with_reactor_detached};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        BuildingRef,
        blocks::distribution::runtime::{LogisticsBlock, LogisticsState},
        consumers::ConsumptionState,
    },
};
use std::io;

/// Keep the full generator in its holder during damage. Its onDestroyed
/// override reads productionEfficiency from that same subclass object.
pub(crate) fn update_power_payload(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let pass = with_reactor_detached(
        world,
        access,
        receiver,
        detached_unit.as_deref_mut(),
        |build, _, block, _, content, _, _| {
            build.update_time_scale(delta);
            let mut consumption = ConsumptionState::base(build);
            consumption.cheating = frame.state.rules.teams.get(build.team).cheat;
            build.update_consumption(block, delta, consumption, content)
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
    with_reactor_detached(
        world,
        access,
        receiver,
        detached_unit,
        |build, state, block, definition, _, _, _| {
            if !build.enabled && block.no_update_disabled {
                return;
            }
            match (state, definition) {
                (LogisticsState::SolarGenerator(state), LogisticsBlock::SolarGenerator(config)) => {
                    let rules = &frame.state.rules;
                    config.update(
                        state,
                        build.enabled,
                        &PowerEnvironment {
                            solar_multiplier: rules.solar_multiplier,
                            lighting: rules.lighting,
                            ambient_alpha: rules.ambient_light.a,
                            attributes: frame.state.env_attrs.clone(),
                        },
                    );
                }
                (LogisticsState::LongPowerNode(state), LogisticsBlock::LongPowerNode(_)) => {
                    state.update(build, delta);
                }
                // PowerGenerator.GeneratorBuild inherits Building.updateTile.
                (LogisticsState::PowerGenerator(_), LogisticsBlock::PowerGenerator(_)) => {}
                _ => unreachable!("power payload state matches its definition"),
            }
        },
    );
    Ok(())
}
