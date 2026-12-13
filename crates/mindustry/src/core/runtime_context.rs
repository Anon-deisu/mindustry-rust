// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
//! Borrowed application services for one synchronous simulation operation.
//! These references never own a second World, Rules, content registry or Net.

use crate::{
    EntityId,
    ai::{WaveSpawner, WorldPathfinder},
    arc::settings::Settings,
    content::ContentRegistry,
    core::{
        net_server::NetServer,
        simulation_events::{ActiveGameService, SimulationEventBus},
    },
    entities::{PlayerWorld, effect::EffectSystem},
    game::{FogControl, GameState, Universe},
    graphics::draw::RegionSource,
    io::player_serialization::PlayerUnitResolver,
    net::Net,
    service::AchievementContext,
    type_::{Planet, SectorPreset},
};

/// The application supplies its one set of external services. A missing
/// service means it was not activated/registered. A missing atlas is the
/// source headless branch, not a synthesized texture provider.
pub struct RuntimeServices<'a> {
    pub script_events: crate::modding::console_event_host::ScriptEventRegistry,
    pub script_tech_tree: &'a dyn crate::modding::console_event_host::ScriptTechTree,
    pub script_mouse_world: (f32, f32),
    pub sound: Option<&'a mut dyn crate::audio::playback::SoundPlayback>,
    pub logic_text: crate::logic::message_runtime::LogicText<'a>,
    pub marker_textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'a>,
    pub marker_graphics:
        Option<&'a mut dyn crate::graphics::objective_marker_renderer::MarkerGraphics>,
    /// Same UI announcement state, absent only in the headless application.
    pub announcements: Option<crate::ui::announcements::Announcements>,
    pub placement: Option<crate::ui::fragments::placement_fragment::PlacementCategories>,
    pub announcement_text: Option<crate::ui::announcements::AnnouncementText<'a>>,
    pub events: SimulationEventBus,
    pub net: &'a mut Net,
    pub net_server: &'a mut NetServer,
    pub net_client: Option<&'a mut crate::core::net_client::NetClient>,
    pub planets: &'a mut [Planet],
    pub presets: &'a [SectorPreset],
    pub universe: &'a mut Universe,
    /// ClientLauncher owns the one schematic library; Vars.schematics is null headless.
    pub schematics: Option<&'a mut crate::game::SchematicsLibrary>,
    pub schematic_errors: Option<&'a mut crate::ui::notifications::ErrorMessage>,
    pub registry: &'a ContentRegistry,
    pub settings: &'a mut Settings,
    pub service: Option<&'a mut ActiveGameService>,
    pub achievement: AchievementContext<'a>,
    pub regions: Option<&'a dyn RegionSource>,
    pub blocks: Option<&'a mut crate::graphics::BlockRenderer>,
    pub fog_renderer: Option<&'a mut crate::graphics::fog_renderer::FogRenderer>,
    pub minimap: Option<&'a mut dyn crate::graphics::minimap_renderer::MinimapMutation>,
    pub player_units: &'a mut dyn PlayerUnitResolver,
    /// None is the headless application without Control's local Player.
    /// Its current team is read from frame.players when a listener executes.
    pub local_player_id: Option<EntityId>,
    /// Control.input.selectedUnits: the same live sequence, absent headless.
    pub command_selection: Option<crate::input::CommandSelection>,
    /// Control.input and Renderer retain this same client cutscene state.
    pub cutscene: Option<crate::input::LogicCutscene>,
    pub headless: bool,
    pub effect_viewport: Option<crate::graphics::Viewport>,
}

/// The executing ranged build stays owned by its update stack. The turret
/// tree directory borrows its actual subtype fields during synchronous calls.
#[derive(Clone, Copy)]
pub enum BorrowedRangedState<'a> {
    Turret(&'a crate::world::blocks::defense::turrets::TurretBuild),
    Force {
        broken: &'a bool,
        phase_heat: &'a f32,
        radscl: &'a f32,
    },
}

#[derive(Clone)]
pub struct BorrowedTurretState<'a> {
    pub building: crate::world::BuildingRef,
    pub state: BorrowedRangedState<'a>,
}

/// World, UnitWorld and CombatWorld remain separate canonical field borrows at
/// the caller. Rules/BuildEnvironment are short reborrows of this mutable state;
/// no Rules reference is retained while synchronous listeners mutate GameState.
pub struct UnitFrameContext<'frame, 'services> {
    pub event_owners: super::simulation_events::EventOwners<'frame>,
    pub weather: &'frame mut crate::entities::WeatherWorld,
    pub state: &'frame mut GameState,
    pub paths: &'frame mut WorldPathfinder,
    pub fog: &'frame mut FogControl,
    pub players: &'frame mut PlayerWorld,
    pub effects: &'frame mut EffectSystem,
    pub spawner: &'frame mut WaveSpawner,
    pub unit_physics: &'frame mut crate::asyncs::PhysicsProcess,
    pub services: &'frame mut RuntimeServices<'services>,
    pub detached_turrets: Vec<BorrowedTurretState<'frame>>,
}

impl<'frame, 'services> UnitFrameContext<'frame, 'services> {
    /// Reborrow the active simulation for the synchronous BulletType.create
    /// call. Parent executing turrets remain available to recursive callbacks.
    pub fn with_turret_state<'borrow, T>(
        &'borrow mut self,
        building: crate::world::BuildingRef,
        state: &'borrow crate::world::blocks::defense::turrets::TurretBuild,
        run: impl FnOnce(&mut UnitFrameContext<'borrow, 'services>) -> T,
    ) -> T {
        let mut detached_turrets: Vec<BorrowedTurretState<'borrow>> = self.detached_turrets.clone();
        detached_turrets.push(BorrowedTurretState {
            building,
            state: BorrowedRangedState::Turret(state),
        });
        self.with_ranged_states(detached_turrets, run)
    }

    /// Bullet.absorb may synchronously create a laser fragment. The body is
    /// borrowed mutably by CombatContext while these disjoint ForceBuild
    /// fields remain the original on-stack range and onRemoved state.
    pub fn with_force_state<'borrow, T>(
        &'borrow mut self,
        building: crate::world::BuildingRef,
        broken: &'borrow bool,
        phase_heat: &'borrow f32,
        radscl: &'borrow f32,
        run: impl FnOnce(&mut UnitFrameContext<'borrow, 'services>) -> T,
    ) -> T {
        let mut detached_turrets: Vec<BorrowedTurretState<'borrow>> = self.detached_turrets.clone();
        detached_turrets.push(BorrowedTurretState {
            building,
            state: BorrowedRangedState::Force {
                broken,
                phase_heat,
                radscl,
            },
        });
        self.with_ranged_states(detached_turrets, run)
    }

    fn with_ranged_states<'borrow, T>(
        &'borrow mut self,
        detached_turrets: Vec<BorrowedTurretState<'borrow>>,
        run: impl FnOnce(&mut UnitFrameContext<'borrow, 'services>) -> T,
    ) -> T {
        let mut frame = UnitFrameContext {
            event_owners: self.event_owners.reborrow(),
            weather: &mut *self.weather,
            state: &mut *self.state,
            paths: &mut *self.paths,
            fog: &mut *self.fog,
            players: &mut *self.players,
            effects: &mut *self.effects,
            spawner: &mut *self.spawner,
            unit_physics: &mut *self.unit_physics,
            services: &mut *self.services,
            detached_turrets,
        };
        run(&mut frame)
    }
}

impl UnitFrameContext<'_, '_> {
    pub fn set_player_unit(
        &mut self,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        player: &crate::entities::entity_pool::EntityHandle,
        next: Option<crate::entities::unit_ref::UnitRef>,
    ) -> std::io::Result<()> {
        self.set_player_unit_with_detached(world, units, combat, player, next, None)
    }

    /// Player.unit updates the original receiver before its synchronous event.
    /// Entity readers may supply that same receiver before its owning read returns.
    pub fn set_player_unit_with_detached(
        &mut self,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        player: &crate::entities::entity_pool::EntityHandle,
        next: Option<crate::entities::unit_ref::UnitRef>,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let changed = self
            .players
            .resolve_handle_mut(player)
            .set_unit_with_detached(
                next.clone(),
                world,
                units,
                &self.state.rules.borrow(),
                detached.as_deref_mut(),
            )
            .map_err(std::io::Error::other)?;
        if changed {
            if let Some(reference) = &next {
                let unit = units.resolve_ref(world, reference, detached.as_deref());
                if unit.is_remote() && !self.services.net.client() {
                    let class = crate::io::entity_save::EntityWriter {
                        world,
                        units,
                        registry: self.services.registry,
                        fog: self.state.rules.borrow().fog,
                    }
                    .class_id(unit)?;
                    crate::io::entity_sync::snap_unit_interpolation(
                        units.resolve_ref_mut(world, reference, detached.as_deref_mut()),
                        class,
                        crate::arc::util::Time::millis(),
                    )?;
                }
            }
            self.fire_event(
                world,
                units,
                combat,
                &mut crate::game::event_type::UnitChangeEvent::new(player.clone(), next),
                detached,
                None,
            )?;
        }
        Ok(())
    }

    pub fn check_player_spawn(
        &mut self,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        player: &crate::entities::entity_pool::EntityHandle,
    ) -> std::io::Result<()> {
        if let Some(core) = self
            .players
            .resolve_handle(player)
            .best_core(self.state, world, units)
        {
            crate::world::blocks::storage::CoreBlock::request_spawn(
                world, units, combat, self, &core, player,
            )?;
        }
        Ok(())
    }

    // Source: core/src/mindustry/entities/Effect.java
    /// Invoke Effect.create at the source call site. Delayed effects remain in
    /// the original world Time queue; immediate effects allocate/add now.
    pub fn emit_effect_data(
        &mut self,
        timers: &crate::arc::util::time::DelayQueue<
            crate::entities::simulation_timers::SimulationTask,
        >,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
        data: Option<crate::entities::effect::EffectData>,
        parent: Option<EntityId>,
        parent_transform: Option<crate::entities::comp::ParentTransform>,
    ) -> bool {
        self.emit_effect_data_with_parent(timers, name, x, y, rotation, color, data, parent, |_| {
            parent_transform
        })
    }

    /// Resolve the real parent only when Effect.add executes; visibility and
    /// startDelay checks must not prematurely read the parent object.
    pub fn emit_effect_data_with_parent(
        &mut self,
        timers: &crate::arc::util::time::DelayQueue<
            crate::entities::simulation_timers::SimulationTask,
        >,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
        data: Option<crate::entities::effect::EffectData>,
        parent: Option<EntityId>,
        resolve_parent: impl Fn(EntityId) -> Option<crate::entities::comp::ParentTransform>,
    ) -> bool {
        if self.services.headless {
            return false;
        }
        let effect = self.effects.find_or_register(name, self.services.headless).unwrap().id;
        self.effects.create(
            crate::entities::effect::EffectSpawn {
                effect,
                x,
                y,
                rotation,
                color,
                data,
                parent,
            },
            self.services.effect_viewport.unwrap(),
            false,
            self.services.settings.get_bool_or("effects", true),
            timers,
            resolve_parent,
            |random, sound, x, y, pitch, volume| {
                self.services
                    .logic_sound_at(random, sound, x, y, pitch, volume, true);
            },
        )
    }

    pub fn emit_plain_effect(
        &mut self,
        timers: &crate::arc::util::time::DelayQueue<
            crate::entities::simulation_timers::SimulationTask,
        >,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
    ) -> bool {
        self.emit_effect_data(timers, name, x, y, rotation, color, None, None, None)
    }

    /// Effect.at(Position): a position-only effect has no data or parent object.
    pub fn emit_position_effect(
        &mut self,
        world: &crate::core::World,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
    ) {
        self.emit_plain_effect(&world.timers, name, x, y, rotation, color);
    }

    pub fn recache_building(
        &mut self,
        world: &crate::core::World,
        building: &crate::world::Building,
    ) {
        if !self.services.headless && world.resolve_block(&building.block).draw_cached {
            self.services
                .blocks
                .as_deref_mut()
                .unwrap()
                .recache_building(
                    world.resolve_block(&building.block).building_cache_layer,
                    building.tile_ref(),
                );
        }
    }

    pub fn force_fog_update(&mut self, building: &crate::world::Building, radius: f32) {
        let player_team = self
            .services
            .local_player_id
            .map(|id| self.players.player(id).team);
        let headless = self.services.headless;
        let renderer = &mut self.services.fog_renderer;
        self.fog.force_update(
            building.team,
            crate::game::fog_control::FogEvent::new(
                building.tile_x(),
                building.tile_y(),
                crate::arc::math::Mathf::round(radius),
                building.team,
            ),
            &self.state.rules.borrow(),
            player_team,
            |event| {
                if !headless {
                    renderer.as_deref_mut().unwrap().handle_event(event);
                }
            },
        );
    }
}

/// Stateless dispatch into the canonical ControlBlock implementations.
/// Neither this adapter nor the wire codec owns a second proxy Unit.
pub struct RuntimePlayerUnitResolver;

impl RuntimePlayerUnitResolver {
    pub const fn new() -> Self {
        Self
    }

    pub fn control_block_unit_ref(
        &mut self,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        reference: &crate::world::BuildingRef,
        rules: &crate::game::Rules,
        detached_unit: Option<&mut crate::entities::Unit>,
        detached_building: Option<&mut crate::world::Building>,
    ) -> std::io::Result<Option<crate::entities::unit_ref::UnitRef>> {
        let block_ref = {
            let access = crate::entities::UnitCombatAccess::new(units);
            crate::world::blocks::defense::block_unit_world::resolve_building(
                world,
                &access,
                reference,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            )
            .block
            .clone()
        };
        if world.defense.turrets.is_control_block(&block_ref) {
            return Ok(Some(
                crate::world::blocks::defense::turrets::runtime::TurretRuntime::control_unit_ref_with_detached(
                    world, units, reference, detached_unit, detached_building,
                ),
            ));
        }
        if world
            .logistics
            .definitions
            .get(&block_ref.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::distribution::runtime::LogisticsBlock::Router(_)
                )
            })
        {
            return world
                .router_control_unit_with_detached(
                    units,
                    reference,
                    rules,
                    detached_unit,
                    detached_building,
                )
                .map(Some);
        }
        if world
            .defense
            .blocks
            .get(&block_ref.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(_)
                )
            })
        {
            return Ok(Some(build_turret_control_unit(
                world,
                units,
                reference,
                detached_unit,
                detached_building,
            )));
        }
        Ok(None)
    }

    pub fn controllable_block_unit(
        &mut self,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        building: EntityId,
        rules: &crate::game::Rules,
    ) -> std::io::Result<Option<crate::entities::unit_ref::UnitRef>> {
        let block_ref = world.buildings[&building].block.clone();
        let can_control = if let Some(value) = world.defense.turrets.can_control(&block_ref) {
            value
        } else if world
            .logistics
            .definitions
            .get(&block_ref.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::distribution::runtime::LogisticsBlock::Router(_)
                )
            })
        {
            crate::world::blocks::distribution::router::RouterBuild::can_control(
                world.resolve_block(&block_ref).size,
            )
        } else if world
            .defense
            .blocks
            .get(&block_ref.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(_)
                )
            })
        {
            true
        } else {
            false
        };
        if can_control {
            self.control_block_unit(world, units, building, rules)
        } else {
            Ok(None)
        }
    }
}

fn build_turret_control_unit(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    reference: &crate::world::BuildingRef,
    detached_unit: Option<&mut crate::entities::Unit>,
    detached_building: Option<&mut crate::world::Building>,
) -> crate::entities::UnitRef {
    use crate::world::{
        blocks::defense::runtime::DefenseState,
        building_ref::{BuildingRefTarget, with_building_ref_detached},
    };
    fn bind(
        world: &crate::core::World,
        units: &mut crate::entities::UnitWorld,
        building: &crate::world::Building,
        unit: &crate::entities::UnitRef,
    ) -> crate::entities::UnitRef {
        let proxy = units
            .block_units
            .values_mut()
            .find(|proxy| proxy.unit.reference == *unit)
            .unwrap();
        proxy.tile(building, world.resolve_block(&building.block));
        proxy.unit.team = building.team;
        proxy.unit.dead = building.dead;
        proxy.unit.added = !building.dead
            && world
                .tile_at(building.tile)
                .is_some_and(|tile| tile.build.as_ref() == Some(&building.reference));
        proxy.unit.unit_ref()
    }
    if let Some(building) = detached_building.filter(|building| building.reference == *reference) {
        let unit = units
            .block_units
            .values()
            .find(|proxy| proxy.tile.as_ref() == Some(reference))
            .unwrap()
            .unit
            .unit_ref();
        return bind(world, units, building, &unit);
    }
    with_building_ref_detached(
        world,
        units,
        reference,
        detached_unit,
        |target, world, units, _| {
            let (building, state) = match target {
                BuildingRefTarget::Live(id) => (&world.buildings[&id], &world.defense.states[&id]),
                BuildingRefTarget::Payload(payload) => (
                    &payload.build,
                    payload.defense.as_ref().unwrap().defense.as_ref().unwrap(),
                ),
            };
            let DefenseState::BuildTurret(state) = state else {
                unreachable!()
            };
            bind(world, units, building, &state.unit)
        },
    )
}

impl PlayerUnitResolver for RuntimePlayerUnitResolver {
    fn block_unit_tile(
        &self,
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        unit: &crate::entities::unit_ref::UnitRef,
    ) -> std::io::Result<crate::TilePosition> {
        let building = units.unit_block_building(unit).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "BlockUnit has no bound building",
            )
        })?;
        Ok(world.resolve_building_ref(units, &building, None).tile)
    }

    fn control_block_unit(
        &mut self,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        building: EntityId,
        rules: &crate::game::Rules,
    ) -> std::io::Result<Option<crate::entities::unit_ref::UnitRef>> {
        let reference = world.buildings[&building].object_ref();
        self.control_block_unit_ref(world, units, &reference, rules, None, None)
    }
}

impl RuntimeServices<'_> {
    /// Resolve the generated Sounds registry before reading playback arguments.
    pub fn logic_sound_id(&self, id: i32) -> crate::audio::SoundId {
        self.sound.as_deref().unwrap().logic_sound(id)
    }
    pub fn logic_sound_at(
        &mut self,
        random: &mut crate::arc::math::Rand,
        sound: crate::audio::SoundId,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
        limit: bool,
    ) {
        let listener = self.sound_listener();
        self.sound
            .as_deref_mut()
            .unwrap()
            .logic_at(random, listener, sound, x, y, pitch, volume, limit);
    }
    pub fn logic_sfx_volume(&self) -> f32 {
        self.sound.as_deref().unwrap().logic_sfx_volume()
    }
    pub fn logic_sound_global(
        &mut self,
        random: &mut crate::arc::math::Rand,
        sound: crate::audio::SoundId,
        volume: f32,
        pitch: f32,
        pan: f32,
        limit: bool,
    ) {
        self.sound
            .as_deref_mut()
            .unwrap()
            .logic_global(random, sound, volume, pitch, pan, limit);
    }
    pub fn logic_find_music(&mut self, name: &[u16]) -> Option<crate::audio::MusicId> {
        self.sound
            .as_deref_mut()
            .unwrap()
            .music_control()
            .unwrap()
            .logic_find_music(name)
    }
    pub fn logic_play_music(
        &mut self,
        random: &mut crate::arc::math::Rand,
        music: Option<crate::audio::MusicId>,
        interrupt: bool,
        rule_music_volume: f32,
    ) {
        let volume = self.settings.get_int("musicvol");
        self.sound
            .as_deref_mut()
            .unwrap()
            .music_control()
            .unwrap()
            .logic_music(random, music, interrupt, volume, rule_music_volume);
    }
    fn sound_listener(&self) -> crate::audio::playback::SoundListener {
        if self.headless {
            crate::audio::playback::SoundListener {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                sfx_volume_percent: 0,
                headless: true,
            }
        } else {
            let view = self.effect_viewport.unwrap();
            crate::audio::playback::SoundListener {
                x: view.x,
                y: view.y,
                width: view.width,
                sfx_volume_percent: self.settings.get_int("sfxvol"),
                headless: false,
            }
        }
    }
    pub fn sound_at(
        &mut self,
        random: &mut crate::arc::math::Rand,
        name: &str,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    ) {
        if self.sound.is_some() {
            let listener = self.sound_listener();
            self.sound
                .as_deref_mut()
                .unwrap()
                .at(random, listener, name, x, y, pitch, volume);
        }
    }
    pub fn sound_random_at(
        &mut self,
        random: &mut crate::arc::math::Rand,
        names: &[String],
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    ) {
        if self.sound.is_some() {
            let listener = self.sound_listener();
            self.sound
                .as_deref_mut()
                .unwrap()
                .random_at(random, listener, names, x, y, pitch, volume);
        }
    }
    pub fn play_music(&mut self, music: crate::audio::MusicId, volume: f32, restart: bool) {
        if let Some(sound) = self.sound.as_deref_mut() {
            sound.music(music, volume, restart);
        }
    }
    pub fn sound_global(
        &mut self,
        random: &mut crate::arc::math::Rand,
        name: &str,
        volume: f32,
        pitch: f32,
        pan: f32,
    ) {
        if self.sound.is_some() {
            let listener = self.sound_listener();
            self.sound
                .as_deref_mut()
                .unwrap()
                .global(random, listener, name, volume, pitch, pan);
        }
    }
    pub fn sound_loop_at(&mut self, name: &str, x: f32, y: f32, volume: f32, pitch: f32) {
        if self.sound.is_some() {
            let listener = self.sound_listener();
            self.sound
                .as_deref_mut()
                .unwrap()
                .ambient_loop(listener, name, x, y, volume, pitch);
        }
    }
    pub fn sound_loop_global(&mut self, name: &str, volume: f32, pitch: f32) {
        if self.sound.is_some() {
            let listener = self.sound_listener();
            self.sound
                .as_deref_mut()
                .unwrap()
                .ambient_loop(listener, name, listener.x, listener.y, volume, pitch);
        }
    }
    pub fn new_sound_loop(
        &mut self,
        name: &str,
        base_volume: f32,
    ) -> Option<crate::audio::SoundLoop> {
        self.sound
            .as_deref()
            .map(|sound| crate::audio::SoundLoop::new(sound.sound_id(name), base_volume))
    }
    pub fn update_sound_loop(
        &mut self,
        random: &mut crate::arc::math::Rand,
        state: &mut crate::audio::SoundLoop,
        x: f32,
        y: f32,
        playing: bool,
        volume_scale: f32,
        delta: f32,
    ) {
        if self.sound.is_some() {
            let listener = self.sound_listener();
            self.sound.as_deref_mut().unwrap().update_loop(
                random,
                listener,
                state,
                x,
                y,
                playing,
                volume_scale,
                delta,
            );
        }
    }
    pub fn stop_sound_loop(&mut self, state: &mut crate::audio::SoundLoop) {
        if let Some(sound) = self.sound.as_deref_mut() {
            sound.stop_loop(state);
        }
    }
}
