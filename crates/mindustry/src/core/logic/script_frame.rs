// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/ai/WaveSpawner.java
// Source: core/src/mindustry/logic/LExecutor.java
// Source: core/src/mindustry/mod/Scripts.java
use super::{Logic, LogicEvent, RuntimeServices, UnitFrameContext, World};
use crate::{
    arc::util::Time,
    entities::{CombatWorld, PlayerWorld, UnitWorld, WeatherWorld, effect::EffectSystem},
    game::{FogControl, GameState},
    modding::{script_host::GameHost, scripts::{ScriptError, Scripts}},
};
use std::io;

/// Fields of Logic needed by script callbacks in addition to UnitFrameContext.
/// Processors and wave spawns reborrow these for the duration of each callback.
pub struct ScriptFrame<'a> {
    pub weather: &'a mut WeatherWorld,
    pub time: &'a Time,
    pub events: &'a mut Vec<LogicEvent>,
    pub mouse_world: Option<(f32, f32)>,
}

impl ScriptFrame<'_> {
    pub(crate) fn reborrow(&mut self) -> ScriptFrame<'_> {
        ScriptFrame {
            weather: self.weather,
            time: self.time,
            events: self.events,
            mouse_world: self.mouse_world,
        }
    }

    pub(crate) fn fire(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        event: LogicEvent,
    ) -> io::Result<()> {
        world.script_events.push(event);
        ScriptLogic {
            world,
            units,
            combat,
            state: frame.state,
            players: frame.players,
            effects: frame.effects,
            fog: frame.fog,
            weather: self.weather,
            time: self.time,
            events: self.events,
            mouse_world: self.mouse_world,
        }
        .flush_script_events(frame.services)
    }
}

/// A carried processor is reached through the payload update path. Lease the
/// same fields to that pass, returning them before handling its Result.
#[derive(Default)]
pub(crate) struct PayloadScriptFrame {
    weather: WeatherWorld,
    time: Time,
    events: Vec<LogicEvent>,
    mouse_world: Option<(f32, f32)>,
}

impl PayloadScriptFrame {
    pub(crate) fn exchange(
        &mut self,
        weather: &mut WeatherWorld,
        time: &mut Time,
        events: &mut Vec<LogicEvent>,
        mouse_world: &mut Option<(f32, f32)>,
    ) {
        std::mem::swap(&mut self.weather, weather);
        std::mem::swap(&mut self.time, time);
        std::mem::swap(&mut self.events, events);
        std::mem::swap(&mut self.mouse_world, mouse_world);
    }

    pub(crate) fn borrow(&mut self) -> ScriptFrame<'_> {
        ScriptFrame {
            weather: &mut self.weather,
            time: &self.time,
            events: &mut self.events,
            mouse_world: self.mouse_world,
        }
    }
}

/// Script-visible borrows, whether Logic is whole or split for an instruction.
/// No GameState or entity group is cloned across an Events.fire boundary.
pub struct ScriptLogic<'a> {
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub combat: &'a mut CombatWorld,
    pub state: &'a mut GameState,
    pub players: &'a mut PlayerWorld,
    pub effects: &'a mut EffectSystem,
    pub fog: &'a mut FogControl,
    pub weather: &'a mut WeatherWorld,
    pub time: &'a Time,
    pub events: &'a mut Vec<LogicEvent>,
    pub mouse_world: Option<(f32, f32)>,
}

impl<'a> From<&'a mut Logic> for ScriptLogic<'a> {
    fn from(logic: &'a mut Logic) -> Self {
        Self {
            world: &mut logic.world,
            units: &mut logic.units,
            combat: &mut logic.combat,
            state: &mut logic.state,
            players: &mut logic.players,
            effects: &mut logic.effects,
            fog: &mut logic.fog,
            weather: &mut logic.weather,
            time: &logic.time,
            events: &mut logic.events,
            mouse_world: logic.script_mouse_world,
        }
    }
}

impl ScriptLogic<'_> {
    pub(crate) fn refresh_team_stats(&mut self) {
        Logic::refresh_team_stats_parts(self.world, self.units, self.state, self.players);
    }

    pub(crate) fn build_visibility(&self) -> crate::world::meta::VisibilityContext {
        super::build_visibility_for(
            self.world,
            self.state,
            self.world.legacy_launch_pads(&self.state.rules),
        )
    }

    pub(super) fn flush_script_events(self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.events.append(&mut self.world.script_events);
        if services.script_runtime.is_none() {
            return Ok(());
        }
        self.with_script_host(services, |scripts, host| scripts.pump_events(host))
    }

    pub(super) fn with_script_host(
        self,
        services: &mut RuntimeServices<'_>,
        dispatch: impl FnOnce(&mut Scripts, &mut GameHost<'_>) -> Result<(), ScriptError>,
    ) -> io::Result<()> {
        let scripts = services.script_runtime.as_deref_mut().unwrap();
        let mut consumed = 0;
        let mut host = GameHost::from_parts(
            self,
            services.registry,
            services.planets,
            services.settings,
            services.script_bundle.unwrap(),
            Some(services.net),
            services.local_player_id,
            services.headless,
            scripts.event_hub(),
            &mut consumed,
        )
        .with_net_server(services.net_server);
        let result = dispatch(scripts, &mut host);
        host.logic.events.drain(..*host.event_cursor);
        result.map_err(io::Error::other)
    }
}
