// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java (produced)
//! Live LandingPad execution. Every gameplay mutation is committed to the
//! original building before synchronous unlock listeners can inspect it.
use super::landing_pad::{LandingPad, LandingPadBuild, state_for_ref, with_pad_state};
use crate::{
    ContentId, TilePosition,
    arc::{
        graphics::Color,
        math::{
            Angles, Mathf,
            interp::{Interp, Interpolation},
        },
    },
    core::{World, runtime_context::UnitFrameContext},
    ctype::unlockable_content::RuntimeUnlockContext,
    entities::{CombatWorld, UnitCombatAccess, UnitWorld, combat_world::CombatEvent},
    game::{SectorInfo, event_type::UnlockEvent},
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{
        Building, BuildingRef, TILE_SIZE,
        blocks::distribution::{
            runtime::{LogisticsBlock, LogisticsState},
            transfer_refs::dump_accumulate_ref,
        },
        building_ref::{self, BuildingRefTarget},
    },
};
use std::{cell::Ref, io};

pub fn register_reset_listener(events: &crate::core::simulation_events::SimulationEventBus) {
    events.on(&crate::arc::events::EventListener::<
        crate::core::simulation_events::SimulationEvents,
        crate::game::event_type::ResetEvent,
    >::new(|_, context, _| {
        context.world.logistics.landing_queue.reset();
        Ok(())
    }));
}

pub fn landed(
    world: &mut World,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    position: Option<TilePosition>,
) -> io::Result<()> {
    let Some(building) = position.and_then(|position| world.build_at(position)) else {
        return Ok(());
    };
    let Some(definition) = world.logistics.definitions.get(&building.block.object_id()) else {
        return Ok(());
    };
    let definition = definition.borrow();
    let LogisticsBlock::LandingPad(config) = &*definition else {
        return Ok(());
    };
    let land_sound = config.land_sound.clone();
    let land_sound_volume = config.land_sound_volume;
    drop(definition);
    let (reference, x, y, team) = (
        building.reference.clone(),
        building.x,
        building.y,
        building.team,
    );
    let LogisticsState::LandingPad(pad) = world.logistics.states.get_ref_mut(&reference).unwrap()
    else {
        unreachable!()
    };
    let Some(item) = pad.begin_arrival() else {
        return Ok(());
    };
    combat.events.push(CombatEvent::Sound {
        name: land_sound,
        x,
        y,
        pitch: 1.0,
        volume: land_sound_volume,
    });
    if frame.state.is_campaign() && team == frame.state.rules.default_team {
        let sector = frame.state.rules.sector.unwrap();
        frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
            .info
            .import_cooldown_timers
            .insert(item, 0.0);
    }
    Ok(())
}

pub fn call_landed(
    world: &mut World,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    position: Option<TilePosition>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::LandingPadLanded) {
        landed(world, combat, frame, position)?;
    }
    if frame.services.net.transmits(RpcId::LandingPadLanded) {
        let packet = RpcPacket::new(RpcId::LandingPadLanded, |out| {
            out.write_i32(position.unwrap_or(-1))
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn update_timers(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    item_capacity: i32,
    delta: f32,
) -> io::Result<()> {
    if !frame.state.is_campaign()
        || world.logistics.landing_queue.last_update_id == frame.state.update_id
    {
        return Ok(());
    }
    world.logistics.landing_queue.last_update_id = frame.state.update_id;
    let sector = frame.state.rules.sector.unwrap();
    SectorInfo::get_sector_import_rates(
        sector,
        frame.services.planets,
        frame.state,
        world.item_count,
    );
    let info = &mut frame.services.planets[sector.planet as usize].sectors[sector.id as usize].info;
    for item in &world.items {
        let imported_per_frame = info.import_rate_cache.as_ref().unwrap()[item.id as usize] / 60.0;
        if imported_per_frame > 0.0 {
            let frames_between_arrival = item_capacity as f32 / imported_per_frame;
            *info.import_cooldown_timers.entry(item.id).or_insert(0.0) +=
                1.0 / frames_between_arrival * delta;
        } else {
            info.import_cooldown_timers.insert(item.id, 0.0);
        }
    }
    let keys: Vec<_> = world
        .logistics
        .landing_queue
        .waiting
        .keys()
        .cloned()
        .collect();
    for item in keys {
        // No callback executes while this Seq is being filtered/sorted. Restore
        // its exact backing order before Call can invoke application code.
        let mut pads = std::mem::take(
            world
                .logistics
                .landing_queue
                .waiting
                .get_mut(&item)
                .unwrap(),
        );
        let mut index = 0;
        while index < pads.len() {
            if state_for_ref(world, access.world, &pads[index]).config != Some(item.id()) {
                pads.swap_remove(index);
            } else {
                index += 1;
            }
        }
        pads.sort_by(|a, b| {
            (state_for_ref(world, access.world, a).priority as f32)
                .total_cmp(&(state_for_ref(world, access.world, b).priority as f32))
        });
        let endpoints = pads
            .first()
            .map(|first| (first.clone(), pads.last().unwrap().clone()));
        *world
            .logistics
            .landing_queue
            .waiting
            .get_mut(&item)
            .unwrap() = pads;
        if let Some((first, head)) = endpoints {
            let position = world.resolve_building_ref(access.world, &first, None).tile;
            call_landed(world, combat, frame, Some(position))?;
            let first_priority = state_for_ref(world, access.world, &first).priority;
            let head_priority = state_for_ref(world, access.world, &head).priority;
            with_pad_state(world, access.world, &first, |pad| {
                pad.priority = head_priority
            });
            with_pad_state(world, access.world, &head, |pad| {
                pad.priority = first_priority
            });
            world
                .logistics
                .landing_queue
                .waiting
                .get_mut(&item)
                .unwrap()
                .clear();
        }
    }
    Ok(())
}

pub fn update(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    position: TilePosition,
    delta: f32,
) -> io::Result<()> {
    let source = world.build_at(position).unwrap().object_ref();
    update_ref(world, combat, access, frame, source, delta)
}

pub(crate) fn update_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: BuildingRef,
    delta: f32,
) -> io::Result<()> {
    let building = world.resolve_building_ref(access.world, &source, None);
    let capacity = world.resolve_block(&building.block).item_capacity;
    update_timers(world, combat, access, frame, capacity, delta)?;
    if state_for_ref(world, access.world, &source)
        .arriving
        .is_some()
    {
        if !frame.services.headless {
            let emit = with_pad(world, access.world, &source, |_, pad, _| {
                pad.land_particle_timer += Interp::POW5_OUT.apply(pad.arriving_timer) * delta / 2.0;
                pad.land_particle_timer >= 1.0
            });
            if emit {
                let building = world.resolve_building_ref(access.world, &source, None);
                let origin = building.tile_ref().clone();
                let block = world.resolve_block(&world.resolve_tile(&origin).block);
                let (x, y, tx, ty, size, offset) = (
                    building.x,
                    building.y,
                    building.tile_x(),
                    building.tile_y(),
                    block.size,
                    block.size_offset,
                );
                for dx in 0..size {
                    for dy in 0..size {
                        // Tile.getLinkedTiles visits the tile itself for a
                        // single block, including a carried pad's emptyTile.
                        let tile = if size > 1 {
                            world.tile(tx + dx + offset, ty + dy + offset)
                        } else {
                            Some(world.resolve_tile(&origin))
                        };
                        if let Some(tile) = tile {
                            let (wx, wy, color) = (
                                tile.x as f32 * TILE_SIZE,
                                tile.y as f32 * TILE_SIZE,
                                world.resolve_block(&tile.floor).map_color,
                            );
                            if Mathf::chance(&mut world.rng, 0.1) {
                                let angle = Angles::angle_between(x, y, wx, wy)
                                    + world.rng.random(-30.0, 30.0);
                                let mut color = color;
                                color.mul(1.5 + world.rng.random(-0.15, 0.15));
                                frame.emit_plain_effect(
                                    &world.timers,
                                    "podLandDust",
                                    wx,
                                    wy,
                                    angle,
                                    color,
                                );
                            }
                        }
                    }
                }
                with_pad_state(world, access.world, &source, |pad| {
                    pad.land_particle_timer = 0.0
                });
            }
        }
        let arriving_timer = with_pad(world, access.world, &source, |building, pad, config| {
            pad.arriving_timer += delta / config.arrival_duration;
            let amount = Mathf::min(
                config.consume_liquid_amount / config.arrival_duration * delta,
                config.consume_liquid_amount - pad.liquid_removed,
            );
            pad.liquid_removed += amount;
            building
                .liquids
                .as_mut()
                .unwrap()
                .remove(config.consume_liquid, amount);
            pad.arriving_timer
        });
        let cooling_chance = definition(world, access.world, &source).cooling_effect_chance;
        if Mathf::chance_delta(
            &mut world.rng,
            (cooling_chance * Interp::POW5_OUT.apply(arriving_timer)) as f64,
            delta,
        ) {
            let building = world.resolve_building_ref(access.world, &source, None);
            frame.emit_plain_effect(
                &world.timers,
                &definition(world, access.world, &source).cooling_effect,
                building.x,
                building.y,
                0.0,
                Color::WHITE,
            );
        }
        if arriving_timer >= 1.0 {
            let (x, y) = with_pad(world, access.world, &source, |building, pad, config| {
                building.liquids.as_mut().unwrap().remove(
                    config.consume_liquid,
                    config.consume_liquid_amount - pad.liquid_removed,
                );
                (building.x, building.y)
            });
            frame.emit_plain_effect(
                &world.timers,
                &definition(world, access.world, &source).land_effect,
                x,
                y,
                0.0,
                Color::WHITE,
            );
            combat.events.push(CombatEvent::Shake {
                x,
                y,
                intensity: 3.0,
                duration: 3.0,
            });
            let fake = {
                let building = world.resolve_building_ref(access.world, &source, None);
                LandingPadBuild::is_fake(building, frame.state)
            };
            let capacity = {
                let building = world.resolve_building_ref(access.world, &source, None);
                world.resolve_block(&building.block).item_capacity
            };
            let arriving = with_pad(world, access.world, &source, |building, pad, _| {
                let item = pad.arriving.unwrap();
                building.items.as_mut().unwrap().set(item, capacity);
                item
            });
            let import = if !fake {
                let sector = frame.state.rules.sector.unwrap();
                frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
                    .info
                    .handle_production(arriving, capacity, world.item_count);
                if !frame.services.net.client() {
                    unlock_item(world, combat, access, frame, arriving)?;
                }
                let building = world.resolve_building_ref(access.world, &source, None);
                let capacity = world.resolve_block(&building.block).item_capacity;
                let sector = frame.state.rules.sector.unwrap();
                let info = &mut frame.services.planets[sector.planet as usize].sectors
                    [sector.id as usize]
                    .info;
                Some((info, capacity))
            } else {
                None
            };
            with_pad_state(world, access.world, &source, |pad| {
                pad.finish_arrival(import);
            });
        }
    }
    let building = world.resolve_building_ref(access.world, &source, None);
    let items = building.items.as_ref().unwrap();
    if items.total() > 0 {
        let item = state_for_ref(world, access.world, &source)
            .config
            .filter(|&item| items.get(item) == items.total());
        dump_accumulate_ref(
            world, combat, access, frame, &source, item, delta, None, None,
        )?;
    }
    with_pad(world, access.world, &source, |building, pad, config| {
        if pad.arriving.is_none() {
            pad.cooldown =
                Mathf::clamp(pad.cooldown - building.delta(delta) / config.cooldown_time);
        }
    });
    let pad = state_for_ref(world, access.world, &source);
    if let Some(item) = pad.config {
        let building = world.resolve_building_ref(access.world, &source, None);
        let fake = LandingPadBuild::is_fake(building, frame.state);
        if (fake
            || (frame.state.is_campaign()
                && !frame.services.planets[frame.state.get_planet() as usize]
                    .campaign_rules
                    .legacy_launch_pads))
            && pad.cooldown <= 0.0
            && building.efficiency > 0.0
            && building.items.as_ref().unwrap().total() == 0
        {
            let available = if fake {
                true
            } else {
                let sector = frame.state.rules.sector.unwrap();
                SectorInfo::get_sector_import_rate(
                    sector,
                    frame.services.planets,
                    frame.state,
                    world.item_count,
                    item,
                ) > 0.0
                    && frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
                        .info
                        .import_cooldown_timers
                        .get(&item)
                        .copied()
                        .unwrap_or(0.0)
                        >= 1.0
            };
            if available {
                let position = building.tile;
                if fake {
                    call_landed(world, combat, frame, Some(position))?;
                } else {
                    let item = world.items[item as usize].reference();
                    world
                        .logistics
                        .landing_queue
                        .waiting
                        .get_or_insert_with(item, Vec::new)
                        .push(source);
                }
            }
        }
    }
    Ok(())
}

pub fn unlock_item(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    item: ContentId,
) -> io::Result<()> {
    let mut event = None;
    world.items[item as usize].unlock(&mut RuntimeUnlockContext {
        state: frame.state,
        network_client: frame.services.net.client(),
        settings: frame.services.settings,
        unlocked_event: |content| event = Some(UnlockEvent::new(content)),
    });
    if let Some(mut event) = event {
        frame.fire_combat_event(world, access, combat, &mut event, None, None, None)?;
    }
    Ok(())
}

fn definition<'a>(
    world: &'a World,
    units: &UnitWorld,
    source: &BuildingRef,
) -> Ref<'a, LandingPad> {
    let object_id = world
        .resolve_building_ref(units, source, None)
        .block
        .object_id();
    Ref::map(
        world.logistics.definitions[&object_id].borrow(),
        |definition| {
            let LogisticsBlock::LandingPad(config) = definition else {
                unreachable!()
            };
            config
        },
    )
}
fn with_pad<R>(
    world: &mut World,
    units: &mut UnitWorld,
    source: &BuildingRef,
    action: impl FnOnce(&mut Building, &mut LandingPadBuild, &LandingPad) -> R,
) -> R {
    // The callback only receives the original building, state and definition.
    // World/service callbacks run outside this short definition borrow.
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
        let LogisticsState::LandingPad(pad) = state else {
            unreachable!()
        };
        let definition = world.logistics.definitions[&building.block.object_id()].borrow();
        let LogisticsBlock::LandingPad(config) = &*definition else {
            unreachable!()
        };
        action(building, pad, config)
    })
}
