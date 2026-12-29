// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/ClientLauncher.java
// Source: core/src/mindustry/core/GameState.java
// Source: core/src/mindustry/async/AsyncCore.java
// Source: server/src/mindustry/server/ServerLauncher.java
// Source: core/src/mindustry/ai/WaveSpawner.java
// Source: core/src/mindustry/entities/Fires.java
// Source: core/src/mindustry/logic/LExecutor.java
// Source: core/src/mindustry/entities/comp/StatusComp.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: server/src/mindustry/server/ServerControl.java
//! The authoritative game loop and the two application delta providers.
use super::{
    PerfCounter, PerfCounters,
    World,
    runtime_context::{RuntimeServices, UnitFrameContext},
};
use crate::{
    EntityId, TeamId,
    ai::{
        UnitWaveSpawnHost, WaveFrame, WaveSpawnEvent, WaveSpawnHost, WaveSpawner, WorldPathAdapter,
        WorldPathfinder,
    },
    asyncs::{PhysicsProcess, UnitPhysicsContext},
    content::StatusEffects,
    entities::{CombatWorld, FireContext, Fires, PuddleContext, Puddles, UnitRef, UnitWorld, WeatherWorld},
    game::{
        FogControl, GameState, GameStats, State, StateChangeEvent, event_type::Trigger,
    },
    type_::StatusEffect,
    world::{
        Building,
        blocks::{defense::runtime::DefenseRuntime, production::runtime::ProductionRuntime},
        consumers::{ConsumerContext, ConsumptionState},
    },
};
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

/// Control saves the current slot on defeat; Logic saves the sector on capture.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SectorSaveReason {
    Captured,
    Lost,
}
pub type SectorSave<'a> =
    dyn FnMut(&mut Logic, &mut RuntimeServices<'_>, SectorSaveReason) -> io::Result<()> + 'a;

#[derive(Clone, Debug)]
pub enum LogicEvent {
    Trigger(Trigger),
    StateChanged(StateChangeEvent),
    Play,
    Reset,
    Wave,
    Simulation(crate::modding::script_host::HostEvent),
    GameOver {
        winner: TeamId,
    },
    SectorCaptured(crate::game::event_type::SectorCaptureEvent),
    UnitSpawn {
        unit: UnitRef,
    },
}

#[derive(Debug)]
pub enum LogicResetError {
    Player(crate::entities::player_world::PlayerUpdateError),
    ClearGroups(io::Error),
    ResetEvent(io::Error),
    ResetCompleted(io::Error),
    Unload(String),
}
impl std::fmt::Display for LogicResetError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Player(error) => error.fmt(out),
            Self::ClearGroups(error) => write!(out, "Groups.clear: {error}"),
            Self::ResetEvent(error) => write!(out, "ResetEvent: {error}"),
            Self::ResetCompleted(error) => write!(out, "Reset completion: {error}"),
            Self::Unload(error) => write!(out, "Unloading world data: {error}"),
        }
    }
}
impl std::error::Error for LogicResetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Player(error) => Some(error),
            Self::ClearGroups(error) => Some(error),
            Self::ResetEvent(error) => Some(error),
            Self::ResetCompleted(error) => Some(error),
            Self::Unload(_) => None,
        }
    }
}

pub struct Logic {
    pub time: crate::arc::util::Time,
    pub perf: PerfCounters,
    pub world: World,
    pub state: GameState,
    pub combat: CombatWorld,
    pub units: UnitWorld,
    pub players: crate::entities::PlayerWorld,
    pub effects: crate::entities::effect::EffectSystem,
    pub pathfinder: WorldPathfinder,
    pub spawner: WaveSpawner,
    pub bases: std::rc::Rc<std::cell::RefCell<crate::ai::BaseRegistry>>,
    pub weather: WeatherWorld,
    pub fog: FogControl,
    pub physics: PhysicsProcess,
    pub events: Vec<LogicEvent>,
    pub script_mouse_world: Option<(f32, f32)>,
    pub logic_errors: Vec<(EntityId, crate::logic::LogicExecutionError)>,
    pub player_errors: Vec<crate::entities::player_world::PlayerUpdateError>,
    pub payload_errors: Vec<(
        EntityId,
        crate::world::blocks::payloads::PayloadRuntimeError,
    )>,
    pub network_client: bool,
    pub player_team: TeamId,
}

impl Logic {
    pub fn new(
        mut world: World,
        status_effects: Vec<StatusEffect>,
        unit_content_count: usize,
    ) -> Self {
        let mut state = GameState::default();
        world
            .block_indexer
            .bind_team_indices(state.teams.building_indices());
        let pathfinder = WorldPathfinder::new(&WorldPathAdapter {
            world: &world,
            rules: &state.rules,
            status_damage: &|id| status_effects[id as usize].damage,
            building_solid: &Building::check_solid,
        });
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            state.teams.unit_counts(),
            unit_content_count,
        );
        units.status_effects = status_effects;
        units.boss_status = StatusEffects::BOSS;
        let mut physics_random = crate::arc::math::Rand::new(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as i64,
        );
        let physics = PhysicsProcess::new(std::array::from_fn(|_| physics_random.next_long()));
        let players = crate::entities::PlayerWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
        );
        let effects = crate::entities::effect::EffectSystem::new(world.draw_entities.clone());
        Self {
            time: crate::arc::util::Time::default(),
            perf: PerfCounters::default(),
            world,
            state,
            combat: CombatWorld::default(),
            units,
            players,
            effects,
            pathfinder,
            spawner: WaveSpawner::new(),
            bases: Default::default(),
            weather: WeatherWorld::default(),
            fog: FogControl::default(),
            physics,
            events: Vec::new(),
            script_mouse_world: None,
            logic_errors: Vec::new(),
            player_errors: Vec::new(),
            payload_errors: Vec::new(),
            network_client: false,
            player_team: 1,
        }
    }

    pub(crate) fn queue_script_event(&mut self, event: LogicEvent) {
        self.events.append(&mut self.world.script_events);
        self.events.push(event);
    }

    pub fn clear_script_events(&mut self) {
        self.world.script_events.clear();
        self.events.clear();
    }

    /// Dispatch events while the originating state is still live. Nested entity
    /// updates enqueue on the same list until their Logic borrow is available.
    pub fn flush_script_events(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.events.append(&mut self.world.script_events);
        if services.script_runtime.is_none() {
            return Ok(());
        }
        self.with_script_host(services, |scripts, host| scripts.pump_events(host))
    }

    fn with_script_host(
        &mut self,
        services: &mut RuntimeServices<'_>,
        dispatch: impl FnOnce(
            &mut crate::modding::scripts::Scripts,
            &mut crate::modding::script_host::GameHost<'_>,
        ) -> Result<(), crate::modding::scripts::ScriptError>,
    ) -> io::Result<()> {
        let scripts = services.script_runtime.as_deref_mut().unwrap();
        let mut consumed = 0;
        let mut host = crate::modding::script_host::GameHost::new(
            self,
            services.registry,
            services.settings,
            services.script_bundle.unwrap(),
            Some(services.net),
            services.local_player_id,
            services.headless,
            scripts.event_hub(),
            &mut consumed,
        ).with_net_server(services.net_server);
        let result = dispatch(scripts, &mut host);
        self.events.drain(..consumed);
        result.map_err(io::Error::other)
    }

    pub fn fire_logic_trigger(
        &mut self,
        trigger: Trigger,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        self.queue_script_event(LogicEvent::Trigger(trigger));
        self.flush_script_events(services)?;
        self.with_frame(services, |world, units, _, frame| {
            frame.fire_trigger(world, units, trigger)
        })
    }

    pub fn set_state(
        &mut self,
        state: State,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        let previous = self.state.get_state();
        if previous == state {
            return Ok(());
        }
        self.queue_script_event(LogicEvent::StateChanged(StateChangeEvent {
            from: previous,
            to: state,
        }));
        self.flush_script_events(services)?;
        self.with_frame(services, |world, units, _, frame| {
            frame.set_state(world, units, state)
        })
    }

    /// Called after the save/map loader has populated World and GameState.
    pub fn on_world_load(&mut self) {
        self.world.default_team = self.state.rules.default_team;
        self.world
            .set_building_updates_enabled(!self.state.is_editor());
        let spawn_overlay = self.world.block_ref(crate::content::Blocks::SPAWN);
        self.spawner.reset(&self.world, &spawn_overlay);
        for unit in self.units.units.values_mut() {
            unit.physics.has_physics_ref = false;
        }
        let mut context = UnitPhysicsContext {
            units: &mut self.units,
            world: &mut self.world,
            detached: None,
            network_client: self.network_client,
        };
        self.physics.init(&context);
        context.register_added_units(&mut self.physics);
        self.units.ai.avoidance.init(self.world.width(), self.world.height());
        self.pathfinder.world_loaded(&WorldPathAdapter {
            world: &self.world,
            rules: &self.state.rules,
            status_damage: &|id| self.units.status_effects[id as usize].damage,
            building_solid: &Building::check_solid,
        });
        self.preload_wave_paths();
    }

    pub fn play(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.play_with(services, |_, _| Ok(()))
    }

    /// The dedicated server applies its live custom rules at its PlayEvent
    /// listener, after Logic resets the weather but before starting inventory.
    pub fn play_with(
        &mut self,
        services: &mut RuntimeServices<'_>,
        play_event: impl FnOnce(&mut Self, &mut RuntimeServices<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        self.set_state(State::Playing, services)?;
        let initial = if self.state.rules.initial_wave_spacing <= 0.0 {
            self.state.rules.wave_spacing * 2.0
        } else {
            self.state.rules.initial_wave_spacing
        };
        let multiplier = if self.state.is_campaign() {
            services.planets[self.state.get_planet() as usize]
                .campaign_rules
                .difficulty
                .wave_time_multiplier()
        } else {
            1.0
        };
        self.state.wavetime = initial * multiplier;
        self.state.stats = GameStats::default();
        self.queue_script_event(LogicEvent::Play);
        self.flush_script_events(services)?;
        {
            let mut frame = UnitFrameContext {
                state: &mut self.state,
                paths: &mut self.pathfinder,
                fog: &mut self.fog,
                players: &mut self.players,
                effects: &mut self.effects,
                spawner: &mut self.spawner,
                unit_physics: &mut self.physics,
                services,
            };
            frame.fire_event(
                &mut self.world,
                &mut self.units,
                &mut crate::game::event_type::PlayEvent,
                None,
                None,
            )?;
        }
        play_event(self, services)?;
        services.net_server.fire_java_event(services.net, self, "PlayEvent")?;

        let add_starting = if self.state.is_campaign() {
            let key = self.state.rules.sector.unwrap();
            let planet = &services.planets[key.planet as usize];
            !planet.allow_launch_loadout
                || planet.sectors[key.id as usize]
                    .preset
                    .is_some_and(|id| services.presets[id as usize].add_starting_items)
        } else {
            true
        };
        if add_starting {
            for team in self.state.teams.get_active(&self.state.rules).to_vec() {
                if let Some(reference) = self.state.teams.cores(team).first() {
                    let capacity =
                        crate::world::blocks::storage::core_lifecycle::core_state_in_world(
                            &self.world,
                            &self.units,
                            reference,
                        )
                        .storage_capacity;
                    let building =
                        self.world
                            .resolve_building_ref_mut(&mut self.units, reference, None);
                    let items = building.items.as_mut().unwrap();
                    items.clear();
                    for stack in &self.state.rules.loadout {
                        items.add(
                            stack.item,
                            stack.amount.min(capacity - items.get(stack.item)),
                        );
                    }
                }
            }
        }
        for team in self.state.teams.get_active(&self.state.rules).to_vec() {
            for reference in self.state.teams.cores(team).to_vec() {
                let core = self
                    .world
                    .resolve_building_ref_mut(&mut self.units, &reference, None);
                core.heal(core.max_health);
            }
        }
        Ok(())
    }

    pub fn clear_groups(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        use crate::entities::{
            all_group::AllEntity, draw_group::DrawEntity, sync_group::SyncEntity,
        };
        let all = self.world.all_entities.clone();
        all.try_clear(|entity| {
            match entity {
                AllEntity::Weather(handle) => self.weather.remove_ref(&mut self.world, &handle, services),
                AllEntity::Puddle(handle) => Puddles::remove_ref(&mut self.world, &handle, services),
                AllEntity::Fire(handle) => {
                    let mut frame = UnitFrameContext {
                        state: &mut self.state,
                        paths: &mut self.pathfinder,
                        fog: &mut self.fog,
                        players: &mut self.players,
                        effects: &mut self.effects,
                        spawner: &mut self.spawner,
                        unit_physics: &mut self.physics,
                        services,
                    };
                    Fires::remove_ref(&mut self.world, &handle, &mut frame);
                }
                AllEntity::Decal(handle) => {
                    crate::entities::decals::Decals::remove_ref(&mut self.world, &handle)
                }
                AllEntity::LaunchCore(core) => core.remove(&self.world),
                AllEntity::LaunchPayload(handle) => {
                    let mut frame = UnitFrameContext {
                        state: &mut self.state,
                        paths: &mut self.pathfinder,
                        fog: &mut self.fog,
                        players: &mut self.players,
                        effects: &mut self.effects,
                        spawner: &mut self.spawner,
                        unit_physics: &mut self.physics,
                        services,
                    };
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    self.world.remove_launch_payload(
                        &handle,
                        &mut self.combat,
                        &mut access,
                        &mut frame,
                    )?;
                }
                AllEntity::WorldLabel(handle) => {
                    let mut context = crate::net::world_label_context::NetworkWorldLabelContext {
                        net: &mut *services.net,
                        client: services.net_client.as_deref_mut(),
                    };
                    crate::entities::world_labels::WorldLabels::remove(
                        &mut self.world,
                        &handle,
                        &mut context,
                    );
                }
            }
            Ok::<(), io::Error>(())
        })?;
        self.effects.clear(&self.world.entity_free_queue);
        self.players
            .clear(&mut self.world, &mut self.units, &self.state.rules)
            .map_err(io::Error::other)?;
        self.combat.clear(&mut self.world);
        let units = self.units.unit_group.clone();
        units.clear(|reference| {
            self.units
                .remove_ref(&mut self.world, &mut self.combat, &reference, None);
        });
        // Groups.build.clear visits its members in group order. Unlike
        // World.clearBuildings, it does not walk proxies or unadded editor tiles.
        for id in self.world.building_group.copy() {
            self.world.remove_building(id);
        }
        let sync = self.world.sync_entities.clone();
        sync.try_clear(|entity| {
            match entity {
                SyncEntity::Unit(reference) => {
                    self.units
                        .remove_ref(&mut self.world, &mut self.combat, &reference, None)
                }
                SyncEntity::Player(handle) => self
                    .players
                    .remove_handle(&handle, &mut self.world, &mut self.units, &self.state.rules)
                    .map_err(io::Error::other)?,
                SyncEntity::Fire(handle) => {
                    let mut frame = UnitFrameContext {
                        state: &mut self.state,
                        paths: &mut self.pathfinder,
                        fog: &mut self.fog,
                        players: &mut self.players,
                        effects: &mut self.effects,
                        spawner: &mut self.spawner,
                        unit_physics: &mut self.physics,
                        services,
                    };
                    Fires::remove_ref(&mut self.world, &handle, &mut frame);
                }
                SyncEntity::Puddle(handle) => Puddles::remove_ref(&mut self.world, &handle, services),
                SyncEntity::Weather(handle) => self.weather.remove_ref(&mut self.world, &handle, services),
                SyncEntity::WorldLabel(handle) => {
                    let mut context = crate::net::world_label_context::NetworkWorldLabelContext {
                        net: &mut *services.net,
                        client: services.net_client.as_deref_mut(),
                    };
                    crate::entities::world_labels::WorldLabels::remove(
                        &mut self.world,
                        &handle,
                        &mut context,
                    );
                }
            }
            Ok::<(), io::Error>(())
        })?;
        let draw = self.world.draw_entities.clone();
        draw.try_clear(|entity| {
            match entity {
                DrawEntity::Unit(reference) => {
                    self.units
                        .remove_ref(&mut self.world, &mut self.combat, &reference, None)
                }
                DrawEntity::Bullet(reference) => self
                    .combat
                    .clear_captured_bullet(&mut self.world, &reference),
                DrawEntity::Effect(reference) => self
                    .effects
                    .remove_ref(&reference, &self.world.entity_free_queue),
                DrawEntity::Player(reference) => self
                    .players
                    .remove_handle(
                        &reference,
                        &mut self.world,
                        &mut self.units,
                        &self.state.rules,
                    )
                    .map_err(io::Error::other)?,
                DrawEntity::Fire(reference) => {
                    let mut frame = UnitFrameContext {
                        state: &mut self.state,
                        paths: &mut self.pathfinder,
                        fog: &mut self.fog,
                        players: &mut self.players,
                        effects: &mut self.effects,
                        spawner: &mut self.spawner,
                        unit_physics: &mut self.physics,
                        services,
                    };
                    Fires::remove_ref(&mut self.world, &reference, &mut frame);
                }
                DrawEntity::Puddle(reference) => {
                    Puddles::remove_ref(&mut self.world, &reference, services)
                }
                DrawEntity::Decal(reference) => {
                    crate::entities::decals::Decals::remove_ref(&mut self.world, &reference)
                }
                DrawEntity::LaunchCore(core) => core.remove(&self.world),
                DrawEntity::LaunchPayload(reference) => {
                    let mut frame = UnitFrameContext {
                        state: &mut self.state,
                        paths: &mut self.pathfinder,
                        fog: &mut self.fog,
                        players: &mut self.players,
                        effects: &mut self.effects,
                        spawner: &mut self.spawner,
                        unit_physics: &mut self.physics,
                        services,
                    };
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    self.world.remove_launch_payload(
                        &reference,
                        &mut self.combat,
                        &mut access,
                        &mut frame,
                    )?;
                }
                DrawEntity::WorldLabel(reference) => {
                    let mut context = crate::net::world_label_context::NetworkWorldLabelContext {
                        net: &mut *services.net,
                        client: services.net_client.as_deref_mut(),
                    };
                    crate::entities::world_labels::WorldLabels::remove(
                        &mut self.world,
                        &reference,
                        &mut context,
                    );
                }
                DrawEntity::Weather(reference) => {
                    self.weather.remove_ref(&mut self.world, &reference, services)
                }
            }
            Ok::<(), io::Error>(())
        })?;
        self.world.puddles.clear_sync_mapping();
        self.world.clear_power_graph_group();
        Ok(())
    }

    pub fn reset_with_unload(
        &mut self,
        clear_groups: impl FnOnce(&mut Self) -> io::Result<()>,
        reset_event: impl FnOnce(&mut Self) -> io::Result<()>,
        unload: impl FnOnce(&mut Self) -> Result<(), String>,
        reset_completed: impl FnOnce(&mut Self, StateChangeEvent) -> io::Result<()>,
    ) -> Result<(), LogicResetError> {
        clear_groups(self).map_err(LogicResetError::ClearGroups)?;
        self.world.timers.clear();
        self.physics.reset();
        let mut avoidance = std::mem::take(&mut self.units.ai.avoidance);
        avoidance.reset();
        let queued_commands = std::mem::take(&mut self.units.ai.queued_commands);
        self.units.ai = Default::default();
        self.units.ai.avoidance = avoidance;
        self.units.ai.queued_commands = queued_commands;
        self.units.unit_index = Default::default();
        self.queue_script_event(LogicEvent::Reset);
        self.world.processors.unit_timeouts.clear();
        self.world.processors.displays.clear();
        self.fog.stop();
        reset_event(self).map_err(LogicResetError::ResetEvent)?;
        self.world.resize(0, 0);
        self.world.events.clear();
        self.world.pending_ambient.clear();
        self.spawner = WaveSpawner::new();
        unload(self).map_err(LogicResetError::Unload)?;
        let previous = self.state.get_state();
        self.state = GameState::default();
        self.bind_team_building_indices();
        let event = StateChangeEvent {
            from: previous,
            to: State::Menu,
        };
        self.queue_script_event(LogicEvent::StateChanged(event));
        reset_completed(self, event).map_err(LogicResetError::ResetCompleted)?;
        self.pathfinder.world_loaded(&WorldPathAdapter {
            world: &self.world,
            rules: &self.state.rules,
            status_damage: &|id| self.units.status_effects[id as usize].damage,
            building_solid: &Building::check_solid,
        });
        Ok(())
    }

    pub fn is_waiting_wave(&self) -> bool {
        (self.state.rules.wait_enemies
            || (self.state.wave >= self.state.rules.win_wave && self.state.rules.win_wave > 0))
            && self.state.enemies > 0
    }

    fn finish_wave(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        Self::advance_wave(&mut self.state, services);
        self.fire_wave_event(services)
    }

    fn advance_wave(state: &mut GameState, services: &RuntimeServices<'_>) {
        state.wave = state.wave.wrapping_add(1);
        let multiplier = if state.is_campaign() {
            services.planets[state.get_planet() as usize]
                .campaign_rules
                .difficulty
                .wave_time_multiplier()
        } else {
            1.0
        };
        state.wavetime = state.rules.wave_spacing * multiplier;
    }

    /// The same Logic.runWave completion is used by a natural SpawnWaveI.
    pub(crate) fn finish_wave_parts(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        Self::advance_wave(frame.state, frame.services);
        frame.spawner.events.push(WaveSpawnEvent::Wave);
        frame.fire_combat_event(
            world,
            units,
            combat,
            &mut crate::game::event_type::WaveEvent,
            None,
            None,
            None,
        )
    }

    pub fn run_wave_with(
        &mut self,
        host: &mut impl WaveSpawnHost,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        self.spawner
            .spawn_enemies(&mut self.world, &mut self.state, host)?;
        self.finish_wave(services)
    }

    pub fn run_wave(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.units.rules = self.state.rules.clone();
        let mut host = UnitWaveSpawnHost::new(
            &mut self.units,
            &self.state.rules,
            WaveFrame {
                combat: &mut self.combat,
                paths: &mut self.pathfinder,
                fog: &mut self.fog,
                players: &mut self.players,
                effects: &mut self.effects,
                unit_physics: &mut self.physics,
                services,
            },
        );
        self.spawner
            .spawn_enemies(&mut self.world, &mut self.state, &mut host)?;
        self.finish_wave(services)
    }

    pub fn fire_wave_event(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.dispatch_wave_events(services)?;
        self.queue_script_event(LogicEvent::Wave);
        self.flush_script_events(services)?;
        self.with_frame(services, |world, units, combat, frame| {
            frame.fire_combat_event(
                world,
                units,
                combat,
                &mut crate::game::event_type::WaveEvent,
                None,
                None,
                None,
            )
        })?;
        services.net_server.fire_java_event(services.net, self, "WaveEvent")
    }

    pub fn skip_wave(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.run_wave(services)
    }

    fn dispatch_wave_events(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        for event in std::mem::take(&mut self.spawner.events) {
            match event {
                WaveSpawnEvent::UnitSpawn { unit } => {
                    self.queue_script_event(LogicEvent::UnitSpawn { unit });
                }
                WaveSpawnEvent::Wave => {
                    // SpawnWaveI fired the native event while the processor
                    // owned its frame. Dispatch plugin callbacks once it returns.
                    self.queue_script_event(LogicEvent::Wave);
                    self.flush_script_events(services)?;
                    services.net_server.fire_java_event(services.net, self, "WaveEvent")?;
                }
                WaveSpawnEvent::ExclusionDeath { .. } => {
                    self.queue_script_event(LogicEvent::Trigger(Trigger::ExclusionDeath));
                }
            }
        }
        self.flush_script_events(services)
    }

    /// One complete update for callers without a surrounding application loop.
    pub fn update(
        &mut self,
        delta_seconds: f32,
        services: &mut RuntimeServices<'_>,
        sector_save: Option<&mut SectorSave<'_>>,
    ) -> io::Result<()> {
        self.begin_frame(delta_seconds, services.headless, services.net.client());
        self.begin_update(services)?;
        self.update_simulation(delta_seconds, services, sector_save)?;
        self.end_frame();
        Ok(())
    }

    /// Arc publishes Time.delta before application listeners. ClientLauncher
    /// and ServerLauncher then call AsyncCore.begin before module updates.
    pub fn begin_frame(&mut self, delta_seconds: f32, headless: bool, network_client: bool) {
        self.network_client = network_client;
        self.units.network_client = network_client;
        self.units.headless = headless;
        let raw_delta = delta_seconds * 60.0;
        let delta = if headless {
            crate::arc::math::Mathf::min(raw_delta, 4.0)
        } else if raw_delta.is_nan() || raw_delta.is_infinite() {
            1.0
        } else {
            crate::arc::math::Mathf::clamp_range(raw_delta, 0.0001, 4.0)
        };
        self.time.update_global(delta_seconds, delta);
        self.units.last_delta = self.time.delta;
        self.world.time = self.time.time;
        // Both launchers begin AsyncCore before calling Logic.update. Update
        // listeners must observe last frame's completed collision displacement.
        if self.state.is_playing() {
            let mut context = UnitPhysicsContext {
                units: &mut self.units,
                world: &mut self.world,
                detached: None,
                network_client: self.network_client,
            };
            self.physics.begin(&mut context, &mut self.perf);
            let mut runtime = std::mem::take(&mut self.units.ai);
            runtime.begin_avoidance(&self.world, &self.units, &self.state);
            self.units.ai = runtime;
        }
    }

    /// AsyncCore.end runs after all listeners, including the network modules.
    pub fn end_frame(&mut self) {
        if self.state.is_playing() {
            self.units.ai.end_avoidance();
        }
    }

    /// The server's autosave and auto-pause listener runs at Trigger.update,
    /// before Universe.updateGlobal and the pause check in update_simulation.
    pub fn begin_update(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        crate::game::map_objectives::collect_map_objectives();
        self.network_client = services.net.client();
        if let Some(player) = services.local_player_id {
            self.player_team = self.players.player(player).team;
        }
        if !services.headless {
            for item in &mut self.world.items {
                item.update_icon(self.time.global_time);
            }
        }
        self.perf.end(PerfCounter::Frame);
        self.perf.begin(PerfCounter::Frame);
        self.perf.begin(PerfCounter::StateUpdate);
        self.fire_logic_trigger(Trigger::Update, services)
    }

    pub fn update_simulation(
        &mut self,
        delta_seconds: f32,
        services: &mut RuntimeServices<'_>,
        sector_save: Option<&mut SectorSave<'_>>,
    ) -> io::Result<()> {
        let delta = self.time.delta;
        services
            .universe
            .update_global(services.planets, self.network_client);
        if services.settings.modified() && !self.state.is_playing() {
            services.net_server.admins.force_save(services.settings)?;
            services.settings.force_save()?;
        }
        let run_state_check = !self.network_client
            && !self.world.is_invalid_map()
            && !self.state.is_editor()
            && self.state.rules.can_game_over;
        if !self.state.is_game() {
            self.perf.end_excluding(PerfCounter::StateUpdate, PerfCounter::EntityUpdate);
            return Ok(());
        }
        if !self.network_client {
            self.state.enemies = self.units.enemy_count(self.state.rules.wave_team) as i32;
        }
        if !self.state.is_paused() {
            self.fire_logic_trigger(Trigger::BeforeGameUpdate, services)?;
            // These are the original Logic.update and ClientLauncher delta-provider branches.
            self.state.tick += if delta_seconds.is_nan() || delta_seconds.is_infinite() {
                0.0
            } else {
                (delta_seconds * 60.0) as f64
            };
            self.state.update_id = self.state.update_id.wrapping_add(1);
            self.refresh_team_stats();
            self.check_previews();
            if self.state.rules.fog {
                self.fog.update_world(
                    &mut self.world,
                    &mut self.units,
                    &self.combat,
                    &self.state,
                    now_millis() as i64,
                    &self.players,
                    services,
                );
            }
            if let Some(sector) = self.state.rules.sector {
                crate::game::SectorInfo::update_sector_stats(
                    sector,
                    services.planets,
                    &self.state,
                    self.time.time,
                    self.network_client,
                    self.world.items.len(),
                );
            }
            if self.state.is_campaign() {
                super::campaign_runtime::update(self, services, delta)?;
            }
            self.time.update();
            self.world.time = self.time.time;
            self.combat.set_environment_state(&self.state, delta);
            self.units.rules = self.state.rules.clone();
            self.run_time_tasks(delta, services)?;
            // Logic.java samples once after Time.update. Objectives and
            // processors must see the same wave time, before the countdown.
            self.world.processors.update_globals(
                self.world.width(),
                self.world.height(),
                &self.state,
                &self.players,
                services,
            );
            self.dispatch_environment_triggers(services)?;
            self.sync_runtime_rules();
            if !self.network_client && !self.state.is_editor() {
                self.update_weather(delta, services.net)?;
                self.update_team_ai(delta, services)?;
            }

            if !self.state.is_editor() {
                let mut frame = UnitFrameContext {
                    state: &mut self.state,
                    paths: &mut self.pathfinder,
                    fog: &mut self.fog,
                    players: &mut self.players,
                    effects: &mut self.effects,
                    spawner: &mut self.spawner,
                    unit_physics: &mut self.physics,
                    services,
                };
                let events = crate::game::objective_runtime::update_map_objectives(
                    &mut self.world,
                    &mut self.units,
                    &mut self.combat,
                    &mut self.weather,
                    &mut frame,
                    delta,
                )?;
                for event in events {
                    if let Some(error) = event.script_error {
                        crate::arc::util::log::error!("[ObjectiveScript] {error}");
                    }
                }
            }

            if self.state.rules.waves
                && self.state.rules.wave_timer
                && !self.state.game_over
                && !self.is_waiting_wave()
            {
                self.state.wavetime = (self.state.wavetime - delta).max(0.0);
            }
            if !self.network_client && self.state.wavetime <= 0.0 && self.state.rules.waves {
                self.run_wave(services)?;
            }
            self.state.env_attrs.clear();
            self.state.env_attrs.add(&self.state.rules.attributes);
            self.weather
                .add_environment_attributes(&mut self.state.env_attrs);
            self.combat.set_environment_state(&self.state, delta);
            self.units.network_client = self.network_client;
            self.units.environment_heat = self
                .state
                .env_attrs
                .get(crate::world::meta::Attribute::HEAT);

            self.perf.begin(PerfCounter::EntityUpdate);
            self.perf.begin(PerfCounter::EntityMisc);
            self.update_pooling();
            self.combat.update_physics(self.world.get_quad_bounds());
            self.units.update_physics(self.world.get_quad_bounds());
            {
                let mut frame = UnitFrameContext {
                    state: &mut self.state,
                    paths: &mut self.pathfinder,
                    fog: &mut self.fog,
                    players: &mut self.players,
                    effects: &mut self.effects,
                    spawner: &mut self.spawner,
                    unit_physics: &mut self.physics,
                    services,
                };
                crate::entities::PlayerWorld::update(
                    &mut self.world,
                    &mut self.units,
                    &mut self.combat,
                    &mut frame,
                    delta,
                )?;
            }
            self.effects.update(
                delta,
                &self.world,
                &self.units,
                |id| effect_parent(&self.world, &self.units, &self.combat, id),
                &self.world.entity_free_queue,
            );
            if !self.state.is_editor() {
                self.update_all_entities(delta, services)?;
            }

            self.perf.end(PerfCounter::EntityMisc);
            self.perf.begin(PerfCounter::UnitUpdate);
            self.refresh_pathfinder();
            self.update_units(delta, services)?;
            self.dispatch_environment_triggers(services)?;
            self.perf.end(PerfCounter::UnitUpdate);

            self.perf.begin(PerfCounter::PowerUpdate);
            if !self.state.is_editor() {
                self.update_power_graphs(delta);
            }
            self.perf.end(PerfCounter::PowerUpdate);
            self.perf.begin(PerfCounter::BuildingUpdate);
            if !self.state.is_editor() {
                self.update_buildings(delta, services)?;
            }
            self.perf.end(PerfCounter::BuildingUpdate);
            self.perf.begin(PerfCounter::BulletUpdate);
            if !self.state.is_editor() {
                let mut frame = UnitFrameContext {
                    state: &mut self.state,
                    paths: &mut self.pathfinder,
                    fog: &mut self.fog,
                    players: &mut self.players,
                    effects: &mut self.effects,
                    spawner: &mut self.spawner,
                    unit_physics: &mut self.physics,
                    services,
                };
                self.combat.update_with_units(
                    &mut self.world,
                    &mut self.units,
                    &mut frame,
                    delta,
                )?;
                self.dispatch_environment_triggers(services)?;
            }
            self.perf.end(PerfCounter::BulletUpdate);
            self.perf.end(PerfCounter::EntityUpdate);
            self.refresh_path_targets();
            self.fire_logic_trigger(Trigger::AfterGameUpdate, services)?;
        }
        if run_state_check {
            self.check_game_state(services, sector_save)?;
        }
        self.perf.end_excluding(PerfCounter::StateUpdate, PerfCounter::EntityUpdate);
        self.collect_retired();
        Ok(())
    }

    /// Run at a completed frame or editor load boundary, after all borrowed
    /// bodies have returned to their owners. Live identity handles remain roots.
    pub fn collect_retired(&mut self) {
        crate::world::retained_objects::collect(&mut self.world, &mut self.units);
    }

    fn sync_runtime_rules(&mut self) {
        self.world.default_team = self.state.rules.default_team;
        self.world.logistics.editor = self.state.rules.editor;
        self.world.logistics.allow_core_unloaders = self.state.rules.allow_core_unloaders;
        self.world.logistics.cheating_teams = (0..=255u8)
            .filter(|&team| self.state.rules.teams.get(team).cheat)
            .collect();
    }

    /// Control.update advances the same Time.run queue in the client menu,
    /// after sound.update. Logic.update only advances it during a game.
    pub fn update_menu_time(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.time.update();
        self.world.time = self.time.time;
        self.run_time_tasks(self.time.delta, services)
    }

    fn run_time_tasks(&mut self, delta: f32, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        use crate::entities::simulation_timers::SimulationTask;
        let queue = self.world.timers.clone();
        queue.begin_update(delta);
        while let Some(task) = queue.next_due() {
            let mut frame = UnitFrameContext {
                state: &mut self.state,
                paths: &mut self.pathfinder,
                fog: &mut self.fog,
                players: &mut self.players,
                effects: &mut self.effects,
                spawner: &mut self.spawner,
                unit_physics: &mut self.physics,
                services,
            };
            match task {
                SimulationTask::Post(task) => self.world.app_tasks.post(task),
                SimulationTask::ControlLanding(task) => task.run(
                    &mut self.world,
                    &mut self.units,
                    &mut self.combat,
                    &mut frame,
                )?,
                SimulationTask::Combat(task) => {
                    self.combat
                        .run_task(&mut self.world, &mut self.units, &mut frame, task)?;
                }
                SimulationTask::Wave(task) => frame.spawner.execute_task(task),
                SimulationTask::WaveVisual(task) => task.execute(&self.world, &mut frame),
                SimulationTask::PathfinderExpire(task) => task.run(&mut self.units.ai.control_pathfinder),
                SimulationTask::WaveMusic(task) => task.run(&self.world, &self.units, &mut frame),
                SimulationTask::ShockwaveDust(task) => task.run(&mut self.world, &mut frame),
                SimulationTask::UnitSpirit(task) => {
                    task.run(&mut self.world, &self.units, &self.combat, &mut frame)
                }
                SimulationTask::MassDriverRelease(task) => {
                    task.run(&mut self.world, &mut self.units)
                }
                SimulationTask::CoreLanding(task) => {
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    crate::world::blocks::storage::core_lifecycle::run_core_landing(
                        &mut self.world,
                        &mut self.combat,
                        &mut access,
                        &mut frame,
                        task,
                    );
                }
                SimulationTask::CoreCapture(task) => {
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    crate::world::blocks::storage::core_lifecycle::run_core_capture(
                        &mut self.world,
                        &mut self.combat,
                        &mut access,
                        &mut frame,
                        task,
                    )?;
                }
                SimulationTask::AcceleratorCharge(task) => {
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    crate::world::blocks::campaign::accelerator_runtime::run_charge(
                        &mut self.world,
                        &mut self.combat,
                        &mut access,
                        &mut frame,
                        task,
                    )?;
                }
                SimulationTask::AcceleratorDust(task) => {
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    crate::world::blocks::campaign::accelerator_runtime::run_dust(
                        &mut self.world,
                        &mut access,
                        &mut frame,
                        task,
                    );
                }
                SimulationTask::PowerGeneratorIgnition(task) => {
                    task.run(&mut self.world, &mut self.units, &mut frame)?;
                }
                SimulationTask::Effect(spawn) => {
                    let data = spawn.data.clone();
                    frame.effects.add_delayed(spawn, |id| {
                        effect_parent_with_data(
                            &self.world,
                            &self.units,
                            &self.combat,
                            id,
                            data.as_ref(),
                        )
                    });
                }
                SimulationTask::EffectSound(sound) => frame.effects.play_delayed_sound(sound),
                SimulationTask::BuildingSplash(task) => {
                    let context = PuddleContext::from_state(
                        frame.state,
                        delta,
                        frame.services.net.client(),
                        frame.services.headless,
                    );
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    crate::world::blocks::defense::block_unit_world::run_building_splash(
                        &mut self.world,
                        &mut self.combat,
                        &mut access,
                        &mut frame,
                        task,
                        context,
                    )?;
                }
                SimulationTask::TeamCleanup(task) => {
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    crate::game::team_cleanup::run_task(
                        &mut self.world,
                        &mut self.combat,
                        &mut access,
                        &mut frame,
                        task,
                    )?;
                }
                SimulationTask::Weapon(task) => crate::type_::weapon::run_weapon_shot(
                    &mut self.world,
                    &mut self.units,
                    &mut self.combat,
                    task,
                    &mut frame,
                )?,
                SimulationTask::Turret(task) => {
                    crate::world::blocks::defense::turrets::runtime::run_turret_shot(
                        &mut self.world,
                        &mut self.units,
                        &mut self.combat,
                        task,
                        &mut frame,
                    )?
                }
                SimulationTask::Mining(task) => crate::entities::comp::miner_comp::run_task(
                    &mut self.world,
                    &mut self.units,
                    &mut frame,
                    task,
                ),
            }
            queue.finish_task();
        }
        queue.finish_update();
        Ok(())
    }

    /// Arc backends call this at their application TaskQueue phase: SDL after
    /// listener updates and before swap, headless before listener updates.
    pub fn run_app_tasks(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        let queue = self.world.app_tasks.clone();
        queue.try_run(|task| self.run_app_task(task, services))
    }

    /// Executes one task at its original application queue position. The native
    /// owner applies any UI work posted by that runnable before the next task.
    pub fn run_app_task(
        &mut self,
        task: crate::entities::application_tasks::ApplicationTask,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        use crate::entities::application_tasks::ApplicationTask;
        match task {
            ApplicationTask::Runnable(runnable) => runnable(),
            ApplicationTask::Script(id) => {
                self.with_script_host(services, |scripts, host| {
                    scripts.dispatch_posted_runnable(host, id)?;
                    scripts.pump_events(host)
                })?;
            }
            ApplicationTask::PathDebug(task) => {
                self.with_frame(services, |world, units, _, frame| {
                    task.run(world, units, frame);
                    Ok(())
                })?;
            }
            ApplicationTask::VoteTimeout(vote) => {
                services.net_server.vote_timeout(services.net, self, &vote)?;
            }
            ApplicationTask::FinishLaunch {
                remaining_posts,
                path,
                version,
            } => {
                if remaining_posts > 1 {
                    self.world.app_tasks.post(
                        ApplicationTask::FinishLaunch {
                            remaining_posts: remaining_posts - 1,
                            path,
                            version,
                        },
                    );
                } else {
                    crate::entities::application_tasks::finish_launch(
                        services.settings,
                        &path,
                        &version,
                    )?;
                }
            }
            ApplicationTask::SetState(state) => {
                self.set_state(state, services)?
            }
            ApplicationTask::PayloadUnitId(task) => {
                self.units.run_payload_unit_id_task(&mut self.world, task);
            }
            ApplicationTask::UnitDestroy(reference) => {
                self.with_frame(services, |world, units, combat, frame| {
                    crate::net::call::unit_destroy_parts(
                        world, units, combat, frame, reference.id(), None,
                    )
                })?;
            }
            ApplicationTask::CoreDestroyed(core) => {
                self.with_frame(services, |world, units, combat, frame| {
                    crate::game::team_cleanup::run_core_destroyed(
                        world,
                        combat,
                        &mut crate::entities::UnitCombatAccess::new(units),
                        frame,
                        &core,
                    )
                })?;
            }
            ApplicationTask::CoreChanged(core) => {
                if self.state.rules.cleanup_dead_teams && self.state.rules.pvp {
                    let core = self.world.resolve_building_ref(&self.units, &core, None);
                    let team = core.team;
                    if !core.added
                        && team != crate::game::team::DERELICT
                        && self.state.teams.cores(team).is_empty()
                    {
                        self.with_frame(services, |world, units, combat, frame| {
                            crate::game::team_cleanup::destroy_to_derelict(
                                world,
                                combat,
                                &mut crate::entities::UnitCombatAccess::new(units),
                                frame,
                                team,
                            )
                        })?;
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn with_frame<T>(
        &mut self,
        services: &mut RuntimeServices<'_>,
        run: impl FnOnce(
            &mut World,
            &mut UnitWorld,
            &mut CombatWorld,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        self.with_weather_frame(services, |world, units, combat, _, frame| {
            run(world, units, combat, frame)
        })
    }

    pub(crate) fn with_weather_frame<T>(
        &mut self,
        services: &mut RuntimeServices<'_>,
        run: impl FnOnce(
            &mut World,
            &mut UnitWorld,
            &mut CombatWorld,
            &WeatherWorld,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut frame = UnitFrameContext {
            state: &mut self.state,
            paths: &mut self.pathfinder,
            fog: &mut self.fog,
            players: &mut self.players,
            effects: &mut self.effects,
            spawner: &mut self.spawner,
            unit_physics: &mut self.physics,
            services,
        };
        run(&mut self.world, &mut self.units, &mut self.combat, &self.weather, &mut frame)
    }

    fn update_pooling(&mut self) {
        use crate::entities::entity_pool::EntityPoolTask;
        let queue = self.world.entity_free_queue.clone();
        queue.begin_update();
        while let Some(task) = queue.next() {
            match task {
                EntityPoolTask::Bullet(handle) => self.combat.free_bullet(handle),
                EntityPoolTask::Fire(handle) => Fires::free_fire(&mut self.world, handle),
                EntityPoolTask::Puddle(handle) => Puddles::free_puddle(&mut self.world, handle),
                EntityPoolTask::Weather(handle) => self.weather.free_weather(handle),
                EntityPoolTask::Effect(handle) => self.effects.free_effect(handle),
                EntityPoolTask::Decal(handle) => {
                    crate::entities::decals::Decals::free_decal(&mut self.world, handle);
                }
            }
        }
        queue.finish_update();
        self.world.fires.collect_unreferenced();
        self.world.puddles.collect_unreferenced();
        self.weather.collect_unreferenced();
    }

    pub fn build_visibility(&self) -> crate::world::meta::VisibilityContext {
        build_visibility_for(
            &self.world,
            &self.state,
            self.world.legacy_launch_pads(&self.state.rules),
        )
    }

    pub fn advanced_launch_pad_unlocked(&self) -> bool {
        advanced_launch_pad_unlocked_for(&self.world, &self.state, self.network_client)
    }

    fn update_units(&mut self, delta: f32, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        let mut runtime = std::mem::take(&mut self.units.ai);
        runtime.prepare_frame(&self.world, &self.units, &self.state, &self.pathfinder);
        self.units.ai = runtime;
        let mut frame = UnitFrameContext {
            state: &mut self.state,
            paths: &mut self.pathfinder,
            fog: &mut self.fog,
            players: &mut self.players,
            effects: &mut self.effects,
            spawner: &mut self.spawner,
            unit_physics: &mut self.physics,
            services,
        };
        std::mem::swap(&mut self.weather, &mut self.world.processors.payload_weather);
        let result = self.units.update_with_hooks(
            &mut self.world,
            &mut self.combat,
            &mut frame,
            delta,
            |unit, units, world, combat, frame, delta| {
                let definition = units.unit_type_ref(unit.type_id);
                unit.update_build_logic(
                    &definition,
                    world,
                    units,
                    combat,
                    frame,
                    delta,
                    frame.services.headless,
                    frame.services.net.client(),
                )
            },
            |unit, units, world, combat, frame, delta| {
                if !frame.services.net.client() {
                    crate::ai::types::AiRuntime::update_one(
                        unit, units, world, combat, frame, delta,
                    )
                } else {
                    Ok(crate::ai::types::AiUpdate::Active)
                }
            },
        );
        std::mem::swap(&mut self.weather, &mut self.world.processors.payload_weather);
        result?;
        Ok(())
    }

    fn update_weather(&mut self, delta: f32, net: &mut crate::net::Net) -> io::Result<()> {
        self.state
            .rules
            .weather
            .retain(|entry| entry.weather.is_some());
        for entry in &mut self.state.rules.weather {
            entry.cooldown -= delta;
            let weather = entry.weather.unwrap();
            if (entry.cooldown < 0.0 || entry.always) && !self.weather.is_active(weather) {
                let duration = if entry.always {
                    f32::INFINITY
                } else {
                    self.world
                        .rng
                        .random(entry.min_duration, entry.max_duration)
                };
                entry.cooldown = duration
                    + self
                        .world
                        .rng
                        .random(entry.min_frequency, entry.max_frequency);
                let mut wind = crate::arc::math::Vec2::ZERO;
                wind.set_to_random_direction(&mut self.world.rng);
                crate::net::call::create_weather(
                    net,
                    weather,
                    entry.intensity,
                    duration,
                    wind.x,
                    wind.y,
                    || {
                        self.weather.create_weather(
                            &mut self.world,
                            weather,
                            entry.intensity,
                            duration,
                            wind,
                        );
                        Ok(())
                    },
                )?;
            }
        }
        Ok(())
    }

    fn update_all_entities(
        &mut self,
        delta: f32,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        use crate::entities::all_group::AllEntity;
        let group = self.world.all_entities.clone();
        group.begin_update();
        while let Some(entity) = group.next_update() {
            let mut frame = UnitFrameContext {
                state: &mut self.state,
                paths: &mut self.pathfinder,
                fog: &mut self.fog,
                players: &mut self.players,
                effects: &mut self.effects,
                spawner: &mut self.spawner,
                unit_physics: &mut self.physics,
                services,
            };
            match entity {
                AllEntity::Weather(handle) => self.weather.update_ref(
                    &mut self.world,
                    &mut self.units,
                    &handle,
                    delta,
                    &mut self.combat,
                    frame.services.headless,
                    &mut frame,
                )?,
                AllEntity::Puddle(handle) => {
                    let context = PuddleContext::from_state(
                        frame.state,
                        delta,
                        frame.services.net.client(),
                        frame.services.headless,
                    );
                    Puddles::update_ref(
                        &mut self.world,
                        &mut self.combat,
                        &mut self.units,
                        &handle,
                        context,
                        &mut frame,
                    )?;
                }
                AllEntity::Fire(handle) => {
                    let context = FireContext::from_state(
                        frame.state,
                        delta,
                        frame.services.net.client(),
                        frame.services.headless,
                    );
                    Fires::update_ref(
                        &mut self.world,
                        &mut self.units,
                        &mut self.combat,
                        &handle,
                        context,
                        &mut frame,
                    )?;
                }
                AllEntity::Decal(handle) => {
                    crate::entities::decals::Decals::update_ref(&mut self.world, &handle, delta)
                }
                AllEntity::LaunchCore(core) => core.update(&mut self.world, delta, &mut frame),
                AllEntity::LaunchPayload(handle) => {
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    self.world.update_launch_payload(
                        &handle,
                        delta,
                        &mut self.combat,
                        &mut access,
                        &mut frame,
                    )?;
                }
                AllEntity::WorldLabel(handle) => {
                    let mut context = crate::net::world_label_context::NetworkWorldLabelContext {
                        net: &mut *frame.services.net,
                        client: frame.services.net_client.as_deref_mut(),
                    };
                    crate::entities::world_labels::WorldLabels::update_one(
                        &mut self.world,
                        &handle,
                        delta,
                        crate::arc::util::Time::millis(),
                        &mut context,
                    )?;
                }
            }
            self.dispatch_environment_triggers(services)?;
        }
        Ok(())
    }

    fn dispatch_environment_triggers(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        if !self.spawner.events.is_empty() {
            self.dispatch_wave_events(services)?;
        }
        if !self.world.script_events.is_empty() || !self.events.is_empty() {
            self.flush_script_events(services)?;
        }
        let mut triggers = Vec::new();
        self.world.fires.events.retain(|event| match event {
            crate::entities::FireEvent::Created => {
                triggers.push(Trigger::FireCreate);
                false
            }
            crate::entities::FireEvent::Extinguished => {
                triggers.push(Trigger::FireExtinguish);
                false
            }
            _ => true,
        });
        for trigger in triggers {
            // Fires already dispatched the native trigger at creation/extinguish.
            self.queue_script_event(LogicEvent::Trigger(trigger));
            self.flush_script_events(services)?;
        }
        Ok(())
    }

    /// Rebind immediately after replacing GameState, before the map loader can
    /// fire WorldLoad and populate the canonical building indices.
    pub fn bind_team_building_indices(&mut self) {
        self.world
            .block_indexer
            .bind_team_indices(self.state.teams.building_indices());
        self.units.bind_unit_counts(
            self.state.teams.unit_counts(),
            self.units.content_unit_count,
        );
    }

    /// Logic.update calls this only on unpaused ticks. TeamData.active()
    /// contributes to present; it does not register a team in Teams.active.
    pub fn refresh_team_stats(&mut self) {
        self.state.teams.begin_stats_update();
        let type_count = self.units.content_unit_count;
        let group = self.units.unit_group.clone();
        let mut index = 0;
        while index < group.size() {
            let reference = group.index(index);
            index += 1;
            let unit = self.units.resolve_ref(&self.world, &reference, None);
            self.state.teams.record_unit(
                unit.team,
                unit.unit_ref(),
                unit.type_id,
                unit.has_effect(self.units.boss_status),
                &self.state.rules,
                type_count,
            );
            count_payloads(&mut self.state.teams, &unit.payloads, type_count);
        }
        for player in self.players.iter_group() {
            self.state.teams.record_player(player.team, player.reference.clone());
        }
        self.state.teams.finish_stats_update(&self.state.rules);
        self.units
            .update_team_index(self.world.get_quad_bounds(), &self.state.teams.present);
    }

    fn refresh_pathfinder(&mut self) {
        if !self.network_client && self.state.is_playing() {
            self.pathfinder.pathfinder.run_if_due(&self.world);
        }
    }

    fn finish_building_consumption(
        &mut self,
        id: crate::EntityId,
        pass: Option<Box<crate::world::consumers::ConsumptionPass>>,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<Option<crate::world::BuildingRef>> {
        let building = if let Some(pass) = pass {
            let receiver = pass.receiver.clone();
            let mut frame = UnitFrameContext {
                state: &mut self.state,
                paths: &mut self.pathfinder,
                fog: &mut self.fog,
                players: &mut self.players,
                effects: &mut self.effects,
                spawner: &mut self.spawner,
                unit_physics: &mut self.physics,
                services,
            };
            pass.finish(
                &mut self.world,
                &mut self.combat,
                &mut crate::entities::UnitCombatAccess::new(&mut self.units),
                &mut frame,
                None,
                None,
            )?;
            // Building.update re-reads enabled on the same receiver after
            // synchronous damage. Its current owner may now be a payload.
            self.world
                .resolve_building_ref(&self.units, &receiver, None)
        } else {
            &self.world.buildings[&id]
        };
        Ok(
            (building.enabled || !self.world.resolve_block(&building.block).no_update_disabled)
                .then(|| building.object_ref()),
        )
    }

    fn update_power_graphs(&mut self, delta: f32) {
        let environment = &mut self.world.logistics.power_environment;
        environment.solar_multiplier = self.state.rules.solar_multiplier;
        environment.lighting = self.state.rules.lighting;
        environment.ambient_alpha = self.state.rules.ambient_light.a;
        environment.attributes = self.state.env_attrs.clone();
        self.world.update_power_graphs_ref(
            delta,
            &mut crate::entities::UnitCombatAccess::new(&mut self.units),
            &self.state,
        );
    }

    fn update_buildings(
        &mut self,
        delta: f32,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        ProductionRuntime::begin_update(&mut self.world);
        let mut processors = std::mem::take(&mut self.world.processors);
        processors.begin_update(&self.world, &self.units, &self.state);
        self.world.processors = processors;
        let liquid_context =
            PuddleContext::from_state(&self.state, delta, self.network_client, self.units.headless);
        let group = self.world.building_group.clone();
        group.begin_update();
        while let Some(id) = group.next_update() {
            let building = &self.world.buildings[&id];
            let block_ref = building.block.clone();
            let block_object = block_ref.object_id();
            let position = building.tile;
            if self.world.production.blocks.contains_key(&block_object) {
                let mut frame = UnitFrameContext {
                    state: &mut self.state, paths: &mut self.pathfinder, fog: &mut self.fog,
                    players: &mut self.players, effects: &mut self.effects, spawner: &mut self.spawner,
                    unit_physics: &mut self.physics, services,
                };
                let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                ProductionRuntime::update_one(&mut self.world, &mut self.combat, &mut access, &mut frame, id, delta)?;
            } else if self.world.defense.handles(&block_ref) {
                let mut frame = UnitFrameContext {
                    state: &mut self.state,
                    paths: &mut self.pathfinder,
                    fog: &mut self.fog,
                    players: &mut self.players,
                    effects: &mut self.effects,
                    spawner: &mut self.spawner,
                    unit_physics: &mut self.physics,
                    services,
                };
                DefenseRuntime::update_one(
                    &mut self.world,
                    &mut self.combat,
                    &mut self.units,
                    &mut frame,
                    id,
                    delta,
                )?;
            } else if self.world.logistics.definitions.get(&block_object).is_some_and(|definition| {
                matches!(&*definition.borrow(),
                    crate::world::blocks::distribution::runtime::LogisticsBlock::ConsumeGenerator(_)
                        | crate::world::blocks::distribution::runtime::LogisticsBlock::HeaterGenerator(_))
            }) {
                let reference = building.object_ref();
                let mut frame = UnitFrameContext {
                    state: &mut self.state, paths: &mut self.pathfinder, fog: &mut self.fog,
                    players: &mut self.players, effects: &mut self.effects, spawner: &mut self.spawner,
                    unit_physics: &mut self.physics, services,
                };
                let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                crate::world::blocks::power::consume_runtime::update_live(
                    &mut self.world, &mut self.combat, &mut access, &mut frame, &reference, delta,
                )?;
            } else if self.world.cargo.definitions.contains_key(&block_object) {
                let body = self.world.cargo.state_ref(&building.object_ref());
                let building = self.world.buildings.get_mut(&id).unwrap();
                let block = self.world.blocks.resolve(&block_ref);
                building.update_time_scale(delta);
                let mut consumption = ConsumptionState::base(building);
                consumption.cheating = self.state.rules.teams.get(building.team).cheat;
                consumption.should_consume = body.borrow().should_consume(building);
                let pass = building.update_consumption(
                    block, delta, consumption,
                    ConsumerContext { items: &self.world.items, liquids: &self.world.liquids },
                );
                if let Some(receiver) = self.finish_building_consumption(id, pass, services)? {
                    let mut frame = UnitFrameContext {
                        state: &mut self.state, paths: &mut self.pathfinder, fog: &mut self.fog,
                        players: &mut self.players, effects: &mut self.effects, spawner: &mut self.spawner,
                        unit_physics: &mut self.physics, services,
                    };
                    crate::world::blocks::units::CargoRuntime::update_tile_ref(
                        &mut self.world, &mut self.units, &mut self.combat, &mut frame, &receiver, delta,
                    ).map_err(io::Error::other)?;
                }
            } else if self.world.payloads.definitions.contains_key(&block_object) {
                let pass = crate::world::blocks::payloads::PayloadRuntime::update_consumption(
                    &mut self.world,
                    &self.units,
                    id,
                    delta,
                    &self.state,
                );
                if let Some(receiver) = self.finish_building_consumption(id, pass, services)? {
                    let mut frame = UnitFrameContext {
                        state: &mut self.state,
                        paths: &mut self.pathfinder,
                        fog: &mut self.fog,
                        players: &mut self.players,
                        effects: &mut self.effects,
                        spawner: &mut self.spawner,
                        unit_physics: &mut self.physics,
                        services,
                    };
                    std::mem::swap(&mut self.weather, &mut self.world.processors.payload_weather);
                    let result = crate::world::blocks::payloads::PayloadRuntime::update_one_ref(
                        &mut self.world,
                        &mut self.units,
                        &mut self.combat,
                        &mut frame,
                        &receiver,
                        delta,
                        None,
                    );
                    std::mem::swap(&mut self.weather, &mut self.world.processors.payload_weather);
                    result.map_err(io::Error::other)?;
                }
            } else {
                if let Some(definition) = self.world.logistics.definitions.get(&block_object) {
                    if let crate::world::blocks::distribution::runtime::LogisticsBlock::LandingPad(config) = &*definition.borrow() {
                        config.prepare_consumption(self.world.blocks.resolve_mut(&block_ref));
                    }
                }
                let building = self.world.buildings.get_mut(&id).unwrap();
                let block = self.world.blocks.resolve(&block_ref);
                building.update_time_scale(delta);
                let mut consumption = ConsumptionState::base(building);
                consumption.cheating = self.state.rules.teams.get(building.team).cheat;
                let content = ConsumerContext {
                    items: &self.world.items,
                    liquids: &self.world.liquids,
                };
                consumption = self.world.logistics.prepare_power_consumption(
                    building,
                    block,
                    content,
                    consumption,
                );
                let pass = {
                    let definition = self.world.logistics.definitions.get(&block_object).map(|definition| definition.borrow());
                    if let Some(crate::world::blocks::distribution::runtime::LogisticsBlock::VariableReactor(config)) = definition.as_deref() {
                        let crate::world::blocks::distribution::runtime::LogisticsState::VariableReactor(state) =
                            self.world.logistics.states.get_ref_mut(&building.object_ref()).unwrap()
                        else { unreachable!() };
                        building.update_consumption_with_multiplier(
                            block, delta, consumption, content,
                            |building| state.update_efficiency_multiplier(config, building, delta),
                        )
                    } else {
                        building.update_consumption(block, delta, consumption, content)
                    }
                };
                // Position-based updates must still belong to this receiver,
                // not to a replacement installed by a destruction listener.
                if let Some(receiver) = self.finish_building_consumption(id, pass, services)?
                    && self.world.buildings.get(&id).is_some_and(|b| b.reference == receiver)
                {
                    if self.world.construction.states.contains_key(&id) {
                        crate::world::blocks::construct_block::ConstructRuntime::update_one(
                            &mut self.world,
                            id,
                            delta,
                        );
                    } else if self.world.processors.definitions.contains_key(&block_object) {
                        let mut frame = UnitFrameContext {
                            state: &mut self.state,
                            paths: &mut self.pathfinder,
                            fog: &mut self.fog,
                            players: &mut self.players,
                            effects: &mut self.effects,
                            spawner: &mut self.spawner,
                            unit_physics: &mut self.physics,
                            services,
                        };
                        let mut processors = std::mem::take(&mut self.world.processors);
                        let result = processors.update_one(
                            &mut self.world,
                            &mut self.units,
                            &mut self.combat,
                            &mut self.weather,
                            &mut frame,
                            id,
                            delta,
                        );
                        self.world.processors = processors;
                        if !self.spawner.events.is_empty() {
                            self.dispatch_wave_events(services)?;
                        }
                        result.map_err(io::Error::other)?;
                    } else {
                        let mut frame = UnitFrameContext {
                            state: &mut self.state,
                            paths: &mut self.pathfinder,
                            fog: &mut self.fog,
                            players: &mut self.players,
                            effects: &mut self.effects,
                            spawner: &mut self.spawner,
                            unit_physics: &mut self.physics,
                            services,
                        };
                        let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                        self.world.update_logistics_building(
                            position,
                            delta,
                            &mut self.combat,
                            &mut access,
                            &mut frame,
                        )?;
                    }
                }
            }
            // Building leases have returned their canonical state before chemical
            // reactions can destroy them or append new Groups.all entities.
            {
                let mut frame = UnitFrameContext {
                    state: &mut self.state,
                    paths: &mut self.pathfinder,
                    fog: &mut self.fog,
                    players: &mut self.players,
                    effects: &mut self.effects,
                    spawner: &mut self.spawner,
                    unit_physics: &mut self.physics,
                    services,
                };
                let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                self.world.process_logistics_liquid_events(
                    &mut self.combat,
                    &mut access,
                    &mut frame,
                    liquid_context,
                )?;
            }
            self.dispatch_environment_triggers(services)?;
        }
        Ok(())
    }

    pub fn update_game_over(&mut self, winner: TeamId) {
        self.state.game_over = true;
        if !self.units.headless {
            self.state.won = self.player_team == winner;
        }
    }

    fn announce_game_over(
        &mut self,
        winner: TeamId,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        self.state.game_over = true;
        self.fire_game_over_event(winner, services)
    }

    pub fn fire_game_over_event(
        &mut self,
        winner: TeamId,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        self.queue_script_event(LogicEvent::GameOver { winner });
        self.flush_script_events(services)?;
        let mut frame = UnitFrameContext {
            state: &mut self.state,
            paths: &mut self.pathfinder,
            fog: &mut self.fog,
            players: &mut self.players,
            effects: &mut self.effects,
            spawner: &mut self.spawner,
            unit_physics: &mut self.physics,
            services,
        };
        frame.fire_event(
            &mut self.world,
            &mut self.units,
            &mut crate::game::event_type::GameOverEvent { winner },
            None,
            None,
        )?;
        if let Some(client) = services.net_client.as_deref_mut() {
            client.set_quiet();
        }
        Ok(())
    }

    fn check_game_state(
        &mut self,
        services: &mut RuntimeServices<'_>,
        mut sector_save: Option<&mut SectorSave<'_>>,
    ) -> io::Result<()> {
        let rules = &self.state.rules;
        let no_player_core = self.state.teams.player_cores(rules).is_empty();
        let wave_complete = self.state.enemies == 0
            && rules.win_wave > 0
            && self.state.wave >= rules.win_wave
            && !self.spawner.is_spawning(self.network_client);
        if self.state.is_campaign() {
            if no_player_core && !self.state.game_over {
                self.announce_game_over(self.state.rules.wave_team, services)?;
                if !services.headless && !services.net.client() {
                    sector_save.as_mut().unwrap()(self, services, SectorSaveReason::Lost)?;
                }
            }
            if self.state.rules.waves
                && self.spawner.count_spawns()
                    + self.state.teams.cores(self.state.rules.wave_team).len()
                    == 0
            {
                self.state.rules.waves = false;
            }
            if (self.state.rules.waves && wave_complete)
                || (self.state.rules.attack_mode
                    && self
                        .state
                        .teams
                        .cores(self.state.rules.wave_team)
                        .is_empty())
            {
                let key = self.state.rules.sector.unwrap();
                let sector = services.planets[key.planet as usize].get_sector(key.id);
                if !self.state.rules.attack_mode
                    && sector
                        .preset
                        .is_some_and(|preset| services.presets[preset as usize].attack_after_waves)
                {
                    self.state.rules.attack_mode = true;
                    self.state.rules.waves = false;
                    crate::net::call::set_rules(
                        services.net,
                        &self.state.rules,
                        services.registry,
                        &self.world.blocks,
                    )?;
                } else {
                    self.sector_capture(services, sector_save)?;
                    if services
                        .net
                        .transmits(crate::net::rpc_schema::RpcId::SectorCapture)
                    {
                        services.net.send_rpc(&crate::net::rpc::RpcPacket::new(
                            crate::net::rpc_schema::RpcId::SectorCapture,
                            |_| Ok(()),
                        )?)?;
                    }
                }
            }
        } else if !rules.attack_mode && no_player_core && !self.state.game_over {
            self.announce_game_over(self.state.rules.wave_team, services)?;
        } else if rules.attack_mode {
            let active = self.state.teams.get_active(rules).to_vec();
            let alive: Vec<_> = active
                .iter()
                .copied()
                .filter(|&team| {
                    team != 0
                        && self
                            .state
                            .teams
                            .get(team)
                            .is_some_and(|data| data.is_alive())
                })
                .collect();
            if (alive.len() <= 1 || (!rules.pvp && no_player_core)) && !self.state.game_over {
                // Attack-mode source fires GameOverEvent before publishing the
                // terminal flag; listeners observe the still-live game state.
                self.fire_game_over_event(alive.first().copied().unwrap_or(0), services)?;
                self.state.game_over = true;
            }
        } else if !self.state.game_over && rules.waves && wave_complete {
            self.announce_game_over(self.state.rules.default_team, services)?;
        }
        Ok(())
    }

    pub fn sector_capture(
        &mut self,
        services: &mut RuntimeServices<'_>,
        sector_save: Option<&mut SectorSave<'_>>,
    ) -> io::Result<()> {
        self.state.rules.waves = false;
        let Some(sector) = self.state.rules.sector else {
            self.state.rules.attack_mode = false;
            return Ok(());
        };
        let info = &mut services.planets[sector.planet as usize].sectors[sector.id as usize].info;
        let initial_capture = !info.was_captured;
        info.was_captured = true;
        let mut event = crate::game::event_type::SectorCaptureEvent {
            sector,
            initial_capture,
        };
        // Universe is registered before scripts and Logic. Its coverage pass
        // must observe the base before destroyToDerelict and tile replacement.
        services.universe.sector_captured(
            &self.state,
            services.net.client(),
            services.planets,
            services.presets,
        );
        self.queue_script_event(LogicEvent::SectorCaptured(event.clone()));
        self.flush_script_events(services)?;
        if services.planets[sector.planet as usize]
            .get_sector(sector.id)
            .is_being_played(&self.state, services.net.client())
        {
            let team = self.state.rules.wave_team;
            self.with_frame(services, |world, units, combat, frame| {
                crate::game::team_cleanup::destroy_to_derelict(
                    world,
                    combat,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    frame,
                    team,
                )
            })?;
        }
        let replacements = &services.planets[sector.planet as usize].sector_capture_replacements;
        if !replacements.is_empty() {
            let mut floor_map = vec![None; self.world.blocks.len()];
            let mut any = false;
            for (from, to) in replacements {
                let id = self.world.resolve_block(from).id;
                if self.world.block_indexer.is_block_present(id) {
                    floor_map[id as usize] = Some(to.clone());
                    any = true;
                }
            }
            if any {
                self.with_frame(services, |world, units, _, frame| {
                    let mut access = crate::entities::UnitCombatAccess::new(units);
                    for index in 0..world.tiles.array.len() {
                        let tile = world.tiles.geti(index);
                        if let Some(floor) = &floor_map[world.resolve_block(&tile.floor).id as usize] {
                            world.set_floor_ref_with_context(
                                i32::from(tile.x),
                                i32::from(tile.y),
                                floor.clone(),
                                &mut access,
                                frame,
                            )?;
                        }
                    }
                    Ok(())
                })?;
            }
        }
        self.with_frame(services, |world, units, combat, frame| {
            frame.fire_combat_event(world, units, combat, &mut event, None, None, None)
        })?;
        self.state.rules.attack_mode = false;
        self.state.rules.disable_world_processors = true;
        self.state.markers.clear();
        services.net.generated_call(
            crate::net::rpc_schema::RpcId::ClearObjectives,
            || {
                self.state.rules.objectives.clear();
                Ok(())
            },
            || {
                crate::net::rpc::RpcPacket::new(
                    crate::net::rpc_schema::RpcId::ClearObjectives,
                    |_| Ok(()),
                )
            },
        )?;
        if !services.headless && !services.net.client() {
            sector_save.unwrap()(self, services, SectorSaveReason::Captured)?;
        }
        Ok(())
    }
}

fn now_millis() -> u64 {
    crate::arc::util::Time::millis() as u64
}

pub fn build_visibility_for(
    world: &World,
    state: &GameState,
    legacy_launch_pads: bool,
) -> crate::world::meta::VisibilityContext {
    crate::world::meta::VisibilityContext {
        editor: state.is_editor(),
        game: state.is_game(),
        campaign: state.is_campaign(),
        core_zone_present: world
            .block_indexer
            .is_block_present(crate::content::Blocks::CORE_ZONE),
        allow_edit_world_processors: state.rules.allow_edit_world_processors,
        infinite_resources: state.rules.infinite_resources,
        legacy_launch_pads,
        lighting: state.rules.lighting,
        fog: state.rules.fog,
    }
}

pub fn frame_build_visibility(
    world: &World,
    frame: &UnitFrameContext<'_, '_>,
) -> crate::world::meta::VisibilityContext {
    let legacy_launch_pads = frame.state.is_campaign()
        && frame.services.planets[frame.state.get_planet() as usize]
            .campaign_rules
            .legacy_launch_pads;
    build_visibility_for(world, frame.state, legacy_launch_pads)
}

pub fn advanced_launch_pad_unlocked_for(
    world: &World,
    state: &GameState,
    network_client: bool,
) -> bool {
    world
        .block(crate::content::Blocks::ADVANCED_LAUNCH_PAD)
        .unlocked_rules(network_client, &state.rules.researched)
}

pub fn frame_build_environment<'a>(
    world: &World,
    frame: &'a UnitFrameContext<'_, '_>,
    visibility: &'a crate::world::meta::VisibilityContext,
) -> crate::world::build::BuildEnvironment<'a> {
    crate::world::build::BuildEnvironment {
        state: &*frame.state,
        fog: &*frame.fog,
        visibility,
        advanced_launch_pad_unlocked: advanced_launch_pad_unlocked_for(
            world,
            frame.state,
            frame.services.net.client(),
        ),
        sun_id: crate::content::Planets::SUN,
    }
}

/// Both immediate and delayed effects must compute their initial offsets
/// from the same Position object that ChildComp follows on later ticks.
pub fn effect_parent_with_data(
    world: &World,
    units: &UnitWorld,
    combat: &CombatWorld,
    id: EntityId,
    data: Option<&crate::entities::effect::EffectData>,
) -> Option<crate::entities::comp::ParentTransform> {
    data.and_then(|data| crate::entities::effect::strong_position_parent(data, world, units, None))
        .or_else(|| effect_parent(world, units, combat, id))
}

pub fn effect_parent(
    world: &World,
    units: &UnitWorld,
    combat: &CombatWorld,
    id: EntityId,
) -> Option<crate::entities::comp::ParentTransform> {
    use crate::{arc::math::Vec2, entities::comp::ParentTransform};
    if let Some(unit) = units.units.get(&id) {
        return Some(ParentTransform {
            position: Vec2::new(unit.x, unit.y),
            rotation: Some(unit.rotation),
        });
    }
    if let Some(building) = world.buildings.get(&id) {
        return Some(ParentTransform {
            position: Vec2::new(building.x, building.y),
            rotation: crate::world::blocks::units::repair_turret_parent::rotation(
                world,
                units,
                &building.reference,
                None,
            )
            .or_else(|| {
                if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(
                    state,
                )) = world.defense.states.get(&id)
                {
                    Some(units.resolve_ref(world, &state.unit, None).rotation)
                } else {
                    world
                        .defense
                        .turrets
                        .build_rotation(id, building)
                        .or_else(|| world.logistics.build_rotation(building))
                        .or_else(|| world.payloads.build_rotation(building))
                }
            }),
        });
    }
    combat.bullets.get(&id).map(|bullet| ParentTransform {
        position: Vec2::new(bullet.x, bullet.y),
        rotation: Some(bullet.rotation()),
    })
}

fn count_payloads(
    teams: &mut crate::game::Teams,
    payloads: &[crate::world::blocks::payloads::Payload],
    type_count: usize,
) {
    for payload in payloads {
        if let crate::world::blocks::payloads::Payload::Unit(payload) = payload {
            teams.record_payload_unit(payload.unit.team, payload.unit.type_id, type_count);
            count_payloads(teams, &payload.unit.payloads, type_count);
        }
    }
}

#[cfg(test)]
mod runtime_parity_tests {
    use super::*;
    use crate::{
        arc::math::Vec2,
        entities::{Unit, effect::EffectData},
        net::Net,
        type_::{UnitType, Weather, WeatherEntry},
        world::{Block, BlockClass, BlockStore},
    };
    use std::rc::Rc;

    fn scene() -> Logic {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        blocks.declare(Block::new(1, "wall"), BlockClass::Block);
        Logic::new(World::new(blocks, 0, 0), Vec::new(), 1)
    }

    #[test]
    fn automatic_weather_runs_once_per_active_type_offline_and_hosted() -> io::Result<()> {
        for hosted in [false, true] {
            let mut logic = scene();
            let mut net = Net::default();
            if hosted {
                net.set_server_hosted();
            }
            logic.weather.definitions.push(Weather::new(0, "storm"));
            let entry = WeatherEntry {
                weather: Some(0),
                min_duration: 50.0,
                max_duration: 50.0,
                min_frequency: 12.0,
                max_frequency: 12.0,
                intensity: 0.75,
                cooldown: 1.0,
                ..WeatherEntry::default()
            };
            logic.state.rules.weather = vec![
                WeatherEntry {
                    weather: None,
                    ..entry.clone()
                },
                entry.clone(),
                entry,
            ];
            logic.update_weather(1.0, &mut net)?;
            assert_eq!(logic.state.rules.weather.len(), 2);
            assert!(!logic.weather.is_active(0));
            logic.update_weather(1.0, &mut net)?;
            let storm = logic.weather.instance(0).unwrap();
            assert_eq!((storm.life, storm.intensity), (50.0, 0.75));
            assert!((storm.wind_vector.len() - 1.0).abs() < 0.001);
            assert_eq!(logic.state.rules.weather[0].cooldown, 62.0);
            assert_eq!(logic.state.rules.weather[1].cooldown, -1.0);
            assert_eq!(logic.weather.states.len(), 1);
            logic.weather.remove_weather(&mut logic.world, 0);
            logic.state.rules.weather[0].always = true;
            logic.update_weather(1.0, &mut net)?;
            assert_eq!(logic.weather.instance(0).unwrap().life, f32::INFINITY);
        }
        Ok(())
    }

    #[test]
    fn effect_initial_offset_prefers_the_bound_building_over_a_same_id_unit() {
        let mut logic = scene();
        let mut building = Building::new(logic.world.block(1), 1, (0, 0), 0);
        building.set_id(42);
        building.x = 16.0;
        building.y = 32.0;
        let data: EffectData = Rc::new(building.object_ref());
        logic.world.buildings.insert(42, building);
        let mut unit = Unit::new(42, &UnitType::new(0, "test"), 1);
        unit.x = 144.0;
        unit.y = 72.0;
        logic.units.units.insert(42, unit);
        let resolve = |data| {
            effect_parent_with_data(&logic.world, &logic.units, &logic.combat, 42, data)
                .unwrap()
                .position
        };
        assert_eq!(resolve(None), Vec2::new(144.0, 72.0));
        assert_eq!(resolve(Some(&data)), Vec2::new(16.0, 32.0));
    }
}
