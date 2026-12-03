// Source: core/src/mindustry/game/MapObjectives.java
// Source: core/src/mindustry/logic/LExecutor.java
use super::{GameState, GameStats, MapObjectiveUpdateContext};
use crate::{
    ContentId, EntityId, TeamId,
    core::{World, simulation_events::UnitFrameContext},
    ctype::{ContentKey, ContentType},
    entities::{CombatWorld, UnitWorld},
    logic::{LExecutor, LogicError},
};
use std::collections::HashSet;

pub struct ObjectiveRuntimeEvent {
    pub completed: usize,
    /// The source ignores invalid scripts; retain the actual unsupported/error evidence for the caller.
    pub script_error: Option<LogicError>,
}

/// External, read-only frame inputs needed by privileged objective scripts.
pub struct ObjectiveEnvironment<'a> {
    pub selected_units: &'a [EntityId],
}

pub fn update_map_objectives(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    environment: &ObjectiveEnvironment<'_>,
    headless: bool,
    delta: f32,
    additional_unlocked: impl Fn(ContentKey, &GameState) -> bool,
) -> Vec<ObjectiveRuntimeEvent> {
    let network_client = frame.services.net.client();
    let mut objectives = std::mem::take(&mut frame.state.rules.objectives);
    let mut context = RuntimeContext {
        world,
        units,
        combat,
        frame,
        environment,
        headless,
        delta,
        additional_unlocked,
        events: Vec::new(),
    };
    objectives.update(&mut context, delta, network_client);
    context.frame.state.rules.objectives = objectives;
    context.events
}

struct RuntimeContext<'a, 'frame, 'services, F: Fn(ContentKey, &GameState) -> bool> {
    world: &'a mut World,
    units: &'a mut UnitWorld,
    combat: &'a mut CombatWorld,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    environment: &'a ObjectiveEnvironment<'a>,
    headless: bool,
    delta: f32,
    additional_unlocked: F,
    events: Vec<ObjectiveRuntimeEvent>,
}
impl<F: Fn(ContentKey, &GameState) -> bool> MapObjectiveUpdateContext
    for RuntimeContext<'_, '_, '_, F>
{
    fn unlocked(&self, key: ContentKey) -> bool {
        let content = match key.content_type {
            ContentType::Item => &self.world.items[key.id as usize].unlockable,
            ContentType::Block => &self.world.block(key.id).content,
            ContentType::Liquid => &self.world.liquids[key.id as usize].unlockable,
            ContentType::Unit => &self.units.unit_type(key.id).unlockable,
            ContentType::Status => &self.units.status_effects[key.id as usize].unlockable,
            _ => return (self.additional_unlocked)(key, self.frame.state),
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
    fn building_at(&self, x: i32, y: i32) -> Option<(TeamId, ContentId)> {
        self.world
            .build(x, y)
            .map(|building| (building.team, building.block))
    }
    fn wave_core_count(&self) -> usize {
        self.frame
            .state
            .teams
            .cores(self.frame.state.rules.wave_team)
            .len()
    }
    fn headless(&self) -> bool {
        self.headless
    }
    fn selected_commanded_unit(&self) -> bool {
        self.environment.selected_units.iter().any(|id|matches!(self.units.ai.controllers.get(id),Some(crate::ai::types::ControllerState::Command(command))if command.has_command()))
    }
    fn flags(&self) -> &HashSet<String> {
        &self.frame.state.rules.objective_flags
    }
    fn flags_mut(&mut self) -> &mut HashSet<String> {
        &mut self.frame.state.rules.objective_flags
    }
    fn broadcast_completion(&mut self, index: usize) {
        self.events.push(ObjectiveRuntimeEvent {
            completed: index,
            script_error: None,
        });
    }
    fn run_logic_script(&mut self, script: Option<&str>) {
        let Some(code) = script.filter(|code| !code.is_empty()) else {
            return;
        };
        let mut runtime = std::mem::take(&mut self.world.processors);
        runtime.globals.update_time(
            self.frame.state.tick,
            self.frame.state.wave,
            self.frame.state.wavetime,
            self.world.width(),
            self.world.height(),
        );
        runtime.rules = self.frame.state.rules.clone();
        runtime.net_client = self.frame.services.net.client();
        runtime.delta = self.delta;
        let globals = runtime.globals.clone();
        let mut host = crate::world::blocks::logic::runtime::WorldLogicHost {
            world: self.world,
            units: self.units,
            combat: self.combat,
            runtime: &mut runtime,
            globals: &globals,
            current: None,
            frame: self.frame,
        };
        let result =
            LExecutor::run_logic_script(code, 100_000, false, &globals, &mut host, self.delta);
        self.world.processors = runtime;
        if let Err(error) = result {
            self.events.last_mut().unwrap().script_error = Some(error);
        }
    }
}
