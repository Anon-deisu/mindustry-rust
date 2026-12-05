// Source: core/src/mindustry/world/blocks/power/ConsumeGenerator.java

use std::io;

use super::{ConsumeGenerator, ConsumeGeneratorBuild};
use crate::{
    TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, combat_world::CombatEvent},
    game::event_type::GeneratorPressureExplodeEvent,
    world::{
        Block, Building, BuildingRef,
        blocks::{
            defense::block_unit_world,
            distribution::runtime::{LogisticsBlock, LogisticsState},
            liquid::transfer_refs::dump_liquid_ref,
        },
        consumers::{ConsumerContext, ConsumptionState},
    },
};

/// Short borrows preserve the original object across kill() and synchronous
/// event listeners, including its state after pickup or permanent removal.
fn with_generator<R>(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    visit: impl FnOnce(
        &mut Building,
        &mut ConsumeGeneratorBuild,
        &Block,
        &ConsumeGenerator,
        ConsumerContext<'_>,
        &mut Rand,
    ) -> R,
) -> R {
    super::reactor_runtime::with_reactor_detached(
        world,
        access,
        reference,
        detached_unit,
        |building, state, block, config, content, _, random| {
            let (state, config) = match (state, config) {
                (LogisticsState::ConsumeGenerator(state), LogisticsBlock::ConsumeGenerator(config)) => {
                    (state, config)
                }
                (LogisticsState::HeaterGenerator(state), LogisticsBlock::HeaterGenerator(config)) => {
                    (&mut state.consumer, &config.consumer)
                }
                _ => unreachable!("consume generator state matches its definition"),
            };
            visit(building, state, block, config, content, random)
        },
    )
}

fn effect(
    combat: &mut CombatWorld,
    random: &mut Rand,
    building: &Building,
    name: &str,
    range: f32,
) {
    // Java evaluates both Mathf.range arguments even when the effect is Fx.none.
    let x = building.x + random.random(-range, range);
    let y = building.y + random.random(-range, range);
    if name != "none" {
        combat.events.push(CombatEvent::Effect {
            name: name.into(),
            x,
            y,
            rotation: 0.0,
            color: Color::WHITE,
        });
    }
}

pub fn update(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    position: TilePosition,
    delta: f32,
) -> io::Result<()> {
    let reference = world.build_at(position).unwrap().object_ref();
    update_ref(world, combat, access, frame, &reference, delta, None)
}

/// The original payload remains in its holder throughout synchronous callbacks.
pub fn update_payload_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let update = with_generator(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        |building, state, block, _, content, _| {
            building.update_time_scale(delta);
            let mut consumption = ConsumptionState::base(building);
            consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
            consumption.trigger_valid = state.generator.generate_time > 0.0;
            if building.enabled || consumption.cheating || !block.has_consumers {
                let filter = block.consumers.iter().find(|consumer| consumer.is_item_filter())
                    .or_else(|| block.consumers.iter().find(|consumer| consumer.is_liquid_filter()));
                if let Some(filter) = filter {
                    let multiplier = filter.efficiency_multiplier(building, content);
                    if multiplier > 0.0 {
                        state.efficiency_multiplier = multiplier;
                    }
                }
            }
            building.update_consumption(block, delta, consumption, content);
            building.enabled || !block.no_update_disabled
        },
    );
    if update {
        update_ref(world, combat, access, frame, reference, delta, detached_unit)?;
    }
    Ok(())
}

fn update_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let output = with_generator(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        |building, state, block, config, content, random| {
            let valid = building.efficiency > 0.0;
            state.warmup = Mathf::lerp_delta(
                state.warmup,
                if valid { 1.0 } else { 0.0 },
                config.warmup_speed,
                delta,
            );
            state.generator.production_efficiency =
                building.efficiency * state.efficiency_multiplier;
            state.total_time += state.warmup * delta;
            if valid && Mathf::chance_delta(random, config.effect_chance as f64, delta) {
                effect(
                    combat,
                    random,
                    building,
                    &config.generate_effect,
                    config.generate_effect_range,
                );
            }
            if let Some(filter) = block
                .consumers
                .iter()
                .find(|consumer| consumer.is_item_filter())
            {
                if valid
                    && !config.item_duration_multipliers.is_empty()
                    && filter.consumed_item(building, content.items).is_some()
                {
                    let item = filter.consumed_item(building, content.items).unwrap();
                    state.item_duration_multiplier = config
                        .item_duration_multipliers
                        .get(&item)
                        .copied()
                        .unwrap_or(1.0);
                }
            }
            if block.has_items && valid && state.generator.generate_time <= 0.0 {
                building.consume(block, content);
                effect(
                    combat,
                    random,
                    building,
                    &config.consume_effect,
                    config.generate_effect_range,
                );
                state.generator.generate_time = 1.0;
            }
            config.output_liquid.as_ref().map(|output| {
                let added = Mathf::min(
                    state.generator.production_efficiency * building.delta(delta) * output.amount,
                    block.liquid_capacity - building.liquids.as_ref().unwrap().get(output.liquid),
                );
                building.liquids.as_mut().unwrap().add(output.liquid, added);
                output.liquid
            })
        },
    );
    if let Some(liquid) = output {
        dump_liquid_ref(world, combat, access, frame, reference, liquid, 2.0, -1, detached_unit.as_deref_mut(), None)?;
        let explode = with_generator(
            world,
            access,
            reference,
            detached_unit.as_deref_mut(),
            |building, _, block, config, _, _| {
                config.explode_on_full
                    && building
                        .liquids
                        .as_ref()
                        .unwrap()
                        .get(config.output_liquid.as_ref().unwrap().liquid)
                        >= block.liquid_capacity - 0.01
            },
        );
        if explode {
            block_unit_world::kill_building_ref(
                world, combat, access, frame, reference, detached_unit.as_deref_mut(), None,
            )?;
            frame.fire_event(
                world,
                access,
                &mut GeneratorPressureExplodeEvent::new(reference.clone()),
                detached_unit.as_deref_mut(),
                None,
            )?;
        }
    }
    with_generator(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        |building, state, _, config, _, _| {
            state.generator.generate_time -=
                building.delta(delta) / (config.item_duration * state.item_duration_multiplier);
        },
    );
    super::reactor_runtime::with_reactor_detached(
        world,
        access,
        reference,
        detached_unit,
        |building, state, _, config, _, _, _| {
            if let (LogisticsState::HeaterGenerator(state), LogisticsBlock::HeaterGenerator(config)) =
                (state, config)
            {
                state.update_heat(config, building, delta);
            }
        },
    );
    Ok(())
}
