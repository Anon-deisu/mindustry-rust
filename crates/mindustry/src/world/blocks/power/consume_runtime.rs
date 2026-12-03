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
    entities::{CombatWorld, UnitCombatAccess, combat_world::CombatEvent},
    game::event_type::GeneratorPressureExplodeEvent,
    world::{
        Block, Building, BuildingRef,
        blocks::{
            defense::block_unit_world,
            distribution::runtime::{LogisticsBlock, LogisticsState},
            liquid::transfer_refs::dump_liquid_ref,
        },
        building_ref::BuildingRefPartsMut,
        consumers::ConsumerContext,
    },
};

/// Short borrows preserve the original object across kill() and synchronous
/// event listeners, including its state after pickup or permanent removal.
fn with_generator<R>(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    visit: impl FnOnce(
        &mut Building,
        &mut ConsumeGeneratorBuild,
        &Block,
        &ConsumeGenerator,
        ConsumerContext<'_>,
        &mut Rand,
    ) -> R,
) -> R {
    let live = world
        .buildings
        .values()
        .find(|building| building.reference == *reference)
        .map(|building| building.id);
    if let Some(id) = live {
        let building = world.buildings.get_mut(&id).unwrap();
        let block_id = building.block;
        let LogisticsState::ConsumeGenerator(state) =
            world.logistics.states.get_ref_mut(reference).unwrap()
        else {
            unreachable!()
        };
        let LogisticsBlock::ConsumeGenerator(config) = &world.logistics.definitions[&block_id]
        else {
            unreachable!()
        };
        return visit(
            building,
            state,
            &world.blocks[block_id as usize],
            config,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
            &mut world.rng,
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
    .find_payload(reference, None, None)
    .unwrap();
    let block_id = payload.build.block;
    let LogisticsState::ConsumeGenerator(state) = payload.logistics.as_deref_mut().unwrap() else {
        unreachable!()
    };
    let LogisticsBlock::ConsumeGenerator(config) = &world.logistics.definitions[&block_id] else {
        unreachable!()
    };
    visit(
        &mut payload.build,
        state,
        &world.blocks[block_id as usize],
        config,
        ConsumerContext {
            items: &world.items,
            liquids: &world.liquids,
        },
        &mut world.rng,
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
    let output = with_generator(
        world,
        access,
        &reference,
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
        dump_liquid_ref(world, combat, access, frame, &reference, liquid, 2.0, -1, None, None)?;
        let explode = with_generator(
            world,
            access,
            &reference,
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
                world, combat, access, frame, &reference, None, None,
            )?;
            frame.fire_event(
                world,
                access,
                &mut GeneratorPressureExplodeEvent::new(reference.clone()),
                None,
                None,
            )?;
        }
    }
    with_generator(
        world,
        access,
        &reference,
        |building, state, _, config, _, _| {
            state.generator.generate_time -=
                building.delta(delta) / (config.item_duration * state.item_duration_multiplier);
        },
    );
    Ok(())
}
