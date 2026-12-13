// Source: core/src/mindustry/game/Teams.java (TeamData cleanup and destroyPayload)
use crate::ai::block_indexer::BuildingIndexContext;
// Source: core/src/mindustry/core/Logic.java (AI-core BlockDestroyEvent post)
use super::{building_events::add_plan_ref, team::DERELICT};
use crate::{
    TeamId, TilePosition,
    arc::math::{Mathf, Rect, geom::Geometry},
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitCombatAccess, simulation_timers::SimulationTask, unit_ref::UnitRef,
    },
    io::type_io,
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{
        BuildingRef, TILE_SIZE,
        blocks::{
            defense::block_unit_world,
            distribution::{runtime::LogisticsState, state_refs},
        },
    },
};
use std::{cell::RefCell, io};

thread_local! {
    // TeamData's source static buffer is shared across teams, including synchronous re-entry.
    static DERELICT_BUFFER: RefCell<Vec<TilePosition>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Debug)]
pub enum TeamCleanupTask {
    BuildingKill(BuildingRef),
    UnitKillIfTeam { unit: UnitRef, team: TeamId },
}

pub fn run_task(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    task: TeamCleanupTask,
) -> io::Result<()> {
    match task {
        TeamCleanupTask::BuildingKill(building) => {
            block_unit_world::kill_building_ref(world, combat, units, frame, &building, None, None)
        }
        TeamCleanupTask::UnitKillIfTeam { unit, team } => {
            if units.resolve_ref(world, &unit, None).team == team {
                units.kill_ref(world, combat, frame, &unit, None)?;
            }
            Ok(())
        }
    }
}

/// Core.app.post retains the old CoreBuild object, not its tile or team snapshot.
pub fn run_core_destroyed(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    core: &BuildingRef,
) -> io::Result<()> {
    let core = world.resolve_building_ref(units.world, core, None);
    let (team, x, y) = (core.team, core.x, core.y);
    let range = frame.state.rules.borrow().enemy_core_build_radius;
    time_destroy(world, combat, units, frame, team, x, y, range)
}

pub fn destroy_to_derelict(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    team: TeamId,
) -> io::Result<()> {
    let buildings = world.block_indexer.team_buildings(world, team);
    frame
        .state
        .teams
        .get(team)
        .unwrap()
        .plans
        .borrow_mut()
        .clear();
    for reference in buildings {
        let building = world.resolve_building_ref(units.world, &reference, None);
        let block = world.resolve_block(&building.block);
        if block.privileged {
            continue;
        }
        if matches!(state_refs::state(world, units, &reference, None, None), Some(LogisticsState::Core(_))) {
            block_unit_world::kill_building_ref(
                world, combat, units, frame, &reference, None, None,
            )?;
        } else {
            schedule_derelict(world, units, combat, frame, reference)?;
        }
    }
    finish_schedule_derelict(world, combat, units, frame)?;
    for unit in &frame.state.teams.get(team).unwrap().units {
        let delay = world.rng.random(0.0, 60.0 * 5.0);
        world.timers.run(
            delay,
            SimulationTask::TeamCleanup(TeamCleanupTask::UnitKillIfTeam {
                unit: unit.clone(),
                team,
            }),
        );
    }
    Ok(())
}

pub fn time_destroy(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    team: TeamId,
    x: f32,
    y: f32,
    range: f32,
) -> io::Result<()> {
    let buildings = world.block_indexer.intersect_team_buildings(
        world,
        &BuildingIndexContext::new(world, units.world),
        team,
        Rect::new(x - range, y - range, range * 2.0, range * 2.0),
    );
    for reference in buildings {
        let building = world.resolve_building_ref(units.world, &reference, None);
        if !world.resolve_block(&building.block).privileged
            && within(building.x, building.y, x, y, range)
            && !core_within(
                world,
                units.world,
                frame.state,
                team,
                building.x,
                building.y,
                range,
            )
        {
            schedule_derelict(world, units, combat, frame, reference)?;
        }
    }
    finish_schedule_derelict(world, combat, units, frame)?;
    if let Some(sector) = frame.state.get_sector() {
        if frame.services.planets[sector.planet as usize]
            .sector_capture_replacements
            .keys()
            .any(|block| world.block_indexer.is_block_present(world.resolve_block(block).id()))
        {
            let mut tiles = Vec::new();
            Geometry::circle_bounded(
                World::to_tile(x),
                World::to_tile(y),
                world.width(),
                world.height(),
                Mathf::round(range / TILE_SIZE),
                |x, y| tiles.push((x, y)),
            );
            for (x, y) in tiles {
                let tile = world.raw_tile(x, y);
                let replacement = frame.services.planets[sector.planet as usize]
                    .sector_capture_replacements.get(&tile.floor).cloned();
                if let Some(floor) = replacement {
                    if !core_within(
                        world,
                        units.world,
                        frame.state,
                        team,
                        tile.worldx(),
                        tile.worldy(),
                        range,
                    ) {
                        let reference = tile.object_ref();
                        let floor = world.floor(&floor).map(|_| floor.clone()).unwrap();
                        world.set_floor_on_tile(&reference, floor, units, combat, frame, None)?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn schedule_derelict(
    world: &mut World,
    units: &mut UnitCombatAccess<'_>,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: BuildingRef,
) -> io::Result<()> {
    let building = world.resolve_building_ref(units.world, &reference, None);
    let position = building.pos();
    DERELICT_BUFFER.with_borrow_mut(|buffer| buffer.push(position));
    let has_unit_payload = {
        let parts = world.building_ref_parts(units.world);
        let payload = match parts.find_payload(&reference) {
            Some(building) => building.payload(world),
            None => world.building_payload(parts.resolve(&reference, &[], &[], &[]).id),
        }.map_err(io::Error::other)?;
        payload.is_some_and(|payload| payload.unit_ref().is_some())
    };
    if has_unit_payload {
        if frame.services.net.invokes_locally(RpcId::DestroyPayload) {
            units.destroy_building_unit_payload(world, combat, frame, &reference)?;
        }
        if frame.services.net.transmits(RpcId::DestroyPayload) {
            let position = world.resolve_building_ref(units.world, &reference, None).pos();
            let packet =
                RpcPacket::new(RpcId::DestroyPayload, |output| output.write_i32(position))?;
            frame.services.net.send_rpc(&packet)?;
        }
    }
    if world.rng.chance(0.2) {
        let delay = world.rng.random(0.0, 60.0 * 6.0);
        world.timers.run(
            delay,
            SimulationTask::TeamCleanup(TeamCleanupTask::BuildingKill(reference.clone())),
        );
    }
    let visibility = crate::core::logic::frame_build_visibility(world, frame);
    let environment = crate::core::logic::frame_build_environment(world, frame, &visibility);
    add_plan_ref(world, &environment, units.world, &reference, false, true).map_err(io::Error::other)
}

fn finish_schedule_derelict(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<()> {
    let mut index = 0;
    loop {
        // IntSeq.chunked rereads size/items each iteration, and copies only this slice.
        let chunk = DERELICT_BUFFER.with_borrow(|buffer| {
            (index < buffer.len()).then(|| buffer[index..(index + 1000).min(buffer.len())].to_vec())
        });
        let Some(chunk) = chunk else {
            break;
        };
        if frame.services.net.invokes_locally(RpcId::SetTeams) {
            crate::world::blocks::power::team_change::set_teams_runtime(
                world,
                combat,
                units,
                frame,
                Some(&chunk),
                DERELICT,
            )?;
        }
        if frame.services.net.transmits(RpcId::SetTeams) {
            let packet = RpcPacket::new(RpcId::SetTeams, |output| {
                type_io::write_ints(output, &chunk)?;
                output.write_u8(DERELICT)
            })?;
            frame.services.net.send_rpc(&packet)?;
        }
        index += 1000;
    }
    DERELICT_BUFFER.with_borrow_mut(Vec::clear);
    Ok(())
}
fn core_within(
    world: &World,
    units: &crate::entities::UnitWorld,
    state: &super::GameState,
    team: TeamId,
    x: f32,
    y: f32,
    range: f32,
) -> bool {
    state.teams.cores(team).iter().any(|reference| {
        let core = world.resolve_building_ref(units, reference, None);
        within(core.x, core.y, x, y, range)
    })
}
fn within(x: f32, y: f32, other_x: f32, other_y: f32, range: f32) -> bool {
    Mathf::within(x, y, other_x, other_y, range)
}
