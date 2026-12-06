// Source: core/src/mindustry/core/Logic.java (AI-core destroy and CoreChange listeners)
use std::io;

use crate::{
    arc::events::EventListener,
    core::{World, runtime_context::UnitFrameContext,
        simulation_events::{SimulationEventBus, SimulationEvents}},
    entities::{CombatWorld, UnitCombatAccess, application_tasks::ApplicationTask},
    game::{Team, event_type::{BlockDestroyEvent, CoreChangeEvent}, team::DERELICT},
    world::{BuildingRef, blocks::distribution::{runtime::LogisticsState, state_refs}},
};

#[derive(Clone)]
pub enum TeamCleanupAppTask {
    CoreDestroyed(BuildingRef),
    CoreChanged(BuildingRef),
}

pub fn register(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, BlockDestroyEvent>::new(|_, context, event| {
        let Some(reference) = event.tile().building_ref(context.world) else { return Ok(()); };
        let is_core = matches!(
            state_refs::state(context.world, &context.units, reference,
                context.detached_units.first().map(|unit| &**unit), None),
            Some(LogisticsState::Core(_)),
        );
        let core = context.building(reference);
        if is_core
            && Team::get(core.team as i32).is_ai(&context.state.rules.borrow(), context.state.is_campaign())
            && context.state.rules.borrow().core_destroy_clear
        {
            context.world.app_tasks.post(ApplicationTask::TeamCleanup(
                TeamCleanupAppTask::CoreDestroyed(reference.clone()),
            ));
        }
        Ok(())
    }));
    events.on(&EventListener::<SimulationEvents, CoreChangeEvent>::new(|_, context, event| {
        context.world.app_tasks.post(ApplicationTask::TeamCleanup(
            TeamCleanupAppTask::CoreChanged(event.core().clone()),
        ));
        Ok(())
    }));
}

pub fn run_task(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    task: TeamCleanupAppTask,
) -> io::Result<()> {
    match task {
        TeamCleanupAppTask::CoreDestroyed(core) => {
            super::team_cleanup::run_core_destroyed(world, combat, access, frame, &core)
        }
        TeamCleanupAppTask::CoreChanged(core) => {
            let core = world.resolve_building_ref(access.world, &core, None);
            let team = core.team;
            if frame.state.rules.borrow().cleanup_dead_teams
                && frame.state.rules.borrow().pvp
                && !core.added
                && team != DERELICT
                && frame.state.teams.cores(team).is_empty()
            {
                super::team_cleanup::destroy_to_derelict(world, combat, access, frame, team)?;
            }
            Ok(())
        }
    }
}
