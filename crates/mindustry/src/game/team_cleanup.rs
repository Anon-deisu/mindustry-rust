// Source: core/src/mindustry/game/Teams.java (TeamData cleanup and destroyPayload)
// Source: core/src/mindustry/core/Logic.java (AI-core BlockDestroyEvent post)
use super::{building_events::add_plan_ref, team::DERELICT};
use crate::{
    TeamId, TilePosition,
    arc::math::{Mathf, Rect, geom::Geometry},
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitCombatAccess, simulation_timers::SimulationTask, unit_ref::UnitRef,
    },
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{
        BuildingRef, TILE_SIZE,
        blocks::{
            defense::block_unit_world, distribution::runtime::LogisticsBlock, payloads::Payload,
        },
    },
};
use std::{cell::RefCell, io};

struct CleanupTeamChange<'ctx, 'unit_store, 'frame, 'services> {
    world: &'ctx mut World,
    combat: &'ctx mut CombatWorld,
    units: &'ctx mut UnitCombatAccess<'unit_store>,
    frame: &'ctx mut UnitFrameContext<'frame, 'services>,
    scratch: crate::world::blocks::power::team_change::TeamChangeScratch,
}

impl crate::world::blocks::power::team_change::TeamChangeContext
    for CleanupTeamChange<'_, '_, '_, '_>
{
    fn scratch(&self) -> &crate::world::blocks::power::team_change::TeamChangeScratch {
        &self.scratch
    }

    fn scratch_mut(&mut self) -> &mut crate::world::blocks::power::team_change::TeamChangeScratch {
        &mut self.scratch
    }

    fn build_at(&self, position: TilePosition) -> Option<BuildingRef> {
        self.world.current_build_ref(position)
    }

    fn building(&self, reference: &BuildingRef) -> &crate::world::Building {
        crate::world::blocks::defense::block_unit_world::resolve_building(
            self.world, self.units, reference, None, None,
        )
    }

    fn building_mut(&mut self, reference: &BuildingRef) -> &mut crate::world::Building {
        crate::world::blocks::defense::block_unit_world::resolve_building_mut(
            self.world, self.units, reference, None, None,
        )
    }

    fn change_team(
        &mut self,
        reference: &BuildingRef,
        team: TeamId,
        update_power: bool,
    ) -> io::Result<()> {
        crate::world::blocks::defense::block_unit_world::change_team(
            self.world,
            self.combat,
            self.units.world,
            self.frame,
            reference,
            team,
            update_power,
            None,
            None,
        )
    }

    fn reflow_power_graph(&mut self, reference: &BuildingRef) -> io::Result<()> {
        self.world.reflow_team_power_ref(reference, self.units);
        Ok(())
    }

    fn update_power_graph(&mut self, reference: &BuildingRef) -> io::Result<()> {
        self.world.update_team_power_ref(reference, self.units);
        Ok(())
    }
}

/// The local and received Tile.setTeams calls share the same two-pass power reflow.
pub(crate) fn apply_team_changes(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    positions: &[TilePosition],
    team: TeamId,
) -> io::Result<()> {
    let mut change = CleanupTeamChange {
        world,
        combat,
        units,
        frame,
        scratch: Default::default(),
    };
    crate::world::blocks::power::team_change::set_teams(&mut change, Some(positions), team)
}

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
    let range = frame.state.rules.enemy_core_build_radius;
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
        if world
            .logistics
            .definitions
            .get(&building.block.object_id())
            .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)))
        {
            block_unit_world::kill_building_ref(
                world, combat, units, frame, &reference, None, None,
            )?;
        } else {
            schedule_derelict(world, combat, units, frame, reference)?;
        }
    }
    finish_schedule_derelict(world, combat, units, frame)?;
    for unit in &frame.state.teams.get(team).unwrap().units {
        let delay = world.rng.random(0.0, 60.0 * 5.0);
        world.timers.schedule(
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
        team,
        Rect::new(x - range, y - range, range * 2.0, range * 2.0),
    );
    for reference in buildings {
        let building = world.resolve_building_ref(units.world, &reference, None);
        if !world.resolve_block(&building.block).privileged
            && Mathf::within(building.x, building.y, x, y, range)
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
            schedule_derelict(world, combat, units, frame, reference)?;
        }
    }
    finish_schedule_derelict(world, combat, units, frame)?;
    if let Some(sector) = frame.state.get_sector() {
        let replacements = frame.services.planets[sector.planet as usize]
            .sector_capture_replacements
            .clone();
        let applies = replacements.keys().any(|block| {
            world
                .block_indexer
                .is_block_present(world.resolve_block(block).id)
        });
        if applies {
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
                if let Some(floor) = replacements.get(&tile.floor) {
                    let outside_core = !core_within(
                        world,
                        units.world,
                        frame.state,
                        team,
                        tile.worldx(),
                        tile.worldy(),
                        range,
                    );
                    if outside_core {
                        world.set_floor_ref_with_context(x, y, floor.clone(), units, frame)?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn schedule_derelict(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: BuildingRef,
) -> io::Result<()> {
    let building = world.resolve_building_ref(units.world, &reference, None);
    let (id, position) = (building.id, building.pos());
    DERELICT_BUFFER.with_borrow_mut(|buffer| buffer.push(position));
    // Earlier kills may have removed a later building from the live index.
    // The quadtree snapshot still refers to that same building and its payload.
    let payload = match world.building_ref_parts(units.world).find_payload(&reference) {
        Some(owner) => owner.payload(world),
        None => world.building_payload(id),
    }
    .map_err(io::Error::other)?;
    if matches!(payload, Some(Payload::Unit(_))) {
        if frame.services.net.invokes_locally(RpcId::DestroyPayload) {
            units.destroy_building_unit_payload(world, combat, frame, &reference)?;
        }
        if frame.services.net.transmits(RpcId::DestroyPayload) {
            let packet =
                RpcPacket::new(RpcId::DestroyPayload, |output| output.write_i32(position))?;
            frame.services.net.send_rpc(&packet)?;
        }
    }
    if world.rng.chance(0.2) {
        let delay = world.rng.random(0.0, 60.0 * 6.0);
        world.timers.schedule(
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
            apply_team_changes(world, combat, units, frame, &chunk, DERELICT)?;
        }
        if frame.services.net.transmits(RpcId::SetTeams) {
            let packet = RpcPacket::new(RpcId::SetTeams, |output| {
                crate::io::type_io::write_ints(output, &chunk)?;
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
        Mathf::within(core.x, core.y, x, y, range)
    })
}
