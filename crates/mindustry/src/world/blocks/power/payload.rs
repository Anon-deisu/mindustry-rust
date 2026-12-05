// Source: core/src/mindustry/world/blocks/power/ConsumeGenerator.java
// Source: core/src/mindustry/world/blocks/power/SolarGenerator.java
// Source: core/src/mindustry/world/blocks/power/ThermalGenerator.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
use super::PowerEvent;
use crate::world::blocks::distribution::runtime::{
    LogisticsBlock, LogisticsRuntime, LogisticsState,
};
use crate::{
    arc::math::Mathf,
    core::{World, runtime_context::UnitFrameContext},
    world::{
        Building,
        consumers::{ConsumerContext, ConsumptionState},
    },
};

impl LogisticsRuntime {
    /// Updates actual carried generator state without inserting a tile or
    /// changing world.build(emptyTile). Other logistics families return false.
    pub fn update_power_payload(
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        build: &mut Building,
        state: &mut LogisticsState,
        delta: f32,
    ) -> bool {
        let definition = world.logistics.definitions[&build.block.object_id()].clone();
        if !matches!(
            &*definition.borrow(),
            LogisticsBlock::SolarGenerator(_)
                | LogisticsBlock::ThermalGenerator(_)
                | LogisticsBlock::ConsumeGenerator(_)
                | LogisticsBlock::PowerNode(_)
                | LogisticsBlock::LongPowerNode(_)
                | LogisticsBlock::PowerSource(_)
                | LogisticsBlock::PowerVoid(_)
                | LogisticsBlock::Battery(_)
        ) {
            return false;
        }
        let block = world.resolve_block(&build.block);
        build.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(build);
        consumption.cheating = world.logistics.cheating_teams.contains(&build.team);
        if let LogisticsState::ConsumeGenerator(generator) = state {
            consumption.trigger_valid = generator.generator.generate_time > 0.0;
            if build.enabled || consumption.cheating || !block.has_consumers {
                let filter = {
                    let config = definition.borrow();
                    let LogisticsBlock::ConsumeGenerator(config) = &*config else {
                        unreachable!("generator state has its original generator definition")
                    };
                    config.filter_item.as_ref().or(config.filter_liquid.as_ref()).cloned()
                };
                if let Some(filter) = filter {
                    let multiplier = filter.efficiency_multiplier(
                        build,
                        ConsumerContext {
                            items: &world.items,
                            liquids: &world.liquids,
                        },
                    );
                    if multiplier > 0.0 {
                        generator.efficiency_multiplier = multiplier;
                    }
                }
            }
        }
        build.update_consumption(
            block,
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        if !build.enabled && block.no_update_disabled {
            return true;
        }
        match state {
            LogisticsState::SolarGenerator(state) => {
                let config = definition.borrow();
                let LogisticsBlock::SolarGenerator(config) = &*config else {
                    unreachable!("carried power block configuration matches its typed state")
                };
                config.update(state, build.enabled, &world.logistics.power_environment)
            }
            LogisticsState::ThermalGenerator(state) => {
                let generate_effect = {
                    let config = definition.borrow();
                    let LogisticsBlock::ThermalGenerator(config) = &*config else {
                        unreachable!("carried power block configuration matches its typed state")
                    };
                    state.generator.production_efficiency = state.sum
                        + world
                            .logistics
                            .power_environment
                            .attributes
                            .get(config.attribute);
                    (state.generator.production_efficiency > 0.1
                        && Mathf::chance_delta(&mut world.rng, config.effect_chance as f64, delta))
                        .then(|| config.generate_effect.clone())
                };
                if let Some(name) = generate_effect {
                    effect(world, frame, build, &name, 3.0);
                }
                let config = definition.borrow();
                let LogisticsBlock::ThermalGenerator(config) = &*config else {
                    unreachable!("carried power block configuration matches its typed state")
                };
                if let Some(output) = config.output_liquid {
                    let capacity = world.resolve_block(&build.block).liquid_capacity;
                    let added = (state.generator.production_efficiency
                        * build.delta(delta)
                        * output.amount)
                        .min(capacity - build.liquids.as_ref().unwrap().get(output.liquid));
                    build.liquids.as_mut().unwrap().add(output.liquid, added);
                }
            }
            LogisticsState::ConsumeGenerator(state) => {
                let valid = build.efficiency > 0.0;
                let generate_effect = {
                    let config = definition.borrow();
                    let LogisticsBlock::ConsumeGenerator(config) = &*config else {
                        unreachable!("carried power block configuration matches its typed state")
                    };
                    state.warmup += (if valid { 1.0 } else { 0.0 } - state.warmup)
                        * (config.warmup_speed * delta).clamp(0.0, 1.0);
                    state.generator.production_efficiency =
                        build.efficiency * state.efficiency_multiplier;
                    state.total_time += state.warmup * delta;
                    (valid && Mathf::chance_delta(&mut world.rng, config.effect_chance as f64, delta))
                        .then(|| (config.generate_effect.clone(), config.generate_effect_range))
                };
                if let Some((name, range)) = generate_effect {
                    effect(world, frame, build, &name, range);
                }
                let consume_effect = {
                    let config = definition.borrow();
                    let LogisticsBlock::ConsumeGenerator(config) = &*config else {
                        unreachable!("carried power block configuration matches its typed state")
                    };
                    let block = world.resolve_block(&build.block);
                    if valid && !config.item_duration_multipliers.is_empty() {
                        if let Some(filter) = &config.filter_item {
                            if let Some(item) = filter.consumed_item(build, &world.items) {
                                state.item_duration_multiplier = config
                                    .item_duration_multipliers
                                    .get(&item)
                                    .copied()
                                    .unwrap_or(1.0);
                            }
                        }
                    }
                    if block.has_items && valid && state.generator.generate_time <= 0.0 {
                        build.consume(
                            block,
                            ConsumerContext {
                                items: &world.items,
                                liquids: &world.liquids,
                            },
                        );
                        Some((config.consume_effect.clone(), config.generate_effect_range))
                    } else {
                        None
                    }
                };
                if let Some((name, range)) = consume_effect {
                    effect(world, frame, build, &name, range);
                    state.generator.generate_time = 1.0;
                }
                let config = definition.borrow();
                let LogisticsBlock::ConsumeGenerator(config) = &*config else {
                    unreachable!("carried power block configuration matches its typed state")
                };
                if let Some(output) = config.output_liquid {
                    let capacity = world.resolve_block(&build.block).liquid_capacity;
                    let added = (state.generator.production_efficiency
                        * build.delta(delta)
                        * output.amount)
                        .min(capacity - build.liquids.as_ref().unwrap().get(output.liquid));
                    build.liquids.as_mut().unwrap().add(output.liquid, added);
                    if config.explode_on_full
                        && build.liquids.as_ref().unwrap().get(output.liquid) >= capacity - 0.01
                    {
                        build.dead = true;
                        world
                            .logistics
                            .power_events
                            .push(PowerEvent::GeneratorPressureExplode {
                                position: build.tile,
                            });
                    }
                }
                state.generator.generate_time -=
                    build.delta(delta) / (config.item_duration * state.item_duration_multiplier);
            }
            LogisticsState::LongPowerNode(state) => {
                state.update(build, delta);
            }
            LogisticsState::PowerNode | LogisticsState::PowerVoid | LogisticsState::Battery => {}
            _ => unreachable!("carried power block configuration matches its typed state"),
        }
        true
    }
}
fn effect(
    world: &mut World,
    frame: &mut UnitFrameContext<'_, '_>,
    build: &Building,
    name: &str,
    range: f32,
) {
    let x = build.x + world.rng.range(range);
    let y = build.y + world.rng.range(range);
    frame.emit_plain_effect(&world.timers, name, x, y, 0.0, crate::arc::graphics::Color::WHITE);
}
