// Source: core/src/mindustry/world/blocks/campaign/Accelerator.java
//! Canonical Accelerator state and synchronous services. Native Control's
//! application callbacks continue immediately after the frame borrow ends.
use super::accelerator::{
    Accelerator, AcceleratorBuild, AcceleratorCharge, AcceleratorDust, AcceleratorTransition,
};
use crate::{
    arc::{
        graphics::Color,
        math::{
            Angles, Mathf, Rand,
            interp::{Interp, Interpolation},
        },
    },
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentType, ContentValue, RuntimeUnlockContext},
    entities::{
        CombatWorld, UnitCombatAccess, UnitWorld, combat_world::CombatEvent,
        simulation_timers::SimulationTask,
    },
    game::{GameState, event_type::UnlockEvent},
    type_::{ItemSeq, SectorId, Weather},
    world::{
        Building, BuildingRef, Definition, TILE_SIZE,
        blocks::distribution::runtime::{LogisticsBlock, LogisticsState},
        building_ref::{self, BuildingRefTarget},
        consumers::ConsumerContext,
    },
};
use std::{cell::Ref, io};

pub fn prepare_launch(
    world: &mut World,
    state: &GameState,
    network_client: bool,
    source: BuildingRef,
    destination: SectorId,
) -> Option<AcceleratorTransition> {
    let building = world
        .buildings
        .get(&source.current_id())
        .filter(|building| building.reference == source)?;
    let (id, block) = (building.id, building.block.clone());
    let requirement = {
        let config = borrow_definition(&world.logistics.definitions[&block.object_id()]);
        let LogisticsState::Accelerator(build) = world.logistics.states.get_ref(&source).unwrap()
        else {
            unreachable!()
        };
        if !build.can_launch(&config, world, building, state, network_client) {
            return None;
        }
        config.power_buffer_requirement
    };
    let building = world.buildings.get_mut(&id).unwrap();
    building.consume(
        world.blocks.resolve(&block),
        ConsumerContext {
            items: &world.items,
            liquids: &world.liquids,
        },
    );
    let mut resources = ItemSeq::new(world.item_count);
    resources.add_module(building.items.as_ref().unwrap(), &world.items);
    building.items.as_mut().unwrap().clear();
    let graph_id = building.power.as_ref().unwrap().graph;
    let mut graph = world.logistics.graphs.remove(&graph_id).unwrap();
    graph.use_batteries(world, requirement);
    world.logistics.graphs.insert(graph_id, graph);
    let LogisticsState::Accelerator(build) = world.logistics.states.get_ref_mut(&source).unwrap()
    else {
        unreachable!()
    };
    build.progress = 0.0;
    Some(AcceleratorTransition {
        source,
        destination,
        resources,
    })
}

/// Runs inside the actual Time.runTask callback. The application invokes
/// Control.playSector(returned_sector), using it as both origin and destination, after
/// releasing frame's field borrows; no campaign command is queued here.
pub fn prepare_transition(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    task: AcceleratorTransition,
) -> io::Result<SectorId> {
    with_build(world, access.world, &task.source, |_, build| {
        build.launching = false
    });
    let mut index = 0;
    loop {
        let contents = &frame.services.planets[task.destination.planet as usize].unlocked_on_land;
        if index >= contents.len() {
            break;
        }
        let target = contents[index].clone();
        let mut event = None;
        {
            let content = match &target {
                ContentValue::Item(reference) => &world.items.resolve(reference).unlockable,
                ContentValue::Liquid(reference) => &world.liquids.resolve(reference).unlockable,
                ContentValue::Status(reference) => &access.status_effects.resolve(reference).unlockable,
                ContentValue::Block(reference) => &world.resolve_block(reference).content,
                ContentValue::Unit(reference) => &access.resolve_unit_type(reference).unlockable,
                ContentValue::Weather(reference) => &Weather::resolve(&frame.weather.definitions, reference).unlockable,
                ContentValue::TeamEntry(reference) => &world.team_entries.resolve(reference).unlockable,
                ContentValue::Other(key) => match key.content_type {
                    ContentType::Weather => &frame.weather.definitions[key.id as usize].unlockable,
                    ContentType::Planet => &frame.services.planets[key.id as usize].unlockable,
                    ContentType::Sector => &frame.services.presets[key.id as usize].unlockable,
                    kind => panic!("{kind} has no non-Block UnlockableContent value"),
                },
            };
            content.unlock(&mut RuntimeUnlockContext {
                state: frame.state,
                network_client: frame.services.net.client(),
                settings: frame.services.settings,
                unlocked_event: |content| event = Some(UnlockEvent::new(content)),
            });
        }
        if let Some(mut event) = event {
            frame.fire_combat_event(world, access, combat, &mut event, None, None, None)?;
        }
        index += 1;
    }
    frame
        .services
        .universe
        .clear_loadout_info(frame.services.settings, world.item_count);
    frame.services.universe.update_launch_resources(
        task.resources,
        frame.services.settings,
        &world.items,
    )?;
    let config = definition(world, access.world, &task.source);
    let core = world.resolve_block(&config.launch_block);
    frame.services.universe.update_loadout_core(
        core.reference(),
        core.size,
        &core.name,
        frame.services.settings,
    );
    Ok(task.destination)
}

/// Scene action values returned directly to the renderer's beginLaunch caller.
/// The caller installs the source Image actions before returning from showLaunch.
#[derive(Clone, Copy, Debug)]
pub struct LaunchOverlay {
    pub delay_seconds: f32,
    pub fade_seconds: f32,
    pub removal_delay_seconds: f32,
}

pub fn begin_launch(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    source: &BuildingRef,
    launching: bool,
    mut emit: impl FnMut(&World, &str, f32, f32, f32, Color),
) -> Option<LaunchOverlay> {
    if !launching {
        return None;
    }
    with_build(world, access.world, source, |_, build| {
        build.launching = true
    });
    let config = definition(world, access.world, source);
    let building = world.resolve_building_ref(access.world, source, None);
    let (x, y) = (building.x, building.y);
    emit(
        world,
        "coreLaunchConstruct",
        x,
        y,
        world.resolve_block(&config.launch_block).size as f32,
        Color::WHITE,
    );
    drop(config);
    let seed = world.rng.random_max(1.0);
    with_build(world, access.world, source, |_, build| {
        build.cloud_seed = seed
    });
    let overlay = LaunchOverlay {
        delay_seconds: (definition(world, access.world, source).launch_duration() - 30.0) / 60.0,
        fade_seconds: 30.0 / 60.0,
        removal_delay_seconds: 6.0 / 60.0,
    };
    // Native showLaunch installs the overlay before invoking finish_begin_launch.
    Some(overlay)
}
pub fn finish_begin_launch(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
) {
    let config = definition(world, access.world, source);
    let building = world.resolve_building_ref(access.world, source, None);
    let (x, y) = (building.x, building.y);
    let charge_sound = config.charge_sound.clone();
    drop(config);
    frame.services.sound_at(&mut world.rng, &charge_sound, x, y, 1.0, 1.0);
    let config = definition(world, access.world, source);
    let construct_sound = config.construct_sound.clone();
    drop(config);
    frame.services.sound_at(&mut world.rng, &construct_sound, x, y, 1.0, 1.0);
    let charge_duration = definition(world, access.world, source).charge_duration;
    world.timers.run(
        charge_duration,
        SimulationTask::AcceleratorCharge(AcceleratorCharge {
            source: source.clone(),
        }),
    );
}
pub fn end_launch(world: &mut World, access: &mut UnitCombatAccess<'_>, source: &BuildingRef) {
    with_build(world, access.world, source, |_, build| build.end_launch());
}
pub fn launch_duration(world: &World, units: &UnitWorld, source: &BuildingRef) -> f32 {
    definition(world, units, source).launch_duration()
}

pub fn run_charge(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    task: AcceleratorCharge,
) -> io::Result<()> {
    let config = definition(world, access.world, &task.source);
    let building = world.resolve_building_ref(access.world, &task.source, None);
    let (x, y) = (building.x, building.y);
    frame.emit_plain_effect(
        &world.timers,
        "coreLaunchConstruct",
        x,
        y,
        world.resolve_block(&config.launch_block).size as f32,
        Color::WHITE,
    );
    frame.emit_plain_effect(&world.timers, "launchAccelerator", x, y, 0.0, Color::WHITE);
    combat.events.push(CombatEvent::Shake {
        x,
        y,
        intensity: 10.0,
        duration: 14.0,
    });
    let launch_sound = config.launch_sound.clone();
    drop(config);
    frame.services.sound_at(&mut world.rng, &launch_sound, x, y, 1.0, 1.0);
    let mut index = 0;
    while index < definition(world, access.world, &task.source).launch_lightning {
        let angle = world.rng.random_max(360.0);
        lightning(world, combat, access, frame, &task.source, angle)?;
        index += 1;
    }
    for ring in 0..13 {
        world.timers.run(
            ring as f32 * 2.0,
            SimulationTask::AcceleratorDust(AcceleratorDust {
                source: task.source.clone(),
                ring,
            }),
        );
    }
    Ok(())
}
pub fn run_dust(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    task: AcceleratorDust,
) {
    let building = world.resolve_building_ref(access.world, &task.source, None);
    let (x, y, size) = (building.x, building.y, world.resolve_block(&building.block).size);
    let radius = size as f32 / 2.0 + 1.0 + 12.0 * task.ring as f32;
    let rays = Mathf::ceil(radius * Mathf::PI * 2.0 / 6.0);
    for ray in 0..rays {
        if Mathf::chance(&mut world.rng, (0.7 - task.ring as f32 * 0.02) as f64) {
            let angle = ray as f32 * 360.0 / rays as f32;
            if let Some(tile) = world.tile(
                World::to_tile(x + Angles::trnsx(angle, radius)),
                World::to_tile(y + Angles::trnsy(angle, radius)),
            ) {
                let (x, y, color) = (
                    tile.x as f32 * TILE_SIZE,
                    tile.y as f32 * TILE_SIZE,
                    world.resolve_block(&tile.floor).map_color,
                );
                let angle = angle + world.rng.random(-30.0, 30.0);
                let mut color = color;
                color.mul(1.7 + world.rng.random(-0.15, 0.15));
                frame.emit_plain_effect(&world.timers, "coreLandDust", x, y, angle, color);
            }
        }
    }
}
pub fn update_launch(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    land_time_in: f32,
    delta: f32,
    mut sound_choice: impl FnMut(&mut Rand, &crate::audio::SoundChoice, f32, f32, f32, f32),
) -> io::Result<()> {
    let duration = definition(world, access.world, source).launch_duration();
    let remaining = land_time_in * duration;
    with_build(world, access.world, source, |_, build| {
        build.launch_time = duration - remaining
    });
    let config = definition(world, access.world, source);
    let charge_fin = 1.0
        - Mathf::clamp((1.0 - land_time_in) / (config.charge_duration / config.launch_duration()));
    let launch_duration = config.launch_duration;
    let chance = config.lightning_launch_chance * Interp::POW3_IN.apply(1.0 - charge_fin) as f64;
    drop(config);
    if remaining > launch_duration
        && Mathf::chance_delta(
            &mut world.rng,
            chance,
            delta,
        )
    {
        let angle = world.rng.random_max(360.0);
        let pitch = 1.0 + world.rng.random(-0.1, 0.1);
        let building = world.resolve_building_ref(access.world, source, None);
        let (x, y) = (building.x, building.y);
        let (sounds, volume) = {
            let config = definition(world, access.world, source);
            (config.lightning_sound.clone(), config.lightning_sound_volume)
        };
        // Sound.at applies its real camera falloff/SFX-volume discard before
        // RandomSound.play chooses a child. The audio caller executes it now.
        sound_choice(
            &mut world.rng,
            &sounds,
            x,
            y,
            pitch,
            volume,
        );
        lightning(world, combat, access, frame, source, angle)?;
    }
    Ok(())
}

fn lightning(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    angle: f32,
) -> io::Result<()> {
    let config = definition(world, access.world, source);
    let building = world.resolve_building_ref(access.world, source, None);
    let (team, x, y) = (
        building.team,
        building.x + Angles::trnsx(angle, config.lightning_offset),
        building.y + Angles::trnsy(angle, config.lightning_offset),
    );
    let (color, damage, length_min, length_max) = (
        config.lightning_color,
        config.lightning_damage,
        config.lightning_length_min,
        config.lightning_length_max,
    );
    drop(config);
    let length = world.rng.random_int(length_min, length_max);
    combat.create_lightning(
        world,
        access,
        team,
        color,
        damage,
        x,
        y,
        angle,
        length,
        frame,
    )
}
pub fn definition<'a>(
    world: &'a World,
    units: &UnitWorld,
    source: &BuildingRef,
) -> Ref<'a, Accelerator> {
    let block = &world.resolve_building_ref(units, source, None).block;
    borrow_definition(&world.logistics.definitions[&block.object_id()])
}
pub fn definition_handle(
    world: &World,
    units: &UnitWorld,
    source: &BuildingRef,
) -> Definition<LogisticsBlock> {
    let block = &world.resolve_building_ref(units, source, None).block;
    world.logistics.definitions[&block.object_id()].clone()
}
pub fn borrow_definition(definition: &Definition<LogisticsBlock>) -> Ref<'_, Accelerator> {
    Ref::map(definition.borrow(), |definition| {
        let LogisticsBlock::Accelerator(config) = definition else {
            unreachable!()
        };
        config
    })
}
pub fn state<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    source: &BuildingRef,
) -> &'a AcceleratorBuild {
    let value = if let Some(value) = world.logistics.states.get_ref(source) {
        value
    } else {
        building_ref::find_carried(world, units, source)
            .unwrap()
            .logistics
            .as_deref()
            .unwrap()
    };
    let LogisticsState::Accelerator(build) = value else {
        unreachable!()
    };
    build
}
fn with_build<R>(
    world: &mut World,
    units: &mut UnitWorld,
    source: &BuildingRef,
    action: impl FnOnce(&mut Building, &mut AcceleratorBuild) -> R,
) -> R {
    building_ref::with_building_ref(world, units, source, |target, world, _| {
        let (building, state) = match target {
            BuildingRefTarget::Live(id) => {
                let building = world.buildings.get_mut(&id).unwrap();
                let state = world
                    .logistics
                    .states
                    .get_ref_mut(&building.reference)
                    .unwrap();
                (building, state)
            }
            BuildingRefTarget::Payload(payload) => (
                &mut payload.build,
                payload.logistics.as_deref_mut().unwrap(),
            ),
        };
        let LogisticsState::Accelerator(build) = state else {
            unreachable!()
        };
        action(building, build)
    })
}
