// Source: core/src/mindustry/core/Logic.java
//! The authoritative game loop. Campaign persistence, weather entities and
//! remaining global event listeners are still being connected to their ports.
use super::{
    World,
    perf_counter::PerfCounter,
    runtime_context::{RuntimeServices, UnitFrameContext},
};
use crate::{
    ContentId, EntityId, TeamId,
    ai::{
        UnitWaveSpawnHost, WaveFrame, WaveSpawnEvent, WaveSpawnHost, WaveSpawner, WorldPathAdapter,
        WorldPathfinder, pathfinder::MAX_UPDATE,
    },
    asyncs::{PhysicsProcess, UnitPhysicsContext},
    content::StatusEffects,
    entities::{CombatWorld, FireContext, Fires, PuddleContext, Puddles, UnitWorld, WeatherWorld},
    game::{
        FogControl, FogEvent, GameState, GameStats, State, StateChangeEvent, event_type::Trigger,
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

/// Control's original save, campaign UI and application-task operations.
pub type SectorCaptureSave<'a> = dyn super::campaign_capture::CampaignControlHost + 'a;

#[derive(Clone, Debug)]
pub enum LogicEvent {
    Trigger(Trigger),
    StateChanged(StateChangeEvent),
    Play,
    Reset,
    Wave,
    GameOver {
        winner: TeamId,
    },
    SectorCaptured,
    UnitDestroyed {
        unit: EntityId,
        team: TeamId,
        type_id: ContentId,
    },
    UnitSpawn {
        unit: EntityId,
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

/// Values read from the current planet/preset. The campaign loader supplies
/// these from real content rather than substituting non-campaign defaults.
#[derive(Clone, Debug)]
pub struct CampaignSimulation {
    pub wave_time_multiplier: f32,
    pub enemy_spawn_multiplier: f32,
    pub allow_launch_loadout: bool,
    pub preset_add_starting_items: bool,
    pub legacy_launch_pads: bool,
}

pub struct Logic {
    pub time: crate::arc::util::Time,
    pub world: World,
    pub state: GameState,
    pub combat: CombatWorld,
    pub units: UnitWorld,
    pub players: crate::entities::PlayerWorld,
    pub effects: crate::entities::effect::EffectSystem,
    pub declared_sounds: crate::modding::declared_sounds::DeclaredSounds,
    pub pathfinder: WorldPathfinder,
    pub spawner: WaveSpawner,
    pub weather: WeatherWorld,
    pub fog: FogControl,
    pub fog_render_events: Vec<FogEvent>,
    pub physics: PhysicsProcess,
    pub events: Vec<LogicEvent>,
    pub logic_errors: Vec<(EntityId, crate::logic::LogicExecutionError)>,
    pub player_errors: Vec<crate::entities::player_world::PlayerUpdateError>,
    pub payload_errors: Vec<(
        EntityId,
        crate::world::blocks::payloads::PayloadRuntimeError,
    )>,
    pub network_client: bool,
    pub player_team: TeamId,
    pub campaign: Option<CampaignSimulation>,
}

impl Logic {
    pub fn new(
        mut world: World,
        status_effects: crate::type_::StatusEffectStore,
        unit_types: crate::entities::UnitTypeStore,
        combat: CombatWorld,
        unit_content_count: usize,
        registry: &crate::content::ContentRegistry,
    ) -> Self {
        crate::modding::finalize_turrets(&mut world, &combat.bullet_types);
        let mut state = GameState::default();
        world
            .block_indexer
            .bind_team_indices(state.teams.building_indices());
        let pathfinder = WorldPathfinder::new(&WorldPathAdapter {
            world: &world,
            rules: &state.rules,
            status_damage: &|reference| status_effects.resolve(reference).damage,
            building_solid: &Building::check_solid,
        });
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            state.teams.unit_counts(),
            unit_content_count,
            registry,
        );
        units.rules = state.rules.clone();
        world.processors.rules = state.rules.clone();
        units.unit_types = unit_types;
        units.status_effects = status_effects;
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
        let declared_sounds = world.declared_sounds.clone();
        let effects = crate::entities::effect::EffectSystem::new(
            world.draw_entities.clone(), world.rng.share(), declared_sounds.clone(),
        );
        Self {
            time: crate::arc::util::Time::default(),
            world,
            state,
            combat,
            units,
            players,
            effects,
            declared_sounds,
            pathfinder,
            spawner: WaveSpawner::new(),
            weather: WeatherWorld::default(),
            fog: FogControl::default(),
            fog_render_events: Vec::new(),
            physics,
            events: Vec::new(),
            logic_errors: Vec::new(),
            player_errors: Vec::new(),
            payload_errors: Vec::new(),
            network_client: false,
            player_team: 1,
            campaign: None,
        }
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
        let mut frame = UnitFrameContext {
            event_owners: crate::core::simulation_events::EventOwners::default(),
            weather: &mut self.weather,
            detached_turrets: Vec::new(),
            state: &mut self.state,
            paths: &mut self.pathfinder,
            fog: &mut self.fog,
            players: &mut self.players,
            effects: &mut self.effects,
            spawner: &mut self.spawner,
            unit_physics: &mut self.physics,
            services,
        };
        frame.set_state(&mut self.world, &mut self.units, &mut self.combat, state)?;
        self.events.push(LogicEvent::StateChanged(StateChangeEvent::new(previous, state)));
        Ok(())
    }

    /// Called after the save/map loader has populated World and GameState.
    pub fn on_world_load(&mut self) {
        self.world.default_team = self.state.rules.borrow().default_team;
        self.world
            .set_building_updates_enabled(!self.state.is_editor());
        let spawn_overlay = self.world.block_ref(crate::content::Blocks::SPAWN);
        self.spawner.reset(&self.world, &spawn_overlay);
        for unit in self.units.units.values_mut() {
            unit.physics.has_physics_ref = false;
        }
        self.physics.init(&UnitPhysicsContext {
            units: &mut self.units,
            world: &mut self.world,
            detached: None,
            local_player: None,
            network_client: self.network_client,
        });
        self.fog
            .world_loaded(self.world.width(), self.world.height());
        self.fog.world_load_static(&self.world, &self.state.rules.borrow());
        self.pathfinder.world_loaded(&WorldPathAdapter {
            world: &self.world,
            rules: &self.state.rules,
            status_damage: &|reference| self.units.status_effects.resolve(reference).damage,
            building_solid: &Building::check_solid,
        });
        self.refresh_building_teams();
        for team in 0..=255u8 {
            let data = self.state.teams.get(team).unwrap();
            if self.state.rules.borrow().teams.get(team).prebuild_ai && data.has_core() {
                crate::ai::types::PrebuildAI::sort_plans(&mut data.plans.borrow_mut(), &self.world);
            }
        }
        self.refresh_team_stats();
        self.refresh_pathfinder();
    }

    pub fn play(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.set_state(State::Playing, services)?;
        let initial = if self.state.rules.borrow().initial_wave_spacing <= 0.0 {
            self.state.rules.borrow().wave_spacing * 2.0
        } else {
            self.state.rules.borrow().initial_wave_spacing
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
        self.events.push(LogicEvent::Play);
        {
            let mut frame = UnitFrameContext {
                event_owners: crate::core::simulation_events::EventOwners::default(),
                weather: &mut self.weather,
                detached_turrets: Vec::new(),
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
                &mut self.combat,
                &mut crate::game::event_type::PlayEvent::new(),
                None,
                None,
            )?;
        }

        let add_starting = if self.state.is_campaign() {
            let key = self.state.rules.borrow().sector.unwrap();
            let planet = &services.planets[key.planet as usize];
            !planet.allow_launch_loadout
                || planet.sectors[key.id as usize].borrow()
                    .preset
                    .is_some_and(|id| services.presets[id as usize].add_starting_items)
        } else {
            true
        };
        if add_starting {
            for team in self.state.teams.get_active(&self.state.rules.borrow()).to_vec() {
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
                    for stack in &self.state.rules.borrow().loadout {
                        let stack = stack.borrow();
                        let item = stack.item.as_ref().unwrap();
                        items.add(item, stack.amount.min(capacity - items.get(item)));
                    }
                }
            }
        }
        for team in self.state.teams.get_active(&self.state.rules.borrow()).to_vec() {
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
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut self.weather,
                        detached_turrets: Vec::new(),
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
                AllEntity::LaunchCore(handle) => {
                    crate::entities::launch_cores::LaunchCores::remove_ref(&mut self.world, &handle)
                }
                AllEntity::LaunchPayload(handle) => {
                    let mut frame = UnitFrameContext {
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut self.weather,
                        detached_turrets: Vec::new(),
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
                AllEntity::PosTeam(_) => {}
            }
            Ok::<(), io::Error>(())
        })?;
        self.effects.clear(&self.world.entity_free_queue);
        self.players
            .clear(&mut self.world, &mut self.units, &self.state.rules.borrow())
            .map_err(io::Error::other)?;
        self.combat.clear(&mut self.world);
        let units = self.units.unit_group.clone();
        units.clear(|reference| {
            self.units
                .remove_ref(&mut self.world, &mut self.combat, services, &reference, None);
        });
        self.world.clear_buildings();
        let sync = self.world.sync_entities.clone();
        sync.try_clear(|entity| {
            match entity {
                SyncEntity::Unit(reference) => {
                    self.units
                        .remove_ref(&mut self.world, &mut self.combat, services, &reference, None)
                }
                SyncEntity::Player(handle) => self
                    .players
                    .remove_handle(&handle, &mut self.world, &mut self.units, &self.state.rules.borrow())
                    .map_err(io::Error::other)?,
                SyncEntity::Fire(handle) => {
                    let mut frame = UnitFrameContext {
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut self.weather,
                        detached_turrets: Vec::new(),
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
                DrawEntity::Unit(reference) => self.units.remove_ref(
                    &mut self.world, &mut self.combat, services, &reference, None,
                ),
                DrawEntity::Bullet(reference) => {
                    self.combat.clear_captured_bullet(&mut self.world, &reference)
                }
                DrawEntity::Effect(reference) => {
                    self.effects.remove_ref(&reference, &self.world.entity_free_queue)
                }
                DrawEntity::Player(reference) => self.players.remove_handle(
                    &reference, &mut self.world, &mut self.units, &self.state.rules.borrow(),
                ).map_err(io::Error::other)?,
                DrawEntity::Fire(reference) => {
                    let mut frame = UnitFrameContext {
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut self.weather,
                        detached_turrets: Vec::new(),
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
                DrawEntity::Weather(reference) => self.weather.remove_ref(&mut self.world, &reference, services),
                DrawEntity::Puddle(reference) => Puddles::remove_ref(&mut self.world, &reference, services),
                DrawEntity::Decal(reference) => {
                    crate::entities::decals::Decals::remove_ref(&mut self.world, &reference)
                }
                DrawEntity::LaunchCore(reference) => {
                    crate::entities::launch_cores::LaunchCores::remove_ref(&mut self.world, &reference)
                }
                DrawEntity::LaunchPayload(reference) => {
                    let mut frame = UnitFrameContext {
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut self.weather,
                        detached_turrets: Vec::new(),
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
                        &reference, &mut self.combat, &mut access, &mut frame,
                    )?;
                }
                DrawEntity::WorldLabel(reference) => {
                    let mut context = crate::net::world_label_context::NetworkWorldLabelContext {
                        net: &mut *services.net,
                        client: services.net_client.as_deref_mut(),
                    };
                    crate::entities::world_labels::WorldLabels::remove(
                        &mut self.world, &reference, &mut context,
                    );
                }
            }
            Ok::<(), io::Error>(())
        })?;
        self.world.puddles.clear_sync_mapping();
        Ok(())
    }

    pub fn reset_with_unload(
        &mut self,
        clear_groups: impl FnOnce(&mut Self) -> io::Result<()>,
        reset_event: impl FnOnce(&mut Self) -> io::Result<()>,
        unload: impl FnOnce(&mut Self) -> Result<(), String>,
        reset_completed: impl FnOnce(&mut Self, StateChangeEvent) -> io::Result<()>,
    ) -> Result<(), LogicResetError> {
        self.physics.reset();
        clear_groups(self).map_err(LogicResetError::ClearGroups)?;
        self.world.timers.clear();
        self.units.mining = Default::default();
        let queued_commands = std::mem::take(&mut self.units.ai.queued_commands);
        self.units.ai = Default::default();
        self.units.ai.queued_commands = queued_commands;
        self.units.unit_index = Default::default();
        self.events.push(LogicEvent::Reset);
        self.world.processors.unit_timeouts.clear();
        reset_event(self).map_err(LogicResetError::ResetEvent)?;
        self.world.resize(0, 0);
        self.spawner = WaveSpawner::new();
        self.fog.stop();
        self.fog_render_events.clear();
        unload(self).map_err(LogicResetError::Unload)?;
        let previous = self.state.get_state();
        self.state = GameState::default();
        self.units.rules = self.state.rules.clone();
        self.world.processors.rules = self.state.rules.clone();
        self.bind_team_building_indices();
        let event = StateChangeEvent::new(previous, State::Menu);
        self.events.push(LogicEvent::StateChanged(event.clone()));
        reset_completed(self, event).map_err(LogicResetError::ResetCompleted)?;
        self.pathfinder = WorldPathfinder::new(&WorldPathAdapter {
            world: &self.world,
            rules: &self.state.rules,
            status_damage: &|reference| self.units.status_effects.resolve(reference).damage,
            building_solid: &Building::check_solid,
        });
        Ok(())
    }

    pub fn is_waiting_wave(&self) -> bool {
        (self.state.rules.borrow().wait_enemies
            || (self.state.wave >= self.state.rules.borrow().win_wave && self.state.rules.borrow().win_wave > 0))
            && self.state.enemies > 0
    }

    fn finish_wave(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        Self::finish_wave_parts(
            &mut self.world,
            &mut self.units,
            &mut self.combat,
            &mut UnitFrameContext {
                event_owners: crate::core::simulation_events::EventOwners::default(),
                weather: &mut self.weather,
                detached_turrets: Vec::new(),
                state: &mut self.state,
                paths: &mut self.pathfinder,
                fog: &mut self.fog,
                players: &mut self.players,
                effects: &mut self.effects,
                spawner: &mut self.spawner,
                unit_physics: &mut self.physics,
                services,
            },
        )
    }

    /// The same Logic.runWave completion is used by a natural SpawnWaveI.
    pub(crate) fn finish_wave_parts(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        frame.state.wave = frame.state.wave.wrapping_add(1);
        let multiplier = if frame.state.is_campaign() {
            frame.services.planets[frame.state.get_planet() as usize]
                .campaign_rules.difficulty.wave_time_multiplier()
        } else {
            1.0
        };
        frame.state.wavetime = frame.state.rules.borrow().wave_spacing * multiplier;
        frame.fire_combat_event(
            world, units, combat, &mut crate::game::event_type::WaveEvent::new(),
            None, None, None,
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
                event_owners: crate::core::simulation_events::EventOwners::default(),
                weather: &mut self.weather,
                detached_turrets: Vec::new(),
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
        self.dispatch_wave_events();
        self.finish_wave(services)
    }

    pub fn fire_wave_event(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        UnitFrameContext {
            event_owners: crate::core::simulation_events::EventOwners::default(),
            weather: &mut self.weather,
            detached_turrets: Vec::new(),
            state: &mut self.state,
            paths: &mut self.pathfinder,
            fog: &mut self.fog,
            players: &mut self.players,
            effects: &mut self.effects,
            spawner: &mut self.spawner,
            unit_physics: &mut self.physics,
            services,
        }.fire_combat_event(
            &mut self.world,
            &mut self.units,
            &mut self.combat,
            &mut crate::game::event_type::WaveEvent::new(),
            None,
            None,
            None,
        )
    }

    pub fn skip_wave(&mut self, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.run_wave(services)
    }

    fn dispatch_wave_events(&mut self) {
        let events = &mut self.events;
        self.spawner.events.retain(|event| match event {
            WaveSpawnEvent::UnitSpawn { unit } => {
                events.push(LogicEvent::UnitSpawn { unit: *unit });
                false
            }
            WaveSpawnEvent::ExclusionDeath { .. } => {
                events.push(LogicEvent::Trigger(Trigger::ExclusionDeath));
                false
            }
            _ => true,
        });
    }

    /// Desktop delta is in seconds; Arc simulation delta is in 60 Hz ticks.
    pub fn update(
        &mut self,
        delta_seconds: f32,
        services: &mut RuntimeServices<'_>,
        mut capture_save: Option<&mut SectorCaptureSave<'_>>,
        collect_retained: impl FnOnce(&mut Logic),
    ) -> io::Result<()> {
        PerfCounter::StateUpdate.begin();
        let mut entity_update_ns = 0;
        crate::game::map_objectives::collect_map_objectives();
        self.network_client = services.net.client();
        self.units.headless = services.headless;
        if let Some(player) = services.local_player_id {
            self.player_team = self.players.player(player).team;
        }
        // Arc Application.defaultUpdate publishes this frame's delta before Logic.update.
        let raw_delta = delta_seconds * 60.0;
        let delta = if raw_delta.is_nan() || raw_delta.is_infinite() {
            1.0
        } else {
            crate::arc::math::Mathf::clamp_range(raw_delta, 0.0001, 4.0)
        };
        self.time.update_global(delta_seconds, delta);
        self.world.simulation_delta = self.time.delta;
        self.world.time = self.time.time;
        services.script_events.publish_time(self.time);
        // Original Trigger.update listeners execute before the game-state gate.
        UnitFrameContext {
            event_owners: crate::core::simulation_events::EventOwners::default(),
            weather: &mut self.weather,
            detached_turrets: Vec::new(),
            state: &mut self.state, paths: &mut self.pathfinder, fog: &mut self.fog,
            players: &mut self.players, effects: &mut self.effects, spawner: &mut self.spawner,
            unit_physics: &mut self.physics, services,
        }.fire_trigger(&mut self.world, &mut self.units, &mut self.combat, Trigger::Update)?;
        services.universe.update_global(services.planets, self.network_client);
        if self.state.is_playing() {
            let mut context = UnitPhysicsContext {
                units: &mut self.units,
                world: &mut self.world,
                detached: None,
                local_player: services.local_player_id
                    .map(|id| &self.players.player(id).reference),
                network_client: self.network_client,
            };
            self.physics.begin(&mut context);
            let mut runtime = std::mem::take(&mut self.units.ai);
            runtime.begin_avoidance(&self.world, &self.units, &self.state);
            self.units.ai = runtime;
        }
        let run_state_check = !self.network_client
            && !self.world.is_invalid_map()
            && !self.state.is_editor()
            && self.state.rules.borrow().can_game_over;
        if !self.state.is_game() {
            PerfCounter::StateUpdate.end();
            return Ok(());
        }
        if !self.network_client {
            self.state.enemies = self.units.enemy_count(self.state.rules.borrow().wave_team) as i32;
        }
        if !self.state.is_paused() {
            self.events
                .push(LogicEvent::Trigger(Trigger::BeforeGameUpdate));
            // These are the original Logic.update and ClientLauncher delta-provider branches.
            self.state.tick += if delta_seconds.is_nan() || delta_seconds.is_infinite() {
                0.0
            } else {
                raw_delta as f64
            };
            self.state.update_id = self.state.update_id.wrapping_add(1);
            self.refresh_building_teams();
            self.refresh_team_stats();
            if self.state.rules.borrow().fog {
                let events = &mut self.fog_render_events;
                let viewer = (!services.headless).then(|| {
                    self.players.player(services.local_player_id.unwrap()).team
                });
                self.fog.update_world(
                    &mut self.world,
                    &mut self.units,
                    &self.state,
                    now_millis() as i64,
                    viewer,
                    |event| events.push(event),
                    |world, build| {
                        let blocks = services.blocks.as_deref_mut().unwrap();
                        let tile = build.tile_ref();
                        blocks.update_shadow(world, build);
                        services.minimap.as_deref_mut().unwrap().update_tile(
                            world, world.resolve_tile(tile), self.state.is_game(),
                        );
                        let block = world.resolve_block(&build.block);
                        if block.draw_cached {
                            blocks.recache_building(block.building_cache_layer, tile);
                        }
                    },
                );
            }
            let current_sector = self.state.rules.borrow().sector;
            if let Some(sector) = current_sector {
                crate::game::SectorInfo::update_sector_stats(
                    sector, services.planets, &self.state, self.time.time,
                    self.network_client, &self.world.items,
                );
            }
            if self.state.is_campaign() {
                super::campaign_runtime::update(self, services, delta)?;
            }
            self.time.update();
            self.world.time = self.time.time;
            services.script_events.publish_time(self.time);
            self.combat
                .set_environment_state(&self.state, delta, self.network_client);
            self.units.rules = self.state.rules.clone();
            self.run_time_tasks(
                delta, services,
                capture_save.as_mut().map(|host| &mut **host as &mut dyn super::campaign_capture::CampaignControlHost),
            )?;
            self.world.processors.globals.update(&self.state, &self.world, &self.players, services);
            self.dispatch_unit_statistics();
            self.sync_runtime_rules();
            if !self.network_client && !self.state.is_editor() {
                self.update_weather(delta, services.net)?;
                self.fill_core_items();
            }

            if !self.state.is_editor() {
                let environment = crate::game::objective_runtime::ObjectiveEnvironment {
                    selected_units: services.command_selection.clone(),
                };
                let mut frame = UnitFrameContext {
                    event_owners: crate::core::simulation_events::EventOwners::default(),
                    weather: &mut self.weather,
                    detached_turrets: Vec::new(),
                    state: &mut self.state, paths: &mut self.pathfinder, fog: &mut self.fog,
                    players: &mut self.players, effects: &mut self.effects, spawner: &mut self.spawner,
                    unit_physics: &mut self.physics, services,
                };
                let events = crate::game::objective_runtime::update_map_objectives(
                    &mut self.world, &mut self.units, &mut self.combat, &mut frame, &environment, delta,
                )?;
                for event in events {
                    if let Some(error) = event.script_error { eprintln!("[ObjectiveScript] {error}"); }
                }
            }

            if self.state.rules.borrow().waves
                && self.state.rules.borrow().wave_timer
                && !self.state.game_over
                && !self.is_waiting_wave()
            {
                self.state.wavetime = (self.state.wavetime - delta).max(0.0);
            }
            if !self.network_client && self.state.wavetime <= 0.0 && self.state.rules.borrow().waves {
                self.run_wave(services)?;
            }
            self.state.env_attrs.clear();
            self.state.env_attrs.add(&self.state.rules.borrow().attributes);
            self.weather
                .add_environment_attributes(&self.world, &mut self.state.env_attrs);
            self.combat
                .set_environment_state(&self.state, delta, self.network_client);
            self.units.network_client = self.network_client;
            self.units.environment_heat = self
                .state
                .env_attrs
                .get(crate::world::meta::Attribute::HEAT);

            PerfCounter::EntityUpdate.begin();
            PerfCounter::EntityMisc.begin();
            self.update_pooling();
            self.combat.update_physics(self.world.get_quad_bounds());
            self.units.update_physics(self.world.get_quad_bounds());
            {
                let mut frame = UnitFrameContext {
                    event_owners: crate::core::simulation_events::EventOwners::default(),
                    weather: &mut self.weather,
                    detached_turrets: Vec::new(),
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
                &self.combat,
                |id| effect_parent(&self.world, &self.units, &self.combat, id),
                &self.world.entity_free_queue,
            );
            if !self.state.is_editor() {
                self.update_all_entities(delta, services)?;
            }

            PerfCounter::EntityMisc.end();

            PerfCounter::UnitUpdate.begin();
            self.refresh_pathfinder();
            self.update_units(delta, services)?;
            self.dispatch_unit_statistics();
            PerfCounter::UnitUpdate.end();
            if !self.state.is_editor() {
                self.update_buildings(delta, services)?;
                PerfCounter::BulletUpdate.begin();
                let mut frame = UnitFrameContext {
                    event_owners: crate::core::simulation_events::EventOwners::default(),
                    weather: &mut self.weather,
                    detached_turrets: Vec::new(),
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
                self.dispatch_environment_triggers();
                PerfCounter::BulletUpdate.end();
            }
            PerfCounter::EntityUpdate.end();
            entity_update_ns = PerfCounter::EntityUpdate.latest_value_ns();
            self.events
                .push(LogicEvent::Trigger(Trigger::AfterGameUpdate));
        }
        if run_state_check {
            self.check_game_state(services, capture_save)?;
        }
        if self.state.is_playing() {
            self.units.ai.end_avoidance();
        }
        collect_retained(self);
        PerfCounter::StateUpdate.end_subtract(entity_update_ns);
        Ok(())
    }

    /// Collects against the application's original TechTree at the update boundary.
    pub fn collect_retained(&mut self, tree: &mut crate::content::TechTree) {
        crate::world::retained_objects::collect(
            &mut self.world, &mut self.units, &mut self.players, tree,
        );
    }

    fn sync_runtime_rules(&mut self) {
        self.world.default_team = self.state.rules.borrow().default_team;
        self.world.logistics.editor = self.state.rules.borrow().editor;
        self.world.logistics.allow_core_unloaders = self.state.rules.borrow().allow_core_unloaders;
        self.world.logistics.cheating_teams = (0..=255u8)
            .filter(|&team| self.state.rules.borrow().teams.get(team).cheat)
            .collect();
    }

    fn run_time_tasks(
        &mut self, delta: f32, services: &mut RuntimeServices<'_>,
        mut capture_save: Option<&mut SectorCaptureSave<'_>>,
    ) -> io::Result<()> {
        use crate::entities::simulation_timers::SimulationTask;
        let queue = self.world.timers.clone();
        queue.begin_update(delta);
        while let Some(task) = queue.next_due() {
            let mut frame = UnitFrameContext {
                event_owners: crate::core::simulation_events::EventOwners::default(),
                weather: &mut self.weather,
                detached_turrets: Vec::new(),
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
                SimulationTask::AudioWaveMusic => {
                    if !frame.state.rules.borrow().disable_music {
                        let wave = frame.state.wave.wrapping_sub(2);
                        let boss_spawned = frame.state.rules.borrow().spawns.iter().any(|group| {
                            group.get_spawned(wave) > 0 && group.borrow().effect.as_ref() == Some(&self.units.boss_status)
                        });
                        let core_health = frame.players
                            .player(frame.services.local_player_id.unwrap())
                            .core(frame.state, &self.world, &self.units)
                            .map(|core| core.healthf());
                        let planet = frame.state.get_planet() as usize;
                        let volume = frame.services.settings.get_int("musicvol");
                        frame.services.sound.as_deref_mut().unwrap().music_control().unwrap().wave_music(
                            &mut self.world.rng,
                            frame.state,
                            &frame.services.planets[planet],
                            core_health,
                            volume,
                            boss_spawned,
                        );
                    }
                }
                SimulationTask::CampaignComplete(planet) => {
                    drop(frame);
                    capture_save.as_deref_mut().unwrap().show_complete(planet, self, services)?;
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
                SimulationTask::ControlLanding(task) => task.run(&mut self.world, &mut self.units, &mut self.combat, &mut frame)?,
                SimulationTask::Combat(task) => {
                    self.combat
                        .run_task(&mut self.world, &mut self.units, &mut frame, task)?;
                }
                SimulationTask::Wave(task) => frame.spawner.execute_task(task),
                SimulationTask::WaveVisual(task) => task.execute(&self.world, &mut frame),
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
                        &mut self.world, &mut self.combat, &mut access, &mut frame, task,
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
                    let context = FireContext::from_state(
                        frame.state,
                        delta,
                        frame.services.net.client(),
                        frame.services.headless,
                    );
                    task.run(
                        &mut self.world, &mut self.combat,
                        &mut crate::entities::UnitCombatAccess::new(&mut self.units),
                        &mut frame, context,
                    )?;
                }
                SimulationTask::EffectSound(task) => {
                    task.run(&mut self.world.rng, frame.services);
                }
                SimulationTask::Effect(spawn) => {
                    let data = spawn.data.clone();
                    frame.effects.add_delayed(spawn, |id| {
                        data.as_ref().and_then(|data| crate::entities::effect::strong_bullet_parent(data, &self.combat)
                            .or_else(|| crate::entities::effect::strong_position_parent(
                                data, &self.world, &self.units, None,
                            )))
                            .or_else(|| effect_parent(&self.world, &self.units, &self.combat, id))
                    });
                }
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
        queue.try_run(|task| self.run_app_task(task, services, None))
    }

    /// Executes one task at its original application queue position. The native
    /// owner applies any UI work posted by that runnable before the next task.
    pub fn run_app_task(
        &mut self,
        task: crate::entities::application_tasks::ApplicationTask,
        services: &mut RuntimeServices<'_>,
        capture_save: Option<&mut SectorCaptureSave<'_>>,
    ) -> io::Result<()> {
        match task {
                crate::entities::application_tasks::ApplicationTask::TeamCleanup(task) => {
                    let mut frame = UnitFrameContext {
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut self.weather,
                        detached_turrets: Vec::new(),
                        state: &mut self.state, paths: &mut self.pathfinder, fog: &mut self.fog,
                        players: &mut self.players, effects: &mut self.effects, spawner: &mut self.spawner,
                        unit_physics: &mut self.physics, services,
                    };
                    let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                    crate::game::team_cleanup_events::run_task(
                        &mut self.world, &mut self.combat, &mut access, &mut frame, task,
                    )?;
                }
                crate::entities::application_tasks::ApplicationTask::CampaignAutoUnlock => {
                    capture_save.unwrap().check_auto_unlocks(self, services)?;
                }
                crate::entities::application_tasks::ApplicationTask::HudToast(task) => {
                    crate::logic::message_runtime::run_hud_toast(task, &mut self.world.rng, services);
                }
                crate::entities::application_tasks::ApplicationTask::HudUnlock(task) => {
                    crate::ui::unlock_runtime::run_unlock(task, self, services);
                }
                crate::entities::application_tasks::ApplicationTask::Runnable(runnable) => runnable(),
                crate::entities::application_tasks::ApplicationTask::PlanetMeshReady(ready) => ready.install(),
                crate::entities::application_tasks::ApplicationTask::FinishLaunch { remaining_posts, path, version } => {
                    if remaining_posts > 1 {
                        self.world.app_tasks.post(crate::entities::application_tasks::ApplicationTask::FinishLaunch {
                            remaining_posts: remaining_posts - 1, path, version,
                        });
                    } else {
                        crate::entities::application_tasks::finish_launch(services.settings, &path, &version)?;
                    }
                }
                crate::entities::application_tasks::ApplicationTask::SetState(state) => {
                    self.set_state(state, services)?
                }
                crate::entities::application_tasks::ApplicationTask::ClientConnectConfirm => {
                    if services.net.transmits(crate::net::rpc_schema::RpcId::ConnectConfirm) {
                        services.net.send_rpc(&crate::net::rpc::RpcPacket::new(
                            crate::net::rpc_schema::RpcId::ConnectConfirm,
                            |_| Ok(()),
                        )?)?;
                    }
                }
                crate::entities::application_tasks::ApplicationTask::PayloadUnitId(task) => {
                    self.units.run_payload_unit_id_task(&mut self.world, task);
                }
                crate::entities::application_tasks::ApplicationTask::UnitDestroy(reference) => {
                    let mut frame = UnitFrameContext {
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut self.weather,
                        detached_turrets: Vec::new(),
                        state: &mut self.state,
                        paths: &mut self.pathfinder,
                        fog: &mut self.fog,
                        players: &mut self.players,
                        effects: &mut self.effects,
                        spawner: &mut self.spawner,
                        unit_physics: &mut self.physics,
                        services,
                    };
                    crate::net::call::unit_destroy_parts(
                        &mut self.world,
                        &mut self.units,
                        &mut self.combat,
                        &mut frame,
                        reference.id(),
                        None,
                    )?;
                }
        }
        Ok(())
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
                EntityPoolTask::Weather(handle) => self.world.weather_entities.free_weather(handle),
                EntityPoolTask::Effect(handle) => self.effects.free_effect(handle),
                EntityPoolTask::Decal(handle) => {
                    crate::entities::decals::Decals::free_decal(&mut self.world, handle);
                }
            }
        }
        queue.finish_update();
        self.world.fires.collect_unreferenced();
        self.world.puddles.collect_unreferenced();
        self.world.weather_entities.collect_unreferenced();
        self.world.launch_cores.collect_unreferenced();
    }

    pub fn build_visibility(&self) -> crate::world::meta::VisibilityContext {
        build_visibility_for(
            &self.world,
            &self.state,
            self.campaign
                .as_ref()
                .is_some_and(|campaign| campaign.legacy_launch_pads),
        )
    }

    pub fn advanced_launch_pad_unlocked(&self) -> bool {
        advanced_launch_pad_unlocked_for(&self.world, &self.state, self.network_client)
    }

    fn update_units(&mut self, delta: f32, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        let client = self.network_client;
        if !client {
            let mut runtime = std::mem::take(&mut self.units.ai);
            runtime.prepare_frame(
                &mut self.world,
                &self.units,
                &self.state,
                &mut self.pathfinder,
                delta,
            );
            self.units.ai = runtime;
        }
        let mut frame = UnitFrameContext {
            event_owners: crate::core::simulation_events::EventOwners::default(),
            weather: &mut self.weather,
            detached_turrets: Vec::new(),
            state: &mut self.state,
            paths: &mut self.pathfinder,
            fog: &mut self.fog,
            players: &mut self.players,
            effects: &mut self.effects,
            spawner: &mut self.spawner,
            unit_physics: &mut self.physics,
            services,
        };
        let result = self.units.update_with_hooks(
            &mut self.world,
            &mut self.combat,
            &mut frame,
            delta,
            |unit, units, world, combat, frame, delta| {
                unit.update_build_logic(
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
        result?;
        Ok(())
    }

    fn update_weather(&mut self, delta: f32, net: &mut crate::net::Net) -> std::io::Result<()> {
        self.state.rules.borrow_mut().weather.retain(|entry| entry.weather.is_some());
        let count = self.state.rules.borrow().weather.len();
        for index in 0..count {
            let next = {
                let mut rules = self.state.rules.borrow_mut();
                let entry = &mut rules.weather[index];
                entry.cooldown -= delta;
                let weather = entry.weather.unwrap();
                if (entry.cooldown < 0.0 || entry.always) && !self.weather.is_active(&self.world, weather) {
                    let duration = if entry.always {
                        f32::INFINITY
                    } else {
                        self.world.rng.random(entry.min_duration, entry.max_duration)
                    };
                    entry.cooldown = duration + self.world.rng.random(entry.min_frequency, entry.max_frequency);
                    Some((weather, entry.intensity, duration))
                } else {
                    None
                }
            };
            if let Some((weather, intensity, duration)) = next {
                let mut wind = crate::arc::math::Vec2::ZERO;
                wind.set_to_random_direction(&mut self.world.rng);
                crate::net::weather_calls::create_weather(
                    net, &mut self.world,
                    self.weather.definitions[weather as usize].reference(),
                    intensity, duration, wind.x, wind.y,
                )?;
            }
        }
        Ok(())
    }

    fn fill_core_items(&mut self) {
        let planet = self.state.get_planet();
        for team in self.state.teams.active.clone() {
            if !self.state.rules.borrow().teams.get(team).fill_items {
                continue;
            }
            let Some(reference) = self.state.teams.cores(team).first() else {
                continue;
            };
            let fill_amount = crate::world::blocks::storage::core_lifecycle::core_state_in_world(
                &self.world,
                &self.units,
                reference,
            )
            .maximum_accepted(self.state.rules.borrow().core_incinerates);
            let items: Vec<_> = self
                .world
                .items
                .iter()
                .filter(|item| {
                    item.is_on_planet(Some(planet), crate::content::Planets::SUN)
                        && !item.is_hidden()
                })
                .map(|item| item.reference())
                .collect();
            let inventory = self
                .world
                .resolve_building_ref_mut(&mut self.units, reference, None)
                .items
                .as_mut()
                .unwrap();
            for item in items {
                inventory.set(&item, fill_amount);
            }
        }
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
                event_owners: crate::core::simulation_events::EventOwners::default(),
                weather: &mut self.weather,
                detached_turrets: Vec::new(),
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
                AllEntity::Weather(handle) => {
                    let wave_team = frame.state.rules.borrow().wave_team;
                    WeatherWorld::update_ref(
                    &mut self.world,
                    &mut self.combat,
                    &mut self.units,
                    &handle,
                    delta,
                    wave_team,
                    frame.services.headless,
                    &mut frame,
                    )?;
                },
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
                AllEntity::LaunchCore(handle) => {
                    crate::entities::launch_cores::LaunchCores::update_ref(
                        &mut self.world, &handle, delta, &mut frame,
                    )
                }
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
                AllEntity::PosTeam(_) => {}
            }
            self.dispatch_environment_triggers();
        }
        Ok(())
    }

    fn dispatch_unit_statistics(&mut self) {
        let events = &mut self.events;
        self.units.events.retain(|event| {
            if let crate::entities::comp::unit_comp::UnitEvent::StatisticsDestroyed {
                unit,
                team,
                type_id,
            } = event
            {
                events.push(LogicEvent::UnitDestroyed {
                    unit: *unit,
                    team: *team,
                    type_id: *type_id,
                });
                false
            } else {
                true
            }
        });
    }

    fn dispatch_environment_triggers(&mut self) {
        self.dispatch_unit_statistics();
        let events = &mut self.events;
        self.world.fires.events.retain(|event| match event {
            crate::entities::FireEvent::Extinguished => {
                events.push(LogicEvent::Trigger(Trigger::FireExtinguish));
                false
            }
            _ => true,
        });
    }

    fn refresh_building_teams(&mut self) {
        self.state.teams.get_active(&self.state.rules.borrow());
        for id in 0..=255u8 {
            self.state.teams.update_active(id, &self.state.rules.borrow());
        }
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
                unit.type_id(),
                unit.has_effect(&self.units.boss_status),
                &self.state.rules.borrow(),
                type_count,
            );
            count_payloads(&mut self.state.teams, &unit.payloads, type_count, &self.world, &self.units);
        }
        for player in self.players.iter_group() {
            self.state.teams.record_player(player);
        }
        self.state.teams.finish_stats_update(&self.state.rules.borrow());
        self.units
            .update_team_index(self.world.get_quad_bounds(), &self.state.teams.present);
    }

    fn refresh_pathfinder(&mut self) {
        let status_damage = |reference: &crate::type_::StatusEffectRef| self.units.status_effects.resolve(reference).damage;
        let adapter = WorldPathAdapter {
            world: &self.world,
            rules: &self.state.rules,
            status_damage: &status_damage,
            building_solid: &Building::check_solid,
        };
        self.pathfinder.synchronize(&adapter);
        self.pathfinder.pathfinder.update(Some(MAX_UPDATE));
    }

    fn update_buildings(
        &mut self,
        delta: f32,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        PerfCounter::PowerUpdate.begin();
        let environment = &mut self.world.logistics.power_environment;
        environment.solar_multiplier = self.state.rules.borrow().solar_multiplier;
        environment.lighting = self.state.rules.borrow().lighting;
        environment.ambient_alpha = self.state.rules.borrow().ambient_light.a;
        environment.attributes = self.state.env_attrs.clone();
        self.world.update_power_graphs_ref(delta, &mut crate::entities::UnitCombatAccess::new(&mut self.units));
        PerfCounter::PowerUpdate.end();
        PerfCounter::BuildingUpdate.begin();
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
                    event_owners: crate::core::simulation_events::EventOwners::default(),
                    weather: &mut self.weather,
                    detached_turrets: Vec::new(),
                    state: &mut self.state, paths: &mut self.pathfinder, fog: &mut self.fog,
                    players: &mut self.players, effects: &mut self.effects, spawner: &mut self.spawner,
                    unit_physics: &mut self.physics, services,
                };
                let mut access = crate::entities::UnitCombatAccess::new(&mut self.units);
                ProductionRuntime::update_one(&mut self.world, &mut self.combat, &mut access, &mut frame, id, delta)?;
            } else if self.world.defense.handles(&block_ref) {
                let mut frame = UnitFrameContext {
                    event_owners: crate::core::simulation_events::EventOwners::default(),
                    weather: &mut self.weather,
                    detached_turrets: Vec::new(),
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
                    event_owners: crate::core::simulation_events::EventOwners::default(),
                    weather: &mut self.weather,
                    detached_turrets: Vec::new(),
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
                consumption.cheating = self.state.rules.borrow().teams.get(building.team).cheat;
                consumption.should_consume = body.borrow().should_consume(building);
                building.update_consumption(
                    block, delta, consumption,
                    ConsumerContext { items: &self.world.items, liquids: &self.world.liquids },
                );
                if building.enabled || !block.no_update_disabled {
                    let mut frame = UnitFrameContext {
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut self.weather,
                        detached_turrets: Vec::new(),
                        state: &mut self.state, paths: &mut self.pathfinder, fog: &mut self.fog,
                        players: &mut self.players, effects: &mut self.effects, spawner: &mut self.spawner,
                        unit_physics: &mut self.physics, services,
                    };
                    crate::world::blocks::units::CargoRuntime::update_tile(
                        &mut self.world, &mut self.units, &mut self.combat, &mut frame, id, delta,
                    ).map_err(io::Error::other)?;
                }
            } else if self.world.payloads.definitions.contains_key(&block_object) {
                crate::world::blocks::payloads::PayloadRuntime::update_consumption(
                    &mut self.world,
                    &self.units,
                    id,
                    delta,
                    &self.state,
                );
                let building = &self.world.buildings[&id];
                if building.enabled || !self.world.resolve_block(&block_ref).no_update_disabled {
                    let mut frame = UnitFrameContext {
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut self.weather,
                        detached_turrets: Vec::new(),
                        state: &mut self.state,
                        paths: &mut self.pathfinder,
                        fog: &mut self.fog,
                        players: &mut self.players,
                        effects: &mut self.effects,
                        spawner: &mut self.spawner,
                        unit_physics: &mut self.physics,
                        services,
                    };
                    let result = crate::world::blocks::payloads::PayloadRuntime::update_one(
                        &mut self.world,
                        &mut self.units,
                        &mut self.combat,
                        &mut frame,
                        id,
                        delta,
                    );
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
                consumption.cheating = self.state.rules.borrow().teams.get(building.team).cheat;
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
                {
                    let definition = self.world.logistics.definitions.get(&block_object).map(|definition| definition.borrow());
                    if let Some(crate::world::blocks::distribution::runtime::LogisticsBlock::VariableReactor(config)) = definition.as_deref() {
                        let crate::world::blocks::distribution::runtime::LogisticsState::VariableReactor(state) =
                            self.world.logistics.states.get_ref_mut(&building.object_ref()).unwrap()
                        else { unreachable!() };
                        building.update_consumption_with_multiplier(
                            block, delta, consumption, content,
                            |building| state.update_efficiency_multiplier(config, building, delta),
                        );
                    } else {
                        building.update_consumption(block, delta, consumption, content);
                    }
                }
                if building.enabled || !block.no_update_disabled {
                    if self.world.construction.states.contains_key(&id) {
                        let mut frame = UnitFrameContext {
                            event_owners: crate::core::simulation_events::EventOwners::default(),
                            weather: &mut self.weather,
                            detached_turrets: Vec::new(),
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
                        crate::world::blocks::construct_block::ConstructRuntime::update_one(
                            &mut self.world,
                            id,
                            delta,
                            &mut self.combat,
                            &mut access,
                            &mut frame,
                        )?;
                    } else if self.world.processors.definitions.contains_key(&block_object) {
                        let mut frame = UnitFrameContext {
                            event_owners: crate::core::simulation_events::EventOwners::default(),
                            weather: &mut self.weather,
                            detached_turrets: Vec::new(),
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
                            &mut frame,
                            id,
                            delta,
                        );
                        self.world.processors = processors;
                        self.dispatch_wave_events();
                        result.map_err(io::Error::other)?;
                    } else {
                        let mut frame = UnitFrameContext {
                            event_owners: crate::core::simulation_events::EventOwners::default(),
                            weather: &mut self.weather,
                            detached_turrets: Vec::new(),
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
                    event_owners: crate::core::simulation_events::EventOwners::default(),
                    weather: &mut self.weather,
                    detached_turrets: Vec::new(),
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
            let mut changed = Vec::new();
            self.world.defense.turrets.events.retain(|event| {
                if let crate::world::blocks::defense::turrets::turret::TurretEvent::FogChanged(id) =
                    event
                {
                    changed.push(*id);
                    false
                } else {
                    true
                }
            });
            for changed in changed {
                if let Some(building) = self.world.buildings.get(&changed) {
                    let event = FogEvent::new(
                        building.tile_x(),
                        building.tile_y(),
                        crate::arc::math::Mathf::round(self.world.fog_radius(changed)),
                        building.team,
                    );
                    let render_events = &mut self.fog_render_events;
                    self.fog.force_update(
                        building.team,
                        event,
                        &self.state.rules.borrow(),
                        (!self.units.headless).then_some(self.player_team),
                        |event| render_events.push(event),
                    );
                }
            }
            self.dispatch_environment_triggers();
        }
        PerfCounter::BuildingUpdate.end();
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
        control: Option<&mut SectorCaptureSave<'_>>,
    ) -> io::Result<()> {
        self.state.game_over = true;
        let save = control.map(|host| host.game_over_save());
        UnitFrameContext {
            event_owners: super::simulation_events::EventOwners::default(),
            weather: &mut self.weather,
            detached_turrets: Vec::new(),
            state: &mut self.state, paths: &mut self.pathfinder, fog: &mut self.fog,
            players: &mut self.players, effects: &mut self.effects,
            spawner: &mut self.spawner, unit_physics: &mut self.physics, services,
        }.fire_game_over(
            &mut self.world, &mut self.units, &mut self.combat,
            &mut crate::game::event_type::GameOverEvent::new(winner), save,
        )?;
        // Dedicated ServerControl retains its existing next-map lifecycle.
        // Graphical Control is a synchronous event listener, not a queue consumer.
        if services.headless {
            self.events.push(LogicEvent::GameOver { winner });
        }
        Ok(())
    }

    fn waves_won(&self) -> bool {
        let rules = self.state.rules.borrow();
        rules.waves
            && self.state.enemies == 0
            && rules.win_wave > 0
            && self.state.wave >= rules.win_wave
            && !self.spawner.is_spawning(self.network_client)
    }

    fn check_game_state(
        &mut self,
        services: &mut RuntimeServices<'_>,
        mut capture_save: Option<&mut SectorCaptureSave<'_>>,
    ) -> io::Result<()> {
        let no_player_core = self.state.teams.player_cores(&self.state.rules.borrow()).is_empty();
        if self.state.is_campaign() {
            if no_player_core && !self.state.game_over {
                let winner = self.state.rules.borrow().wave_team;
                self.announce_game_over(winner, services, capture_save.as_mut().map(|host| &mut **host as &mut SectorCaptureSave<'_>))?;
            }
            if self.state.rules.borrow().waves
                && self.spawner.count_spawns()
                    + self.state.teams.cores(self.state.rules.borrow().wave_team).len()
                    == 0
            {
                self.state.rules.borrow_mut().waves = false;
            }
            // GameOverEvent listeners can change the live rules before the capture check.
            if self.waves_won()
                || (self.state.rules.borrow().attack_mode
                    && self
                        .state
                        .teams
                        .cores(self.state.rules.borrow().wave_team)
                        .is_empty())
            {
                let key = self.state.get_sector().unwrap();
                let preset = services.planets[key.planet as usize].sectors[key.id as usize].borrow().preset;
                if preset.is_some_and(|id| services.presets[id as usize].attack_after_waves)
                    && !self.state.rules.borrow().attack_mode
                {
                    self.state.rules.borrow_mut().attack_mode = true;
                    self.state.rules.borrow_mut().waves = false;
                    crate::net::call::set_rules(
                        services.net,
                        &self.state.rules.borrow(),
                        services.registry,
                        &self.world.blocks,
                        &|reference| self.world.resolve_building_ref(&self.units, reference, None).tile,
                    )?;
                } else {
                    self.sector_capture(services, capture_save)?;
                    if services.net.transmits(crate::net::rpc_schema::RpcId::SectorCapture) {
                        services.net.send_rpc(&crate::net::rpc::RpcPacket::new(
                            crate::net::rpc_schema::RpcId::SectorCapture,
                            |_| Ok(()),
                        )?)?;
                    }
                }
            }
        } else if !self.state.rules.borrow().attack_mode && no_player_core && !self.state.game_over {
            let winner = self.state.rules.borrow().wave_team;
                self.announce_game_over(winner, services, capture_save.as_mut().map(|host| &mut **host as &mut SectorCaptureSave<'_>))?;
        } else if self.state.rules.borrow().attack_mode {
            let alive: Vec<_> = self
                .state
                .teams
                .active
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
            if (alive.len() <= 1 || (!self.state.rules.borrow().pvp && no_player_core)) && !self.state.game_over {
                self.announce_game_over(alive.first().copied().unwrap_or(0), services, capture_save.as_mut().map(|host| &mut **host as &mut SectorCaptureSave<'_>))?;
            }
        } else if !self.state.game_over && self.waves_won() {
            let winner = self.state.rules.borrow().default_team;
            self.announce_game_over(winner, services, capture_save.as_mut().map(|host| &mut **host as &mut SectorCaptureSave<'_>))?;
        }
        Ok(())
    }

    pub fn sector_capture(
        &mut self,
        services: &mut RuntimeServices<'_>,
        mut capture_save: Option<&mut SectorCaptureSave<'_>>,
    ) -> io::Result<()> {
        self.state.rules.borrow_mut().waves = false;
        let Some(sector) = self.state.rules.borrow().sector else {
            self.state.rules.borrow_mut().attack_mode = false;
            return Ok(());
        };
        let sector = services.planets[sector.planet as usize].sector_ref(sector.id);
        let initial_capture = {
            let sector = sector.borrow();
            let mut info = sector.info.borrow_mut();
            let initial_capture = !info.was_captured;
            info.was_captured = true;
            initial_capture
        };
        super::campaign_capture::fire(
            self,
            services,
            &mut crate::game::event_type::SectorCaptureEvent::new(sector, initial_capture),
            capture_save.as_mut().map(|host| &mut **host as &mut dyn super::campaign_capture::CampaignControlHost),
        )?;
        self.state.rules.borrow_mut().attack_mode = false;
        self.state.rules.borrow_mut().disable_world_processors = true;
        self.state.markers.clear();
        services.net.generated_call(
            crate::net::rpc_schema::RpcId::ClearObjectives,
            || {
                self.state.rules.borrow_mut().objectives.clear();
                Ok(())
            },
            || crate::net::rpc::RpcPacket::new(
                crate::net::rpc_schema::RpcId::ClearObjectives,
                |_| Ok(()),
            ),
        )?;
        if !services.headless && !services.net.client() {
            capture_save.unwrap().save(self, services)?;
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
            .tiles
            .iter()
            .any(|tile| world.resolve_block(&tile.floor).name == "core-zone"),
        allow_edit_world_processors: state.rules.borrow().allow_edit_world_processors,
        infinite_resources: state.rules.borrow().infinite_resources,
        legacy_launch_pads,
        lighting: state.rules.borrow().lighting,
        fog: state.rules.borrow().fog,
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
        .unlocked_rules(network_client, &state.rules.borrow().researched)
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
                world, units, &building.reference, None,
            ).or_else(|| {
                if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state)) = world.defense.states.get(&id) {
                    Some(units.resolve_ref(world, &state.unit, None).rotation)
                } else {
                    world.defense.turrets.build_rotation(id)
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
    payloads: &crate::world::blocks::payloads::PayloadSeq,
    type_count: usize, world: &World, units: &UnitWorld,
) {
    for payload in payloads.iter() {
        if let Some(reference) = payload.unit_ref() {
            let unit = units.resolve_ref(world, &reference, None);
            teams.record_payload_unit(unit.team, unit.type_id(), type_count);
            count_payloads(teams, &unit.payloads, type_count, world, units);
        }
    }
}
