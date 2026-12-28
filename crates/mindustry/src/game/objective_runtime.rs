// Source: core/src/mindustry/game/MapObjectives.java
// Source: core/src/mindustry/logic/LExecutor.java
use super::{GameState, GameStats, MapObjectiveUpdateContext};
use crate::{
    ContentId, TeamId,
    core::{World, simulation_events::UnitFrameContext},
    ctype::{ContentRef, ContentType, ContentValue},
    entities::{CombatWorld, UnitWorld},
    logic::{LExecutor, LogicError},
};
use std::{collections::HashSet, io};

pub struct ObjectiveRuntimeEvent {
    pub completed: i32,
    /// The source ignores invalid scripts; retain the actual unsupported/error evidence for the caller.
    pub script_error: Option<LogicError>,
}

/// The same input-selection container and weather definitions owned by the host.
pub struct ObjectiveEnvironment<'a> {
    pub selected_units: Option<crate::input::CommandSelection>,
    pub weather: &'a [crate::type_::Weather],
}

pub fn update_map_objectives(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    environment: &ObjectiveEnvironment<'_>,
    delta: f32,
) -> io::Result<Vec<ObjectiveRuntimeEvent>> {
    let network_client = frame.services.net.client();
    let mut objectives =
        super::MapObjectives::from_membership(frame.state.rules.objectives.membership());
    let mut context = RuntimeContext {
        world,
        units,
        combat,
        frame,
        environment,
        delta,
        events: Vec::new(),
    };
    objectives.update(&mut context, delta, network_client)?;
    Ok(context.events)
}

struct RuntimeContext<'a, 'frame, 'services> {
    world: &'a mut World,
    units: &'a mut UnitWorld,
    combat: &'a mut CombatWorld,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    environment: &'a ObjectiveEnvironment<'a>,
    delta: f32,
    events: Vec<ObjectiveRuntimeEvent>,
}
impl MapObjectiveUpdateContext for RuntimeContext<'_, '_, '_> {
    fn unlocked(&self, value: &ContentValue) -> bool {
        let content = match value {
            ContentValue::Block(reference) => &self.world.resolve_block(reference).content,
            ContentValue::Other(key) => match key.content_type {
                ContentType::Item => &self.world.items[key.id as usize].unlockable,
                ContentType::Liquid => &self.world.liquids[key.id as usize].unlockable,
                ContentType::Unit => &self.units.unit_type(key.id).unlockable,
                ContentType::Status => &self.units.status_effects[key.id as usize].unlockable,
                ContentType::Weather => &self.environment.weather[key.id as usize].unlockable,
                ContentType::Planet => &self.frame.services.planets[key.id as usize].unlockable,
                ContentType::Sector => &self.frame.services.presets[key.id as usize].unlockable,
                _ => unreachable!("Research/Produce reference UnlockableContent"),
            },
        };
        content.unlocked_rules(
            self.frame.services.net.client(),
            &self.frame.state.rules.researched,
        )
    }
    fn core_items(&self, item: ContentId) -> i32 {
        self.frame
            .state
            .teams
            .cores(self.frame.state.rules.default_team)
            .first()
            .map_or(0, |reference| {
                self.world
                    .resolve_building_ref(self.units, reference, None)
                    .items
                    .as_ref()
                    .unwrap()
                    .get(item)
            })
    }
    fn stats(&self) -> &GameStats {
        &self.frame.state.stats
    }
    fn unit_count(&self, unit: ContentId) -> i32 {
        self.frame
            .state
            .teams
            .get(self.frame.state.rules.default_team)
            .map_or(0, |team| team.count_type(unit))
    }
    fn timer_multiplier(&self) -> f32 {
        self.frame.state.rules.objective_timer_multiplier
    }
    fn building_at(&self, x: i32, y: i32) -> Option<(TeamId, ContentRef)> {
        self.world
            .build(x, y)
            .map(|building| (building.team, building.block.clone()))
    }
    fn wave_core_count(&self) -> usize {
        self.frame
            .state
            .teams
            .cores(self.frame.state.rules.wave_team)
            .len()
    }
    fn headless(&self) -> bool {
        self.frame.services.headless
    }
    fn selected_commanded_unit(&self) -> bool {
        self.environment
            .selected_units
            .as_ref()
            .unwrap()
            .borrow()
            .iter()
            .any(|reference| {
                let unit = self.units.resolve_ref(self.world, reference, None);
                if unit.controller != crate::entities::units::UnitControllerKind::Command {
                    return false;
                }
                let crate::ai::types::ControllerState::Command(command) =
                    self.units.controller_ref(self.world, reference).unwrap()
                else {
                    unreachable!("Command unit owns its original CommandAI")
                };
                command.has_command()
            })
    }
    fn flags(&self) -> &HashSet<String> {
        &self.frame.state.rules.objective_flags
    }
    fn complete_objective(&mut self, index: i32) -> io::Result<()> {
        let script_error = crate::net::call::complete_objective_parts(
            self.world,
            self.units,
            self.combat,
            self.frame,
            index,
            self.delta,
        )?;
        self.events.push(ObjectiveRuntimeEvent {
            completed: index,
            script_error,
        });
        Ok(())
    }
}

/// NetClient.completeObjective's local body, shared by the generated call and
/// the received packet. Resolve the CURRENT executor before retaining its body.
pub fn complete_objective_body(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    index: i32,
    delta: f32,
) -> io::Result<Option<LogicError>> {
    let Some(reference) = frame.state.rules.objectives.get_ref(index) else {
        return Ok(None);
    };
    {
        let objective = reference.borrow();
        for flag in &objective.flags_removed {
            frame.state.rules.objective_flags.remove(flag);
        }
        frame
            .state
            .rules
            .objective_flags
            .extend(objective.flags_added.iter().cloned());
    }
    let code = {
        let mut objective = reference.borrow_mut();
        objective.set_completed_from_save(true);
        objective.completion_logic_code.clone()
    };
    // The synchronous script may replace Rules/its membership. No RefCell
    // borrow crosses this callback; reference retains the original done object.
    run_objective_script(world, units, combat, frame, code.as_deref(), delta)
}

fn run_objective_script(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    script: Option<&str>,
    delta: f32,
) -> io::Result<Option<LogicError>> {
    let Some(code) = script.filter(|code| !code.is_empty()) else {
        return Ok(None);
    };
    let mut runtime = std::mem::take(&mut world.processors);
    runtime.globals.update_time(
        frame.state.tick,
        frame.state.wave,
        frame.state.wavetime,
        world.width(),
        world.height(),
    );
    runtime.globals.update_network(frame.services.net.client());
    runtime.rules = frame.state.rules.clone();
    runtime.net_client = frame.services.net.client();
    runtime.delta = delta;
    let globals = runtime.globals.clone();
    let mut host = crate::world::blocks::logic::runtime::WorldLogicHost {
        world,
        units,
        combat,
        runtime: &mut runtime,
        globals: &globals,
        current: None,
        frame,
        weather: None,
    };
    let result = LExecutor::run_logic_script(code, 100_000, false, &globals, &mut host, delta);
    world.processors = runtime;
    match result {
        Ok(_) => Ok(None),
        // Original runLogicScript catches assembly errors only. An instruction
        // execution error aborts this completion before its outgoing packet.
        Err(error @ LogicError::Assembly(_)) => Ok(Some(error)),
        Err(error @ LogicError::Execution(_)) => Err(io::Error::other(error)),
    }
}
