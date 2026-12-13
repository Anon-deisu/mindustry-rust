// Source: core/src/mindustry/core/Logic.java
//! The authoritative game loop. Campaign persistence, weather entities and
//! remaining global event listeners are still being connected to their ports.
use super::World;
use crate::{
    ContentId, EntityId, TeamId,
    ai::{
        UnitWaveSpawnHost, WaveSpawnEvent, WaveSpawnHost, WaveSpawner, WorldPathAdapter,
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
        blocks::{
            defense::runtime::DefenseRuntime, distribution::runtime::LogisticsState,
            production::runtime::ProductionRuntime,
        },
        consumers::{ConsumerContext, ConsumptionState},
        meta::BlockFlag,
    },
};
use std::time::{SystemTime, UNIX_EPOCH};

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

/// Values read from the current planet/preset. The campaign loader supplies
/// these from real content rather than substituting non-campaign defaults.
#[derive(Clone, Debug)]
pub struct CampaignSimulation {
    pub wave_time_multiplier: f32,
    pub enemy_spawn_multiplier: f32,
    pub allow_launch_loadout: bool,
    pub preset_add_starting_items: bool,
    pub attack_after_waves: bool,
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
    pub pathfinder: WorldPathfinder,
    pub spawner: WaveSpawner,
    pub weather: WeatherWorld,
    pub fog: FogControl,
    pub fog_render_events: Vec<FogEvent>,
    pub fog_discovered_buildings: Vec<EntityId>,
    pub physics: PhysicsProcess,
    pub events: Vec<LogicEvent>,
    pub wave_events: Vec<WaveSpawnEvent>,
    pub payload_errors: Vec<(
        EntityId,
        crate::world::blocks::payloads::PayloadRuntimeError,
    )>,
    pub network_client: bool,
    pub player_team: TeamId,
    pub campaign: Option<CampaignSimulation>,
}

impl Logic {
    pub fn new(mut world: World, status_effects: Vec<StatusEffect>) -> Self {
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
        let mut units = UnitWorld::default();
        units.status_effects = status_effects;
        units.boss_status = StatusEffects::BOSS;
        let mut physics_random = crate::arc::math::Rand::new(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as i64,
        );
        let physics = PhysicsProcess::new(std::array::from_fn(|_| physics_random.next_long()));
        Self {
            time: crate::arc::util::Time::default(),
            world,
            state,
            combat: CombatWorld::default(),
            units,
            players: crate::entities::PlayerWorld::default(),
            effects: crate::entities::effect::EffectSystem::new(),
            pathfinder,
            spawner: WaveSpawner::new(),
            weather: WeatherWorld::default(),
            fog: FogControl::default(),
            fog_render_events: Vec::new(),
            fog_discovered_buildings: Vec::new(),
            physics,
            events: Vec::new(),
            wave_events: Vec::new(),
            payload_errors: Vec::new(),
            network_client: false,
            player_team: 1,
            campaign: None,
        }
    }

    pub fn set_state(&mut self, state: State) {
        let events = &mut self.events;
        self.state.set(state, |event, _| {
            events.push(LogicEvent::StateChanged(event))
        });
    }

    /// Called after the save/map loader has populated World and GameState.
    pub fn on_world_load(&mut self) {
        self.world.default_team = self.state.rules.default_team;
        self.world
            .set_building_updates_enabled(!self.state.is_editor());
        let spawn_overlay = self
            .world
            .blocks
            .iter()
            .find(|block| block.name == "spawn")
            .unwrap()
            .id;
        self.spawner.reset(&self.world, spawn_overlay);
        for unit in self.units.units.values_mut() {
            unit.physics.has_physics_ref = false;
        }
        self.physics.init(&UnitPhysicsContext {
            units: &mut self.units,
            world: &self.world,
            network_client: self.network_client,
        });
        self.fog
            .world_loaded(self.world.width(), self.world.height());
        self.fog.world_load_static(&self.world, &self.state.rules);
        self.pathfinder.world_loaded(&WorldPathAdapter {
            world: &self.world,
            rules: &self.state.rules,
            status_damage: &|id| self.units.status_effects[id as usize].damage,
            building_solid: &Building::check_solid,
        });
        self.refresh_building_teams();
        for team in 0..=255u8 {
            let data = self.state.teams.get(team).unwrap();
            if self.state.rules.teams.get(team).prebuild_ai && data.has_core() {
                crate::ai::types::PrebuildAI::sort_plans(&mut data.plans.borrow_mut(), &self.world);
            }
        }
        self.refresh_team_stats();
        self.refresh_pathfinder();
    }

    pub fn play(&mut self) {
        self.set_state(State::Playing);
        let initial = if self.state.rules.initial_wave_spacing <= 0.0 {
            self.state.rules.wave_spacing * 2.0
        } else {
            self.state.rules.initial_wave_spacing
        };
        let multiplier = self.wave_time_multiplier();
        self.state.wavetime = initial * multiplier;
        self.state.stats = GameStats::default();
        self.state.tick = 0.0;
        self.events.push(LogicEvent::Play);

        // Seq.shuffle performs backwards Fisher-Yates with an inclusive bound.
        let mut weather_indexes: Vec<_> = (0..self.state.rules.weather.len()).collect();
        for i in (1..weather_indexes.len()).rev() {
            let other = self.world.rng.next_int_bound(i as i32 + 1) as usize;
            weather_indexes.swap(i, other);
        }
        let mut sum = 0.0;
        for index in weather_indexes {
            let weather = &mut self.state.rules.weather[index];
            weather.cooldown = sum + self.world.rng.random_max(weather.max_frequency);
            sum += weather.cooldown;
        }

        let add_starting = if self.state.is_campaign() {
            let campaign = self.campaign.as_ref().unwrap();
            !campaign.allow_launch_loadout || campaign.preset_add_starting_items
        } else {
            true
        };
        self.refresh_building_teams();
        for team in self.state.teams.get_active(&self.state.rules).to_vec() {
            let cores = self.state.teams.cores(team).to_vec();
            if add_starting {
                if let Some(&position) = cores.first() {
                    let Some(LogisticsState::Core(core)) =
                        self.world.logistics.states.get(&position)
                    else {
                        unreachable!("Registered core has CoreBuild runtime state");
                    };
                    let capacity = core.storage_capacity;
                    let building = self.world.build_at_mut(position).unwrap();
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
            for position in cores {
                let core = self.world.build_at_mut(position).unwrap();
                core.heal(core.max_health);
            }
        }
    }

    pub fn reset(&mut self) {
        self.physics.reset();
        // Groups.clear visits Groups.all before the separately grouped players,
        // bullets and units. Preserve the mixed all-group order when queueing frees.
        for id in self.world.all_entities.copy() {
            if self.weather.states.contains_key(&id) {
                self.weather.remove(&mut self.world, id);
            } else if self.world.puddles.by_id.contains_key(&id) {
                Puddles::remove(&mut self.world, id);
            } else if self.world.fires.by_id.contains_key(&id) {
                Fires::remove(&mut self.world, id);
            } else {
                unreachable!("Groups.all entity must belong to a live canonical store");
            }
        }
        self.effects.clear(&self.world.entity_free_queue);
        self.players.clear(&mut self.units, &self.state.rules);
        self.combat.clear(&mut self.world);
        for id in self.units.unit_group.copy() {
            self.units.remove(id).unwrap();
        }
        self.world.clear_buildings();
        self.world.timers.clear();
        self.units.mining = Default::default();
        self.units.ai = Default::default();
        self.units.unit_index = Default::default();
        self.events.push(LogicEvent::Reset);
        self.world.resize(0, 0);
        self.spawner = WaveSpawner::new();
        self.fog.stop();
        self.fog_render_events.clear();
        self.fog_discovered_buildings.clear();
        let previous = self.state.get_state();
        self.state = GameState::default();
        self.bind_team_building_indices();
        self.events.push(LogicEvent::StateChanged(StateChangeEvent {
            from: previous,
            to: State::Menu,
        }));
        self.pathfinder = WorldPathfinder::new(&WorldPathAdapter {
            world: &self.world,
            rules: &self.state.rules,
            status_damage: &|id| self.units.status_effects[id as usize].damage,
            building_solid: &Building::check_solid,
        });
    }

    pub fn is_waiting_wave(&self) -> bool {
        (self.state.rules.wait_enemies
            || (self.state.wave >= self.state.rules.win_wave && self.state.rules.win_wave > 0))
            && self.state.enemies > 0
    }

    fn wave_time_multiplier(&self) -> f32 {
        if self.state.is_campaign() {
            self.campaign.as_ref().unwrap().wave_time_multiplier
        } else {
            1.0
        }
    }

    pub fn run_wave_with(&mut self, host: &mut impl WaveSpawnHost) {
        self.spawner
            .spawn_enemies(&mut self.world, &mut self.state, host);
        self.state.wave = self.state.wave.wrapping_add(1);
        self.state.wavetime = self.state.rules.wave_spacing * self.wave_time_multiplier();
        self.events.push(LogicEvent::Wave);
    }

    pub fn run_wave(&mut self) {
        self.units.rules = self.state.rules.clone();
        let core_commands = self
            .world
            .logistics
            .states
            .iter()
            .filter_map(|(&position, state)| {
                if let LogisticsState::Core(core) = state {
                    core.command_position.map(|command| (position, command))
                } else {
                    None
                }
            })
            .collect();
        let mut host = UnitWaveSpawnHost::new(
            &mut self.units,
            &self.state.rules,
            self.campaign
                .as_ref()
                .map(|campaign| campaign.enemy_spawn_multiplier),
            core_commands,
            &mut self.wave_events,
        );
        self.spawner
            .spawn_enemies(&mut self.world, &mut self.state, &mut host);
        self.dispatch_wave_events();
        self.state.wave = self.state.wave.wrapping_add(1);
        self.state.wavetime = self.state.rules.wave_spacing * self.wave_time_multiplier();
        self.events.push(LogicEvent::Wave);
    }

    pub fn skip_wave(&mut self) {
        self.run_wave();
    }

    fn dispatch_wave_events(&mut self) {
        let events = &mut self.events;
        self.wave_events.retain(|event| match event {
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
    pub fn update(&mut self, delta_seconds: f32) {
        let raw_delta = delta_seconds * 60.0;
        let delta = if raw_delta.is_nan() || raw_delta.is_infinite() {
            1.0
        } else {
            crate::arc::math::Mathf::clamp_range(raw_delta, 0.0001, 4.0)
        };
        self.time.update_global(delta_seconds, delta);
        self.world.time = self.time.time;
        if self.state.is_playing() {
            let mut context = UnitPhysicsContext {
                units: &mut self.units,
                world: &self.world,
                network_client: self.network_client,
            };
            context.register_added_units(&mut self.physics);
            self.physics.begin(&mut context);
        }
        self.events.push(LogicEvent::Trigger(Trigger::Update));
        let run_state_check = !self.network_client
            && !self.world.is_invalid_map()
            && !self.state.is_editor()
            && self.state.rules.can_game_over;
        if !self.state.is_game() {
            return;
        }
        if !self.network_client {
            self.state.enemies = self
                .units
                .units
                .values()
                .filter(|unit| {
                    unit.team == self.state.rules.wave_team
                        && self.units.unit_type(unit.type_id).is_enemy
                })
                .count() as i32;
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
            if self.state.rules.fog {
                let events = &mut self.fog_render_events;
                self.fog_discovered_buildings.extend(self.fog.update_world(
                    &mut self.world,
                    &mut self.units,
                    &self.state,
                    now_millis() as i64,
                    Some(self.player_team),
                    |event| events.push(event),
                ));
            }
            self.time.update();
            self.world.time = self.time.time;
            self.combat
                .set_environment_state(&self.state, delta, self.network_client);
            self.units.rules = self.state.rules.clone();
            self.run_time_tasks(delta);
            self.dispatch_unit_statistics();
            self.sync_runtime_rules();
            if !self.network_client && !self.state.is_editor() {
                self.update_weather(delta);
                self.fill_core_items();
            }

            if self.state.rules.waves
                && self.state.rules.wave_timer
                && !self.state.game_over
                && !self.is_waiting_wave()
            {
                self.state.wavetime = (self.state.wavetime - delta).max(0.0);
            }
            if !self.network_client && self.state.wavetime <= 0.0 && self.state.rules.waves {
                self.run_wave();
            }
            self.state.env_attrs.clear();
            self.state.env_attrs.add(&self.state.rules.attributes);
            self.weather
                .add_environment_attributes(&mut self.state.env_attrs);
            self.combat
                .set_environment_state(&self.state, delta, self.network_client);
            self.units.network_client = self.network_client;
            self.units.environment_heat = self
                .state
                .env_attrs
                .get(crate::world::meta::Attribute::HEAT);

            self.update_pooling();
            self.combat.update_physics(self.world.get_quad_bounds());
            self.units.update_physics(self.world.get_quad_bounds());
            self.players
                .update(&mut self.world, &mut self.units, &self.state, delta);
            self.effects.update(
                delta,
                |id| effect_parent(&self.world, &self.units, &self.combat, id),
                &self.world.entity_free_queue,
            );
            if !self.state.is_editor() {
                self.update_all_entities(delta);
            }

            self.refresh_pathfinder();
            self.update_units(delta);
            self.dispatch_unit_statistics();
            if !self.state.is_editor() {
                self.update_buildings(delta);
                self.combat.update_with_units(
                    &mut self.world,
                    &mut self.units,
                    &self.state.rules,
                    delta,
                );
                self.dispatch_environment_triggers();
            }
            self.events
                .push(LogicEvent::Trigger(Trigger::AfterGameUpdate));
        }
        if run_state_check {
            self.check_game_state();
        }
    }

    fn sync_runtime_rules(&mut self) {
        self.world.default_team = self.state.rules.default_team;
        self.world.logistics.core_incinerates = self.state.rules.core_incinerates;
        self.world.logistics.editor = self.state.rules.editor;
        self.world.logistics.core_build_config = self.state.rules.core_build_and_config;
        self.world.logistics.allow_core_unloaders = self.state.rules.allow_core_unloaders;
        self.world.logistics.cheating_teams = (0..=255u8)
            .filter(|&team| self.state.rules.teams.get(team).cheat)
            .collect();
    }

    fn run_time_tasks(&mut self, delta: f32) {
        use crate::entities::simulation_timers::SimulationTask;
        let queue = self.world.timers.clone();
        queue.begin_update(delta);
        while let Some(task) = queue.next_due() {
            match task {
                SimulationTask::Combat(task) => {
                    self.combat
                        .run_task(&mut self.world, &mut self.units, &self.state, task)
                }
                SimulationTask::Wave(task) => self.spawner.execute_task(task),
                SimulationTask::WaveVisual(task) => task.execute(&mut self.wave_events),
                SimulationTask::Effect(spawn) => self.effects.add_delayed(spawn, |id| {
                    effect_parent(&self.world, &self.units, &self.combat, id)
                }),
                SimulationTask::Weapon(task) => crate::type_::weapon::run_weapon_shot(
                    &mut self.world,
                    &mut self.units,
                    &mut self.combat,
                    task,
                ),
                SimulationTask::Turret(task) => {
                    crate::world::blocks::defense::turrets::runtime::run_turret_shot(
                        &mut self.world,
                        &mut self.units,
                        &mut self.combat,
                        task,
                    )
                }
                SimulationTask::Mining(task) => crate::entities::comp::miner_comp::run_task(
                    &mut self.world,
                    &mut self.units,
                    task,
                ),
            }
            queue.finish_task();
        }
        queue.finish_update();
    }

    /// Arc backends call this at their application TaskQueue phase: SDL after
    /// listener updates and before swap, headless before listener updates.
    pub fn run_app_tasks(&mut self) {
        let queue = self.world.app_tasks.clone();
        queue.run(|task| match task {
            crate::entities::application_tasks::ApplicationTask::PayloadUnitId(task) => {
                let mut controllers = std::mem::take(&mut self.units.ai.controllers);
                self.units
                    .run_payload_unit_id_task(&mut self.world, &mut controllers, task);
                self.units.ai.controllers = controllers;
            }
        });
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
            }
        }
        queue.finish_update();
    }

    pub fn build_visibility(&self) -> crate::world::meta::VisibilityContext {
        let rules = &self.state.rules;
        crate::world::meta::VisibilityContext {
            editor: self.state.is_editor(),
            game: self.state.is_game(),
            campaign: self.state.is_campaign(),
            core_zone_present: self
                .world
                .tiles
                .iter()
                .any(|tile| self.world.block(tile.floor).name == "core-zone"),
            allow_edit_world_processors: rules.allow_edit_world_processors,
            infinite_resources: rules.infinite_resources,
            legacy_launch_pads: self
                .campaign
                .as_ref()
                .is_some_and(|campaign| campaign.legacy_launch_pads),
            lighting: rules.lighting,
            fog: rules.fog,
        }
    }

    pub fn advanced_launch_pad_unlocked(&self) -> bool {
        self.world
            .blocks
            .iter()
            .find(|block| block.name == "advanced-launch-pad")
            .is_some_and(|block| {
                block.unlocked_rules(self.network_client, &self.state.rules.researched)
            })
    }

    fn update_units(&mut self, delta: f32) {
        let visibility = self.build_visibility();
        let environment = crate::world::build::BuildEnvironment {
            state: &self.state,
            fog: &self.fog,
            visibility: &visibility,
            advanced_launch_pad_unlocked: self.advanced_launch_pad_unlocked(),
            sun_id: crate::content::Planets::SUN,
        };
        let headless = self.units.headless;
        let client = self.network_client;
        let mut runtime = std::mem::take(&mut self.units.ai);
        if !client {
            runtime.prepare_frame(
                &mut self.world,
                &self.units,
                &self.state,
                &mut self.pathfinder,
                delta,
            );
        }
        let state = &self.state;
        let paths = &self.pathfinder;
        let fog = &self.fog;
        let transfers = self.units.update_with_hooks(
            &mut self.world,
            &mut self.combat,
            &state.rules,
            delta,
            |unit, units, world, _combat, delta| {
                let definition = units.unit_type(unit.type_id);
                unit.update_build_logic(
                    definition,
                    world,
                    units,
                    &environment,
                    delta,
                    headless,
                    client,
                );
            },
            |unit, units, world, combat, delta| {
                if !client {
                    runtime.update_one(
                        unit,
                        units,
                        world,
                        combat,
                        state,
                        paths,
                        fog,
                        &environment,
                        delta,
                    )
                } else {
                    crate::ai::types::AiUpdate::Active
                }
            },
        );
        for transfer in transfers {
            runtime
                .controllers
                .insert(transfer.unit, *transfer.controller);
            self.payload_errors.push((transfer.unit, transfer.error));
        }
        if !client {
            runtime.finish_frame(&self.units, &self.state);
        }
        self.units.ai = runtime;
    }

    fn update_weather(&mut self, delta: f32) {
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
                self.weather.create_weather(
                    &mut self.world,
                    weather,
                    entry.intensity,
                    duration,
                    wind,
                );
            }
        }
    }

    fn fill_core_items(&mut self) {
        let planet = self.state.get_planet();
        for team in self.state.teams.active.clone() {
            if !self.state.rules.teams.get(team).fill_items {
                continue;
            }
            let Some(&position) = self.state.teams.cores(team).first() else {
                continue;
            };
            let Some(LogisticsState::Core(core)) = self.world.logistics.states.get(&position)
            else {
                unreachable!("Registered core has canonical CoreBuild storage state");
            };
            let capacity = core.storage_capacity;
            let items: Vec<_> = self
                .world
                .items
                .iter()
                .filter(|item| {
                    item.is_on_planet(Some(planet), crate::content::Planets::SUN)
                        && !item.is_hidden()
                })
                .map(|item| item.id)
                .collect();
            let inventory = self
                .world
                .build_at_mut(position)
                .unwrap()
                .items
                .as_mut()
                .unwrap();
            for item in items {
                inventory.set(item, capacity);
            }
        }
    }

    fn update_all_entities(&mut self, delta: f32) {
        let group = self.world.all_entities.clone();
        let headless = self.units.headless;
        let puddle_context =
            PuddleContext::from_state(&self.state, delta, self.network_client, self.units.headless);
        let fire_context =
            FireContext::from_state(&self.state, delta, self.network_client, self.units.headless);
        group.begin_update();
        while let Some(id) = group.next_update() {
            if self.weather.states.contains_key(&id) {
                self.weather.update_one(
                    &mut self.world,
                    &mut self.units,
                    id,
                    delta,
                    self.state.rules.wave_team,
                    headless,
                );
            } else if self.world.puddles.by_id.contains_key(&id) {
                Puddles::update_one(
                    &mut self.world,
                    &mut self.combat,
                    &mut self.units,
                    id,
                    puddle_context,
                );
            } else if self.world.fires.by_id.contains_key(&id) {
                Fires::update_one(
                    &mut self.world,
                    &mut self.units,
                    &mut self.combat,
                    id,
                    fire_context,
                );
            } else {
                unreachable!("Groups.all entity must belong to a live canonical store");
            }
            self.dispatch_environment_triggers();
        }
    }

    fn dispatch_unit_statistics(&mut self) {
        let default_team = self.state.rules.default_team;
        let stats = &mut self.state.stats;
        let events = &mut self.events;
        self.units.events.retain(|event| {
            if let crate::entities::comp::unit_comp::UnitEvent::StatisticsDestroyed {
                unit,
                team,
                type_id,
            } = event
            {
                if *team != default_team {
                    stats.enemy_units_destroyed = stats.enemy_units_destroyed.wrapping_add(1);
                }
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
        self.world.puddles.events.retain(|event| {
            if matches!(event, crate::entities::PuddleEvent::NeoplasmReact) {
                events.push(LogicEvent::Trigger(Trigger::NeoplasmReact));
                false
            } else {
                true
            }
        });
        self.world.fires.events.retain(|event| match event {
            crate::entities::FireEvent::Created => {
                events.push(LogicEvent::Trigger(Trigger::FireCreate));
                false
            }
            crate::entities::FireEvent::Extinguished => {
                events.push(LogicEvent::Trigger(Trigger::FireExtinguish));
                false
            }
            _ => true,
        });
    }

    fn refresh_building_teams(&mut self) {
        // Keep surviving core order, including the preferred first storage core.
        for id in 0..=255u8 {
            let data = self.state.teams.get_mut(id);
            data.cores.retain(|position| {
                self.world.build_at(*position).is_some_and(|building| {
                    building.team == id
                        && self
                            .world
                            .block(building.block)
                            .flags
                            .contains(&BlockFlag::Core)
                })
            });
        }
        for building in self.world.buildings.values() {
            let data = self.state.teams.get_mut(building.team);
            if self
                .world
                .block(building.block)
                .flags
                .contains(&BlockFlag::Core)
                && !data.cores.contains(&building.tile)
            {
                data.cores.push(building.tile);
            }
        }
        self.state.teams.get_active(&self.state.rules);
        for id in 0..=255u8 {
            self.state.teams.update_active(id, &self.state.rules);
        }
    }

    /// Rebind immediately after replacing GameState, before the map loader can
    /// fire WorldLoad and populate the canonical building indices.
    pub fn bind_team_building_indices(&mut self) {
        self.world
            .block_indexer
            .bind_team_indices(self.state.teams.building_indices());
    }

    pub fn refresh_team_stats(&mut self) {
        self.state.teams.begin_stats_update();
        let type_count = self
            .units
            .unit_types
            .keys()
            .next_back()
            .map_or(0, |id| *id as usize + 1);
        for id in self.units.unit_group.copy() {
            let unit = &self.units.units[&id];
            self.state.teams.record_unit(
                unit.team,
                unit.id,
                unit.type_id,
                unit.has_effect(self.units.boss_status),
                &self.state.rules,
                type_count,
            );
            count_payloads(&mut self.state.teams, &unit.payloads, type_count);
        }
        for player in self.players.iter_group() {
            self.state.teams.record_player(player.team, player.id);
        }
        self.state.teams.finish_stats_update(&self.state.rules);
        self.units
            .update_team_index(self.world.get_quad_bounds(), &self.state.teams.present);
    }

    fn refresh_pathfinder(&mut self) {
        let status_damage = |id: ContentId| self.units.status_effects[id as usize].damage;
        let adapter = WorldPathAdapter {
            world: &self.world,
            rules: &self.state.rules,
            status_damage: &status_damage,
            building_solid: &Building::check_solid,
        };
        self.pathfinder.synchronize(&adapter);
        self.pathfinder.pathfinder.update(Some(MAX_UPDATE));
    }

    fn update_buildings(&mut self, delta: f32) {
        let environment = &mut self.world.logistics.power_environment;
        environment.solar_multiplier = self.state.rules.solar_multiplier;
        environment.lighting = self.state.rules.lighting;
        environment.ambient_alpha = self.state.rules.ambient_light.a;
        environment.attributes = self.state.env_attrs.clone();
        self.world.update_power_graphs(delta);
        ProductionRuntime::begin_update(&mut self.world);
        DefenseRuntime::begin_update(&mut self.world);
        let mut processors = std::mem::take(&mut self.world.processors);
        processors.begin_update(&self.world, &self.units, &self.state);
        self.world.processors = processors;
        let campaign = self.state.is_campaign();
        let liquid_context =
            PuddleContext::from_state(&self.state, delta, self.network_client, self.units.headless);
        let group = self.world.building_group.clone();
        group.begin_update();
        while let Some(id) = group.next_update() {
            let building = &self.world.buildings[&id];
            let block_id = building.block;
            let position = building.tile;
            if self.world.production.blocks.contains_key(&block_id) {
                ProductionRuntime::update_one(&mut self.world, id, delta);
            } else if self.world.defense.handles(block_id) {
                DefenseRuntime::update_one(
                    &mut self.world,
                    &mut self.combat,
                    &mut self.units,
                    &self.state.rules,
                    &mut self.state.teams,
                    &self.fog,
                    campaign,
                    id,
                    delta,
                );
            } else if self.world.payloads.definitions.contains_key(&block_id) {
                crate::world::blocks::payloads::PayloadRuntime::update_consumption(
                    &mut self.world,
                    id,
                    delta,
                    &self.state.rules,
                );
                let building = &self.world.buildings[&id];
                if building.enabled || !self.world.block(block_id).no_update_disabled {
                    let mut controllers = std::mem::take(&mut self.units.ai.controllers);
                    let result = crate::world::blocks::payloads::PayloadRuntime::update_one(
                        &mut self.world,
                        &mut self.units,
                        &self.state,
                        &mut controllers,
                        id,
                        delta,
                    );
                    self.units.ai.controllers = controllers;
                    if let Err(error) = result {
                        self.payload_errors.push((id, error));
                    }
                }
            } else {
                let building = self.world.buildings.get_mut(&id).unwrap();
                let block = &self.world.blocks[block_id as usize];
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
                building.update_consumption(block, delta, consumption, content);
                if building.enabled || !block.no_update_disabled {
                    if self.world.construction.states.contains_key(&id) {
                        crate::world::blocks::construct_block::ConstructRuntime::update_one(
                            &mut self.world,
                            id,
                            delta,
                        );
                    } else if self.world.processors.definitions.contains_key(&block_id) {
                        let visibility = self.build_visibility();
                        let environment = crate::world::build::BuildEnvironment {
                            state: &self.state,
                            fog: &self.fog,
                            visibility: &visibility,
                            advanced_launch_pad_unlocked: self.advanced_launch_pad_unlocked(),
                            sun_id: crate::content::Planets::SUN,
                        };
                        let mut processors = std::mem::take(&mut self.world.processors);
                        let result = processors.update_one(
                            &mut self.world,
                            &mut self.units,
                            &self.combat,
                            &environment,
                            id,
                            delta,
                        );
                        self.world.processors = processors;
                        if let Err(crate::logic::LogicExecutionError::Payload(error)) = result {
                            self.payload_errors.push((id, error));
                        }
                    } else {
                        self.world.update_logistics_building(position, delta);
                    }
                }
            }
            // Building leases have returned their canonical state before chemical
            // reactions can destroy them or append new Groups.all entities.
            self.world
                .process_logistics_liquid_events(&mut self.combat, liquid_context);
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
                        &self.state.rules,
                        (!self.units.headless).then_some(self.player_team),
                        |event| render_events.push(event),
                    );
                }
            }
            self.dispatch_environment_triggers();
        }
    }

    pub fn update_game_over(&mut self, winner: TeamId) {
        self.state.game_over = true;
        if !self.units.headless {
            self.state.won = self.player_team == winner;
        }
    }

    fn announce_game_over(&mut self, winner: TeamId) {
        self.state.game_over = true;
        self.events.push(LogicEvent::GameOver { winner });
    }

    fn check_game_state(&mut self) {
        let rules = &self.state.rules;
        let no_player_core = self.state.teams.player_cores(rules).is_empty();
        let wave_complete = self.state.enemies == 0
            && rules.win_wave > 0
            && self.state.wave >= rules.win_wave
            && !self.spawner.is_spawning(self.network_client);
        if self.state.is_campaign() {
            if no_player_core && !self.state.game_over {
                self.announce_game_over(self.state.rules.wave_team);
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
                if self.campaign.as_ref().unwrap().attack_after_waves
                    && !self.state.rules.attack_mode
                {
                    self.state.rules.attack_mode = true;
                    self.state.rules.waves = false;
                } else {
                    self.sector_capture();
                }
            }
        } else if !rules.attack_mode && no_player_core && !self.state.game_over {
            self.announce_game_over(self.state.rules.wave_team);
        } else if rules.attack_mode {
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
            if (alive.len() <= 1 || (!rules.pvp && no_player_core)) && !self.state.game_over {
                self.announce_game_over(alive.first().copied().unwrap_or(0));
            }
        } else if !self.state.game_over && rules.waves && wave_complete {
            self.announce_game_over(self.state.rules.default_team);
        }
    }

    pub fn sector_capture(&mut self) {
        self.state.rules.waves = false;
        if self.state.rules.sector.is_none() {
            self.state.rules.attack_mode = false;
            return;
        }
        self.events.push(LogicEvent::SectorCaptured);
        self.state.rules.attack_mode = false;
        self.state.rules.disable_world_processors = true;
        self.state.markers.clear();
        self.state.rules.objectives.clear();
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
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
            rotation: Some(building.rotation as f32 * 90.0),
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
