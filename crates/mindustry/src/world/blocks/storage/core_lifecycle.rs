// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java (CoreBuild lifecycle)

use std::io;

#[derive(Clone)]
pub struct CoreLandingTask {
    pub source: crate::world::BuildingRef,
}

/// CoreBuild.beginLaunch(false)'s closure on the single Arc Time.run queue.
pub fn run_core_landing(
    world: &mut crate::core::World,
    combat: &mut crate::entities::CombatWorld,
    access: &mut crate::entities::UnitCombatAccess<'_>,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    task: CoreLandingTask,
) {
    let source = block_unit_world::resolve_building(world, access, &task.source, None, None);
    let (x, y, block) = (source.x, source.y, source.block);
    let LogisticsBlock::Core(config) = &world.logistics.definitions[&block] else {
        unreachable!("CoreLandingTask retains a CoreBuild");
    };
    frame.emit_position_effect(world, &config.launch_effect, x, y, 0.0, Color::WHITE);
    combat.events.push(CombatEvent::Shake { x, y, intensity: 5.0, duration: 5.0 });
    let LogisticsState::Core(core) = crate::world::blocks::distribution::state_refs::state_mut(
        world, access, &task.source, None, None,
    ).unwrap() else {
        unreachable!("CoreLandingTask retains its original CoreBuild state");
    };
    core.thruster_time = 1.0;
    if let Some(key) = frame.state.rules.sector {
        let announcements = frame.services.announcements.as_ref().unwrap();
        if announcements.show_sector_land_info() {
            let planet = &frame.services.planets[key.planet as usize];
            let sector = &planet.sectors[key.id as usize];
            let preset = sector.preset.map(|id| &frame.services.presets[id as usize]);
            if preset.is_none_or(|preset| preset.show_sector_land_info) {
                let names = sector.info.resources.iter().map(|key| {
                    frame.services.registry.name(key.content_type, key.id).unwrap().to_owned()
                }).collect();
                announcements.sector_landed(
                    sector.name(planet, preset), names,
                    frame.services.announcement_text.unwrap(),
                );
            }
        }
    }
}

use super::CoreBuild;
use crate::{
    ContentId, TeamId, TilePosition,
    arc::graphics::Color,
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, Unit, UnitCombatAccess, UnitWorld, combat_world::CombatEvent,
        simulation_timers::SimulationTask,
    },
    game::{GameState, event_type::CoreChangeEvent, team::Team},
    world::{
        Building, BuildingRef, TILE_SIZE,
        blocks::{
            defense::block_unit_world,
            distribution::runtime::{LogisticsBlock, LogisticsState},
        },
        building_ref::{BuildingRefParts, find_in_unit},
        modules::ItemModule,
    },
};

fn parts<'a>(world: &'a World, access: &'a UnitCombatAccess<'_>) -> BuildingRefParts<'a> {
    block_unit_world::building_ref_parts(world, access)
}

fn building<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a Unit>,
    detached_building: Option<&'a Building>,
) -> &'a Building {
    parts(world, access).resolve(
        reference,
        detached_building.as_slice(),
        detached_unit.as_slice(),
        &[],
    )
}

pub fn core_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a Unit>,
) -> &'a CoreBuild {
    core_state_with_parts(world, parts(world, access), reference, detached_unit)
}

pub fn core_state_in_world<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> &'a CoreBuild {
    core_state_with_parts(world, world.building_ref_parts(units), reference, None)
}

fn core_state_with_parts<'a>(
    world: &'a World,
    parts: BuildingRefParts<'a>,
    reference: &BuildingRef,
    detached_unit: Option<&'a Unit>,
) -> &'a CoreBuild {
    let state = if let Some(building) = world.buildings.values().find(|b| b.reference == *reference)
    {
        &world.logistics.states[&building.tile]
    } else {
        let payload = detached_unit
            .and_then(|unit| find_in_unit(unit, reference))
            .or_else(|| parts.find_payload(reference))
            .unwrap();
        payload.logistics.as_deref().unwrap()
    };
    let LogisticsState::Core(core) = state else {
        unreachable!()
    };
    core
}

fn core_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
) -> &'a mut CoreBuild {
    let placed = world
        .buildings
        .values()
        .find(|b| b.reference == *reference)
        .map(|b| b.tile);
    let state = if let Some(position) = placed {
        world.logistics.states.get_mut(&position).unwrap()
    } else {
        block_unit_world::building_ref_parts_mut(world, access)
            .find_payload(reference, None, None)
            .unwrap()
            .logistics
            .as_deref_mut()
            .unwrap()
    };
    let LogisticsState::Core(core) = state else {
        unreachable!()
    };
    core
}

/// Called at Building.init's original created point, before proximity changes.
pub fn created(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let block = building(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .block;
    world.blocks[block as usize].configurable = frame.state.rules.core_build_and_config;
    frame.fire_event(
        world,
        access,
        &mut CoreChangeEvent {
            core: reference.clone(),
        },
        detached_unit,
        detached_building,
    )
}

pub fn on_destroyed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    if frame.state.rules.core_capture {
        let build = building(
            world,
            access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let (x, y, size) = (build.x, build.y, world.block(build.block).size);
        combat.dynamic_explosion(
            world,
            x,
            y,
            0.0,
            0.0,
            0.0,
            TILE_SIZE * size as f32 / 2.0,
            frame.state.rules.damage_explosions,
            true,
            None,
            "dynamicExplosion",
            3.0,
        );
        combat.events.push(CombatEvent::Effect {
            name: "commandSend".into(),
            x,
            y,
            rotation: 140.0,
            color: Color::WHITE,
        });
        if !frame.services.headless {
            play_destroy_sound(
                world,
                combat,
                frame,
                reference,
                access,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )?;
        }
    } else {
        block_unit_world::on_destroyed_base(
            world,
            combat,
            access,
            frame,
            reference,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
    }

    let build = building(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let (x, y, size, team, tile) = (
        build.x,
        build.y,
        world.block(build.block).size,
        build.team,
        block_unit_world::source_tile(build),
    );
    crate::entities::effect::shockwave_dust::schedule(
        world,
        x,
        y,
        40.0 + size as f32 * TILE_SIZE,
        0.5,
    );
    combat.events.push(CombatEvent::Effect {
        name: "coreExplosion".into(),
        x,
        y,
        rotation: 0.0,
        color: Team::all()[team as usize].color,
    });

    if frame.state.is_campaign()
        && team == frame.state.rules.wave_team
        && frame.state.teams.cores(team).len() <= 1
        && frame.spawner.get_spawns().is_empty()
        && frame.services.planets[frame.state.rules.sector.unwrap().planet as usize]
            .enemy_core_spawn_replace
    {
        let position = tile.position();
        // Tile.setOverlayQuiet deliberately does not recache or emit an overlay event.
        let target = world.tiles.getp_mut(position).unwrap();
        let previous = target.overlay;
        target.overlay = crate::content::Blocks::SPAWN;
        if !frame.spawner.get_spawns().contains(&position) {
            frame.spawner.overlay_changed(
                position,
                previous,
                crate::content::Blocks::SPAWN,
                crate::content::Blocks::SPAWN,
            );
        }
    }

    frame.fire_event(
        world,
        access,
        &mut CoreChangeEvent {
            core: reference.clone(),
        },
        detached_unit,
        detached_building,
    )
}

pub fn play_destroy_sound(
    world: &mut World,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    access: &mut UnitCombatAccess<'_>,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let build = building(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let (team, block) = (build.team, build.block);
    if frame.state.teams.cores(team).len() <= 1
        && frame
            .services
            .local_player_id
            .is_some_and(|player| frame.players.player(player).team == team)
        && frame.state.rules.can_game_over
    {
        let block = world.block(block);
        let (mut name, choices, volume, min, max) = (
            block.destroy_sound.clone(),
            block.destroy_sound_choices.clone(),
            block.destroy_sound_volume,
            block.destroy_pitch_min,
            block.destroy_pitch_max,
        );
        let pitch = world.rng.random(min, max);
        if !choices.is_empty() {
            name = choices[world.rng.next_int_bound(choices.len() as i32) as usize].clone();
        }
        // Sound.play has no positional attenuation. The audio consumer applies
        // the canonical Core.audio.sfxVolume exactly once, as Sound.at also does.
        combat.events.push(CombatEvent::SoundGlobal {
            name,
            pitch,
            volume,
            pan: 0.0,
        });
        Ok(())
    } else {
        block_unit_world::play_destroy_sound_base(
            world,
            combat,
            frame,
            reference,
            access,
            detached_unit,
            detached_building,
        )
    }
}

/// CoreBuild.sharesItems uses the registered team sequence and module identity.
pub fn shares_items(
    world: &World,
    access: &UnitCombatAccess<'_>,
    state: &GameState,
    core: &Building,
) -> bool {
    state
        .teams
        .cores(core.team)
        .iter()
        .filter(|reference| **reference != core.reference)
        .any(|reference| {
            building(world, access, reference, None, None)
                .items
                .as_ref()
                .unwrap()
                .ptr_eq(core.items.as_ref().unwrap())
        })
}

/// Detaches the original shared network. The snapshot is the source's deep copy,
/// while `network` retains the same ItemModule object as every remaining core.
pub fn detach_storage(
    world: &mut World,
    core: &BuildingRef,
    proximity: &[TilePosition],
    mut network: ItemModule,
    snapshot: &ItemModule,
    total_capacity: i32,
    subtract: bool,
) {
    if total_capacity <= 0 {
        return;
    }
    for &position in proximity {
        if !world.core_owns_storage(core, position)
            || !world
                .build_at(position)
                .unwrap()
                .items
                .as_ref()
                .unwrap()
                .ptr_eq(&network)
        {
            continue;
        }
        let capacity = world
            .block(world.build_at(position).unwrap().block)
            .item_capacity;
        let LogisticsState::Storage { linked_core } =
            world.logistics.states.get_mut(&position).unwrap()
        else {
            unreachable!()
        };
        *linked_core = None;
        let mut items = ItemModule::new(world.item_count);
        for item in 0..world.item_count {
            let item = item as ContentId;
            let amount = (capacity as f32)
                .min(snapshot.get(item) as f32 * capacity as f32 / total_capacity as f32)
                as i32;
            items.set(item, amount);
            if subtract {
                network.remove(item, amount);
            }
        }
        world.build_at_mut(position).unwrap().items = Some(items);
    }
}

pub fn unregister(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    state: &mut GameState,
    team: TeamId,
    reference: &BuildingRef,
) {
    state.teams.unregister_core(team, reference, &state.rules);
    let remaining = state.teams.cores(team).to_vec();
    for other in remaining {
        on_proximity_update(world, access, state, &other);
    }
}

pub fn on_proximity_update(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    state: &mut GameState,
    reference: &BuildingRef,
) {
    // BuildingComp.onProximityUpdate wakes this object before Core's override.
    let core = block_unit_world::resolve_building_mut(world, access, reference, None, None);
    core.no_sleep();
    let team = core.team;
    let position = core.tile;
    for other in state.teams.cores(team) {
        let other = building(world, access, other, None, None);
        if other.tile != position {
            let items = other.items.as_ref().unwrap().share();
            block_unit_world::resolve_building_mut(world, access, reference, None, None).items =
                Some(items);
        }
    }
    state
        .teams
        .register_core(team, reference.clone(), &state.rules);

    let core = building(world, access, reference, None, None);
    let mut capacity = world.block(core.block).item_capacity;
    let owned: Vec<_> = core
        .proximity
        .iter()
        .copied()
        .filter(|&storage| world.core_owns_storage(reference, storage))
        .collect();
    let mut network = core.items.as_ref().unwrap().share();
    for &storage in &owned {
        capacity = capacity.wrapping_add(
            world
                .block(world.build_at(storage).unwrap().block)
                .item_capacity,
        );
    }
    core_state_mut(world, access, reference).storage_capacity = capacity;
    for storage in owned {
        let other = world.build_at(storage).unwrap();
        if let Some(items) = &other.items {
            if !items.ptr_eq(&network) && !world.is_generating() {
                network.add_module(items);
            }
        }
        world.build_at_mut(storage).unwrap().items = Some(network.share());
        let LogisticsState::Storage { linked_core } =
            world.logistics.states.get_mut(&storage).unwrap()
        else {
            unreachable!()
        };
        *linked_core = Some(reference.clone());
    }

    for other in state.teams.cores(team) {
        let other_building = building(world, access, other, None, None);
        if other_building.tile == position {
            continue;
        }
        capacity = capacity.wrapping_add(world.block(other_building.block).item_capacity);
        for &storage in &other_building.proximity {
            if world.core_owns_storage(other, storage) {
                capacity = capacity.wrapping_add(
                    world
                        .block(world.build_at(storage).unwrap().block)
                        .item_capacity,
                );
            }
        }
    }
    core_state_mut(world, access, reference).storage_capacity = capacity;
    if !world.is_generating() {
        for item in 0..world.item_count {
            let item = item as ContentId;
            network.set(item, network.get(item).min(capacity));
        }
    }
    for core in state.teams.cores(team) {
        core_state_mut(world, access, core).storage_capacity = capacity;
    }
}

pub fn on_removed(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    state: &mut GameState,
    core: &Building,
    core_state: &CoreBuild,
) {
    let shared = shares_items(world, access, state, core);
    let network = core.items.as_ref().unwrap().share();
    let total_capacity = if shared {
        core_state.storage_capacity
    } else {
        core.proximity
            .iter()
            .copied()
            .filter(|&position| {
                world.core_owns_storage(&core.reference, position)
                    && world
                        .build_at(position)
                        .unwrap()
                        .items
                        .as_ref()
                        .unwrap()
                        .ptr_eq(&network)
            })
            .map(|position| {
                world
                    .block(world.build_at(position).unwrap().block)
                    .item_capacity
            })
            .fold(0i32, i32::wrapping_add)
    };
    let snapshot = network.copy();
    detach_storage(
        world,
        &core.reference,
        &core.proximity,
        network,
        &snapshot,
        total_capacity,
        shared,
    );
    unregister(world, access, state, core.team, &core.reference);
}

pub fn change_team(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    next: TeamId,
    update_power: bool,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let access = UnitCombatAccess::new(units);
    let core = building(
        world,
        &access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    if core.team == next {
        return Ok(());
    }
    let (previous, proximity, mut network, capacity) = (
        core.team,
        core.proximity.clone(),
        core.items.as_ref().unwrap().share(),
        world.block(core.block).item_capacity,
    );
    let snapshot = network.copy();
    let total_capacity =
        core_state(world, &access, reference, detached_unit.as_deref()).storage_capacity;
    drop(access);
    detach_storage(
        world,
        reference,
        &proximity,
        network.share(),
        &snapshot,
        total_capacity,
        true,
    );

    let shared = {
        let access = UnitCombatAccess::new(units);
        let core = building(
            world,
            &access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        shares_items(world, &access, frame.state, core)
    };
    if shared {
        let mut items = ItemModule::new(world.item_count);
        for item in 0..world.item_count {
            let item = item as ContentId;
            let amount = capacity
                .min((snapshot.get(item) as f32 * capacity as f32 / total_capacity as f32) as i32);
            items.set(item, amount);
            network.remove(item, amount);
        }
        world
            .resolve_building_ref_mut_with_detached(
                units,
                reference,
                detached_building.as_deref_mut(),
                detached_unit.as_deref_mut(),
                None,
            )
            .items = Some(items);
    }
    unregister(
        world,
        &mut UnitCombatAccess::new(units),
        frame.state,
        previous,
        reference,
    );

    let existing = frame
        .state
        .teams
        .cores(next)
        .iter()
        .find(|other| **other != *reference)
        .cloned();
    if let Some(existing) = existing {
        let access = UnitCombatAccess::new(units);
        let items = building(
            world,
            &access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        )
        .items
        .as_ref()
        .unwrap()
        .share();
        let mut target = building(world, &access, &existing, None, None)
            .items
            .as_ref()
            .unwrap()
            .share();
        if !target.ptr_eq(&items) {
            target.add_module(&items);
        }
    }

    block_unit_world::change_team_base(
        world,
        combat,
        units,
        frame,
        reference,
        next,
        update_power,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )?;
    // BuildTeamChangeEvent listeners may remove or replace the tile. Java
    // continues on this same CoreBuild object, not the tile's replacement.
    on_proximity_update(
        world,
        &mut UnitCombatAccess::new(units),
        frame.state,
        reference,
    );
    frame.fire_event(
        world,
        units,
        &mut CoreChangeEvent {
            core: reference.clone(),
        },
        detached_unit,
        detached_building,
    )
}

/// Time.run(0) retains `this`; tile, block and lastDamage remain live reads.
#[derive(Clone, Debug)]
pub struct CoreCaptureTask {
    pub core: BuildingRef,
}

pub fn after_destroyed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let enclosing_block = building(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .block;
    block_unit_world::after_destroyed_base(
        world,
        combat,
        access,
        frame,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )?;
    if frame.state.rules.core_capture && !frame.services.net.client() {
        let core = building(
            world,
            access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let tile = block_unit_world::source_tile(core);
        let block = core.block;
        let team = core_state(world, access, reference, detached_unit.as_deref()).last_damage;
        let position = tile.position();
        world.set_block_live(
            (position >> 16) as i16 as i32,
            position as i16 as i32,
            block,
            team,
            0,
            combat,
            access,
            frame,
        )?;

        // setBlock invokes created synchronously. The next source expression
        // reads this.tile again, rather than using the pre-callback Tile value.
        let tile = block_unit_world::source_tile(building(
            world,
            access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        ));
        let new_core = world.buildings[&tile.building(world).unwrap()].tile;
        let LogisticsBlock::Core(config) = &world.logistics.definitions[&enclosing_block] else {
            unreachable!()
        };
        let invincibility = config.capture_invincibility;
        let LogisticsState::Core(state) = world.logistics.states.get_mut(&new_core).unwrap() else {
            unreachable!()
        };
        state.iframes = invincibility;
        if frame.services.net.server() {
            world.timers.run(
                0.0,
                SimulationTask::CoreCapture(CoreCaptureTask {
                    core: reference.clone(),
                }),
            );
        }
    }
    Ok(())
}

pub fn run_core_capture(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    task: CoreCaptureTask,
) -> io::Result<()> {
    use crate::net::{rpc::RpcPacket, rpc_schema::RpcId};
    let core = building(world, access, &task.core, None, None);
    let tile = block_unit_world::source_tile(core);
    let block = core.block;
    let team = core_state(world, access, &task.core, None).last_damage;
    let position = tile.position();
    // Tile.setNet -> generated Call.setTile: run the local body before encoding
    // or sending, and keep the arguments evaluated at the lambda invocation.
    if frame.services.net.invokes_locally(RpcId::SetTile) {
        world.set_block_live(
            (position >> 16) as i16 as i32,
            position as i16 as i32,
            block,
            team,
            0,
            combat,
            access,
            frame,
        )?;
    }
    if frame.services.net.transmits(RpcId::SetTile) {
        frame
            .services
            .net
            .send_rpc(&RpcPacket::new(RpcId::SetTile, |output| {
                output.write_i32(position)?;
                output.write_i16(block)?;
                output.write_u8(team)?;
                output.write_i32(0)
            })?)?;
    }
    Ok(())
}
