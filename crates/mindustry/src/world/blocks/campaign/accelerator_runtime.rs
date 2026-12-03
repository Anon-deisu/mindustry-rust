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
    ctype::{ContentType, RuntimeUnlockContext},
    entities::{
        CombatWorld, UnitCombatAccess, UnitWorld, combat_world::CombatEvent,
        simulation_timers::SimulationTask,
    },
    game::{GameState, event_type::UnlockEvent},
    type_::{ItemSeq, SectorId, Weather},
    world::{
        Building, BuildingRef, TILE_SIZE,
        blocks::distribution::runtime::{LogisticsBlock, LogisticsState},
        building_ref::{self, BuildingRefTarget},
        consumers::ConsumerContext,
    },
};
use std::io;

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
    let (id, position, block) = (building.id, building.tile, building.block);
    let LogisticsBlock::Accelerator(config) = &world.logistics.definitions[&block] else {
        unreachable!()
    };
    let LogisticsState::Accelerator(build) = world.logistics.states.get_ref(&source).unwrap()
    else {
        unreachable!()
    };
    if !build.can_launch(config, world, position, state, network_client) {
        return None;
    }
    let requirement = config.power_buffer_requirement;
    let building = world.buildings.get_mut(&id).unwrap();
    building.consume(
        &world.blocks[block as usize],
        ConsumerContext {
            items: &world.items,
            liquids: &world.liquids,
        },
    );
    let mut resources = ItemSeq::new(world.item_count);
    resources.add_module(building.items.as_ref().unwrap());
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
/// Control.playSector(None, returned_sector) on this same call stack, after
/// releasing frame's field borrows; no campaign command is queued here.
pub fn prepare_transition(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    weathers: &[Weather],
    task: AcceleratorTransition,
) -> io::Result<SectorId> {
    with_build(world, access.world, &task.source, |_, build| {
        build.launching = false
    });
    let mut index = 0;
    loop {
        let keys = &frame.services.planets[task.destination.planet as usize].unlocked_on_land;
        if index >= keys.len() {
            break;
        }
        let key = keys[index];
        let mut event = None;
        {
            let content = match key.content_type {
                ContentType::Block => &world.blocks[key.id as usize].content,
                ContentType::Item => &world.items[key.id as usize].unlockable,
                ContentType::Liquid => &world.liquids[key.id as usize].unlockable,
                ContentType::Unit => &access.unit_type(key.id).unlockable,
                ContentType::Status => &access.status_effects[key.id as usize].unlockable,
                ContentType::Weather => &weathers[key.id as usize].unlockable,
                ContentType::Planet => &frame.services.planets[key.id as usize].unlockable,
                ContentType::Sector => &frame.services.presets[key.id as usize].unlockable,
                kind => panic!("{kind} is not UnlockableContent"),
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
        frame.services.registry,
    )?;
    let config = definition(world, access.world, &task.source);
    let core = world.block(config.launch_block);
    frame.services.universe.update_loadout_core(
        core.id,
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
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    source: &BuildingRef,
    launching: bool,
) -> Option<LaunchOverlay> {
    if !launching {
        return None;
    }
    with_build(world, access.world, source, |_, build| {
        build.launching = true
    });
    let config = definition(world, access.world, source).clone();
    let building = world.resolve_building_ref(access.world, source, None);
    let (x, y) = (building.x, building.y);
    effect(
        combat,
        "coreLaunchConstruct",
        x,
        y,
        world.block(config.launch_block).size as f32,
        Color::WHITE,
    );
    let seed = world.rng.random_max(1.0);
    with_build(world, access.world, source, |_, build| {
        build.cloud_seed = seed
    });
    let overlay = LaunchOverlay {
        delay_seconds: (config.launch_duration() - 30.0) / 60.0,
        fade_seconds: 30.0 / 60.0,
        removal_delay_seconds: 6.0 / 60.0,
    };
    // Native showLaunch installs the overlay before invoking finish_begin_launch.
    Some(overlay)
}
pub fn finish_begin_launch(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    source: &BuildingRef,
) {
    let config = definition(world, access.world, source).clone();
    let building = world.resolve_building_ref(access.world, source, None);
    let (x, y) = (building.x, building.y);
    sound(combat, &config.charge_sound, x, y, 1.0, 1.0);
    sound(combat, &config.construct_sound, x, y, 1.0, 1.0);
    world.timers.run(
        config.charge_duration,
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
    let config = definition(world, access.world, &task.source).clone();
    let building = world.resolve_building_ref(access.world, &task.source, None);
    let (x, y) = (building.x, building.y);
    effect(
        combat,
        "coreLaunchConstruct",
        x,
        y,
        world.block(config.launch_block).size as f32,
        Color::WHITE,
    );
    effect(combat, "launchAccelerator", x, y, 0.0, Color::WHITE);
    combat.events.push(CombatEvent::Shake {
        x,
        y,
        intensity: 10.0,
        duration: 14.0,
    });
    sound(combat, &config.launch_sound, x, y, 1.0, 1.0);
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
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    task: AcceleratorDust,
) {
    let building = world.resolve_building_ref(access.world, &task.source, None);
    let (x, y, size) = (building.x, building.y, world.block(building.block).size);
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
                    world.block(tile.floor).map_color,
                );
                let angle = angle + world.rng.random(-30.0, 30.0);
                let mut color = color;
                color.mul(1.7 + world.rng.random(-0.15, 0.15));
                effect(combat, "coreLandDust", x, y, angle, color);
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
    mut random_sound: impl FnMut(&mut Rand, &[String], f32, f32, f32, f32),
) -> io::Result<()> {
    let config = definition(world, access.world, source).clone();
    let remaining = land_time_in * config.launch_duration();
    with_build(world, access.world, source, |_, build| {
        build.launch_time = config.launch_duration() - remaining
    });
    let charge_fin = 1.0
        - Mathf::clamp((1.0 - land_time_in) / (config.charge_duration / config.launch_duration()));
    if remaining > config.launch_duration
        && Mathf::chance_delta(
            &mut world.rng,
            config.lightning_launch_chance * Interp::POW3_IN.apply(1.0 - charge_fin) as f64,
            delta,
        )
    {
        let angle = world.rng.random_max(360.0);
        let pitch = 1.0 + world.rng.random(-0.1, 0.1);
        let building = world.resolve_building_ref(access.world, source, None);
        let (x, y) = (building.x, building.y);
        // Sound.at applies its real camera falloff/SFX-volume discard before
        // RandomSound.play chooses a child. The audio caller executes it now.
        random_sound(
            &mut world.rng,
            &config.lightning_sounds,
            x,
            y,
            pitch,
            config.lightning_sound_volume,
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
    let config = definition(world, access.world, source).clone();
    let building = world.resolve_building_ref(access.world, source, None);
    let (team, x, y) = (
        building.team,
        building.x + Angles::trnsx(angle, config.lightning_offset),
        building.y + Angles::trnsy(angle, config.lightning_offset),
    );
    let length = world
        .rng
        .random_int(config.lightning_length_min, config.lightning_length_max);
    combat.create_lightning(
        world,
        access,
        team,
        config.lightning_color,
        config.lightning_damage,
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
) -> &'a Accelerator {
    let block = world.resolve_building_ref(units, source, None).block;
    let LogisticsBlock::Accelerator(config) = &world.logistics.definitions[&block] else {
        unreachable!()
    };
    config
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
fn sound(combat: &mut CombatWorld, name: &str, x: f32, y: f32, pitch: f32, volume: f32) {
    combat.events.push(CombatEvent::Sound {
        name: name.into(),
        x,
        y,
        pitch,
        volume,
    });
}
fn effect(combat: &mut CombatWorld, name: &str, x: f32, y: f32, rotation: f32, color: Color) {
    combat.events.push(CombatEvent::Effect {
        name: name.into(),
        x,
        y,
        rotation,
        color,
    });
}
