// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/game/EventType.java
// Source: core/src/mindustry/entities/abilities/UnitSpawnAbility.java
// Source: core/src/mindustry/service/GameService.java
//! Provider for synchronous UnitCreateEvent consumers. Frame-loop and activated
//! service registration are integrated by their owners in the Events window;
//! this file does not replace the remaining application event dispatchers.

use std::io;

pub use super::runtime_context::UnitFrameContext;
use crate::{
    EntityId,
    ai::WorldPathfinder,
    arc::{
        events::{EventContext, EventListener, Events},
        settings::Settings,
    },
    core::World,
    entities::{
        CombatWorld, PlayerWorld, Unit, UnitCombatAccess, UnitWorld,
        comp::bullet_comp::Bullet,
        entity_pool::EntityHandle,
        unit_ref::{UnitRef, find_in_unit},
    },
    game::{
        FogControl, GameState, State, StateChangeEvent,
        event_type::{
            BlockDestroyEvent, BuildingBulletDestroyEvent, PlayEvent, Trigger, UnitCreateEvent,
            UnitDestroyEvent, UnitDrownEvent, WorldLoadEvent,
        },
    },
    net::Net,
    service::{Achievement, AchievementContext, GameService, ServiceRuntime},
    type_::{Planet, SectorPreset},
    world::{
        Building,
        building_ref::{BuildingRef, BuildingRefParts},
    },
};

pub type ActiveGameService = ServiceRuntime<Box<dyn GameService>>;
pub type SimulationEventBus = Events<SimulationEvents>;

pub struct SimulationEvents;
impl EventContext for SimulationEvents {
    type Context<'a> = SimulationEventContext<'a>;
    type Error = io::Error;
}

pub struct CombatEventScope<'a> {
    pub combat: &'a mut CombatWorld,
    pub detached_bullet: Option<&'a mut Bullet>,
}

/// Bodies suspended in an outer synchronous callback. The directory borrows
/// their original allocations only for the duration of the nested invocation.
#[derive(Default)]
pub struct EventOwners<'a> {
    pub units: Vec<&'a mut Unit>,
    pub buildings: Vec<&'a mut Building>,
    pub bullets: Vec<&'a mut Bullet>,
}

impl EventOwners<'_> {
    pub fn reborrow(&mut self) -> EventOwners<'_> {
        EventOwners {
            units: self.units.iter_mut().map(|body| &mut **body).collect(),
            buildings: self.buildings.iter_mut().map(|body| &mut **body).collect(),
            bullets: self.bullets.iter_mut().map(|body| &mut **body).collect(),
        }
    }

    fn with_unit_target<R>(
        mut self,
        reference: Option<&UnitRef>,
        run: impl FnOnce(Option<&mut Unit>, EventOwners<'_>) -> R,
    ) -> R {
        if let Some(index) = self
            .units
            .iter()
            .position(|body| reference.is_some_and(|reference| body.reference == *reference))
        {
            let target = self.units.remove(index);
            return run(Some(target), self);
        }
        // PayloadRef contains only a UnitRef. Its body remains in UnitWorld,
        // so it never needs to be removed from an ancestor payload sequence.
        run(None, self)
    }
}

/// The original frame owners that native event readers do not otherwise use.
/// Script actions reborrow these alongside the event's world and entities; no
/// action is queued and no replacement simulation is constructed.
pub struct ScriptEventActions<'a> {
    pub effects: &'a mut crate::entities::effect::EffectSystem,
    pub unit_physics: &'a mut crate::asyncs::PhysicsProcess,
    pub net_server: &'a mut crate::core::net_server::NetServer,
    pub net_client: Option<&'a mut crate::core::net_client::NetClient>,
    pub universe: &'a mut crate::game::Universe,
    pub schematics: Option<&'a mut crate::game::SchematicsLibrary>,
    pub schematic_errors: Option<&'a mut crate::ui::notifications::ErrorMessage>,
    pub logic_text: crate::logic::message_runtime::LogicText<'a>,
    pub marker_textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'a>,
    pub marker_graphics:
        Option<&'a mut dyn crate::graphics::objective_marker_renderer::MarkerGraphics>,
    pub announcements: Option<crate::ui::announcements::Announcements>,
    pub placement: Option<crate::ui::fragments::placement_fragment::PlacementCategories>,
    pub announcement_text: Option<crate::ui::announcements::AnnouncementText<'a>>,
    pub fog_renderer: Option<&'a mut crate::graphics::fog_renderer::FogRenderer>,
    pub player_units: &'a mut dyn crate::io::player_serialization::PlayerUnitResolver,
    pub command_selection: Option<crate::input::CommandSelection>,
    pub cutscene: Option<crate::input::LogicCutscene>,
    pub regions: Option<&'a dyn crate::graphics::draw::RegionSource>,
    pub effect_viewport: Option<crate::graphics::Viewport>,
}

impl ScriptEventActions<'_> {
    pub fn reborrow(&mut self) -> ScriptEventActions<'_> {
        ScriptEventActions {
            effects: &mut *self.effects,
            unit_physics: &mut *self.unit_physics,
            net_server: &mut *self.net_server,
            net_client: self.net_client.as_deref_mut(),
            universe: &mut *self.universe,
            schematics: self.schematics.as_deref_mut(),
            schematic_errors: self.schematic_errors.as_deref_mut(),
            logic_text: self.logic_text,
            marker_textures: self.marker_textures,
            marker_graphics: self.marker_graphics.as_mut().map(|host| {
                &mut **host as &mut dyn crate::graphics::objective_marker_renderer::MarkerGraphics
            }),
            announcements: self.announcements.clone(),
            placement: self.placement.clone(),
            announcement_text: self.announcement_text,
            fog_renderer: self.fog_renderer.as_deref_mut(),
            player_units: &mut *self.player_units,
            command_selection: self.command_selection.clone(),
            cutscene: self.cutscene.clone(),
            regions: self.regions,
            effect_viewport: self.effect_viewport,
        }
    }
}
impl CombatEventScope<'_> {
    pub fn bullet(&self, reference: &EntityHandle) -> &Bullet {
        if let Some(bullet) = &self.detached_bullet {
            if bullet.identity.ptr_eq(reference) {
                return bullet;
            }
        }
        self.combat.captured_bullet_ref(reference)
    }
}

/// Borrowed native Control implementation; invoked at its actual Events listener slot.
pub trait ControlEventHandler {
    fn handle(&mut self, scope: ControlEventScope<'_>, hosting: bool) -> io::Result<()>;
}
pub struct ControlEventScope<'a> {
    pub actions: ScriptEventActions<'a>,
    pub event_owners: EventOwners<'a>,
    pub weather: &'a mut crate::entities::WeatherWorld,
    pub scripts: crate::modding::console_event_host::ScriptEventScope<'a>,
    pub sound: Option<&'a mut dyn crate::audio::playback::SoundPlayback>,
    pub render: TileRenderContext<'a>,
    pub events: &'a SimulationEventBus,
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub combat: &'a mut CombatWorld,
    pub state: &'a mut GameState,
    pub spawner: &'a mut crate::ai::WaveSpawner,
    pub paths: &'a mut WorldPathfinder,
    pub fog: &'a mut FogControl,
    pub players: &'a mut PlayerWorld,
    pub local_player_id: EntityId,
    pub planets: &'a mut [Planet],
    pub presets: &'a [SectorPreset],
    pub net: &'a mut Net,
    pub settings: &'a mut Settings,
    pub service: Option<&'a mut ActiveGameService>,
    pub achievement: AchievementContext<'a>,
    pub detached_turrets: Vec<super::runtime_context::BorrowedTurretState<'a>>,
}
pub fn register_native_control(events: &SimulationEventBus) {
    events.run(Trigger::NewGame, |events, context| {
        dispatch_control(events, context, false)
    });
    events.on(&EventListener::<
        SimulationEvents,
        crate::game::event_type::HostEvent,
    >::new(|events, context, _| {
        dispatch_control(events, context, true)
    }));
    events.on(&EventListener::<
        SimulationEvents,
        crate::game::event_type::HostEvent,
    >::new(|events, context, _| {
        context.set_state(events, crate::game::State::Playing)
    }));
}
fn dispatch_control(
    events: &SimulationEventBus,
    context: &mut SimulationEventContext<'_>,
    hosting: bool,
) -> io::Result<()> {
    let CombatEventScope {
        combat,
        detached_bullet,
    } = context.combat.as_mut().unwrap();
    context.control.as_deref_mut().unwrap().handle(
        ControlEventScope {
            actions: context.actions.reborrow(),
            event_owners: EventOwners {
                units: context
                    .detached_units
                    .iter_mut()
                    .map(|body| &mut **body)
                    .collect(),
                buildings: context
                    .detached_buildings
                    .iter_mut()
                    .map(|body| &mut **body)
                    .collect(),
                bullets: context
                    .detached_bullets
                    .iter_mut()
                    .map(|body| &mut **body)
                    .chain(detached_bullet.iter_mut().map(|body| &mut **body))
                    .collect(),
            },
            weather: &mut *context.weather,
            scripts: context.scripts.reborrow(),
            sound: context
                .sound
                .as_mut()
                .map(|sound| &mut **sound as &mut dyn crate::audio::playback::SoundPlayback),
            render: context.render.as_mut().unwrap().reborrow(),
            events,
            world: context.world,
            units: context.units.world,
            combat,
            state: context.state,
            paths: context.paths,
            spawner: context.spawner,
            fog: context.fog,
            players: context.players,
            local_player_id: context.local_player_id.unwrap(),
            planets: context.planets,
            presets: context.presets,
            net: context.net,
            settings: context.settings,
            service: context.service.as_deref_mut(),
            achievement: AchievementContext {
                console_shown: context.achievement.console_shown,
                username: context.achievement.username,
            },
            detached_turrets: context.detached_turrets.clone(),
        },
        hosting,
    )
}

/// All objects here remain in their canonical owning slots or are the actual
/// detached objects being updated/created. The vectors contain only borrowed owners.
pub trait GameOverSaveHandler {
    fn save(&mut self, context: &mut SimulationEventContext<'_>) -> io::Result<()>;
}

pub struct SimulationEventContext<'a> {
    pub game_over_save: Option<&'a mut dyn GameOverSaveHandler>,
    pub actions: ScriptEventActions<'a>,
    pub weather: &'a mut crate::entities::WeatherWorld,
    pub scripts: crate::modding::console_event_host::ScriptEventScope<'a>,
    pub sound: Option<&'a mut dyn crate::audio::playback::SoundPlayback>,
    pub universe_draw: Option<&'a mut dyn crate::graphics::g3d::UniverseDrawHost>,
    pub render: Option<TileRenderContext<'a>>,
    pub control: Option<&'a mut dyn ControlEventHandler>,
    pub capture: Option<&'a mut dyn super::campaign_capture::CaptureEventHandler>,
    pub world: &'a mut World,
    pub units: UnitCombatAccess<'a>,
    pub combat: Option<CombatEventScope<'a>>,
    pub state: &'a mut GameState,
    pub spawner: &'a mut crate::ai::WaveSpawner,
    pub paths: &'a mut WorldPathfinder,
    pub fog: &'a mut FogControl,
    pub players: &'a mut PlayerWorld,
    pub local_player_id: Option<EntityId>,
    pub planets: &'a mut [Planet],
    pub presets: &'a [SectorPreset],
    pub net: &'a mut Net,
    pub settings: &'a mut Settings,
    pub service: Option<&'a mut ActiveGameService>,
    pub achievement: AchievementContext<'a>,
    pub detached_units: Vec<&'a mut Unit>,
    pub detached_buildings: Vec<&'a mut Building>,
    pub detached_bullets: Vec<&'a mut Bullet>,
    pub detached_turrets: Vec<super::runtime_context::BorrowedTurretState<'a>>,
}

impl SimulationEventContext<'_> {
    pub fn with_unit_action_frame<R>(
        &mut self,
        events: &SimulationEventBus,
        reference: &UnitRef,
        run: impl FnOnce(
            &mut World,
            &mut UnitCombatAccess<'_>,
            &mut CombatWorld,
            &mut UnitFrameContext<'_, '_>,
            Option<&mut Unit>,
        ) -> R,
    ) -> R {
        self.with_action_frame(events, Some(reference), run)
    }

    pub fn with_world_action_frame<R>(
        &mut self,
        events: &SimulationEventBus,
        run: impl FnOnce(
            &mut World,
            &mut UnitCombatAccess<'_>,
            &mut CombatWorld,
            &mut UnitFrameContext<'_, '_>,
        ) -> R,
    ) -> R {
        self.with_action_frame(events, None, |world, units, combat, frame, _| {
            run(world, units, combat, frame)
        })
    }

    fn with_action_frame<R>(
        &mut self,
        events: &SimulationEventBus,
        reference: Option<&UnitRef>,
        run: impl FnOnce(
            &mut World,
            &mut UnitCombatAccess<'_>,
            &mut CombatWorld,
            &mut UnitFrameContext<'_, '_>,
            Option<&mut Unit>,
        ) -> R,
    ) -> R {
        let CombatEventScope {
            combat,
            detached_bullet,
        } = self.combat.as_mut().unwrap();
        let owners = EventOwners {
            units: self
                .detached_units
                .iter_mut()
                .map(|body| &mut **body)
                .collect(),
            buildings: self
                .detached_buildings
                .iter_mut()
                .map(|body| &mut **body)
                .collect(),
            bullets: self
                .detached_bullets
                .iter_mut()
                .map(|body| &mut **body)
                .chain(detached_bullet.iter_mut().map(|body| &mut **body))
                .collect(),
        };
        owners.with_unit_target(reference, |detached, event_owners| {
            let actions = &mut self.actions;
            let (blocks, minimap) = match self.render.as_mut() {
                Some(render) => (
                    Some(&mut *render.blocks),
                    Some(&mut *render.minimap as &mut dyn crate::graphics::minimap_renderer::MinimapMutation),
                ),
                None => (None, None),
            };
            let mut services = super::runtime_context::RuntimeServices {
                script_events: self.scripts.events.clone(),
                script_tech_tree: self.scripts.tech_tree,
                script_mouse_world: self.scripts.mouse_world,
                sound: self
                    .sound
                    .as_mut()
                    .map(|host| &mut **host as &mut dyn crate::audio::playback::SoundPlayback),
                logic_text: actions.logic_text,
                marker_textures: actions.marker_textures,
                marker_graphics: actions.marker_graphics.as_mut().map(|host| {
                    &mut **host
                        as &mut dyn crate::graphics::objective_marker_renderer::MarkerGraphics
                }),
                announcements: actions.announcements.clone(),
                placement: actions.placement.clone(),
                announcement_text: actions.announcement_text,
                events: events.clone(),
                net: &mut *self.net,
                net_server: &mut *actions.net_server,
                net_client: actions.net_client.as_deref_mut(),
                planets: &mut *self.planets,
                presets: self.presets,
                universe: &mut *actions.universe,
                schematics: actions.schematics.as_deref_mut(),
                schematic_errors: actions.schematic_errors.as_deref_mut(),
                registry: self.scripts.registry,
                settings: &mut *self.settings,
                service: self.service.as_deref_mut(),
                achievement: AchievementContext {
                    console_shown: self.achievement.console_shown,
                    username: self.achievement.username,
                },
                regions: actions.regions,
                blocks,
                fog_renderer: actions.fog_renderer.as_deref_mut(),
                minimap,
                player_units: &mut *actions.player_units,
                local_player_id: self.local_player_id,
                command_selection: actions.command_selection.clone(),
                cutscene: actions.cutscene.clone(),
                headless: self.scripts.headless,
                effect_viewport: actions.effect_viewport,
            };
            let mut frame = UnitFrameContext {
                event_owners: event_owners,
                weather: &mut *self.weather,
                state: &mut *self.state,
                paths: &mut *self.paths,
                fog: &mut *self.fog,
                players: &mut *self.players,
                effects: &mut *actions.effects,
                spawner: &mut *self.spawner,
                unit_physics: &mut *actions.unit_physics,
                services: &mut services,
                detached_turrets: self.detached_turrets.clone(),
            };
            run(self.world, &mut self.units, combat, &mut frame, detached)
        })
    }

    pub fn set_state(&mut self, events: &SimulationEventBus, next: State) -> io::Result<()> {
        let previous = self.state.get_state();
        if previous == next {
            return Ok(());
        }
        events.fire(self, &mut StateChangeEvent::new(previous, next))?;
        self.state.set_state_value(next);
        Ok(())
    }

    pub fn bullet(&self, reference: &EntityHandle) -> &Bullet {
        if let Some(bullet) = self
            .detached_bullets
            .iter()
            .find(|bullet| bullet.identity.ptr_eq(reference))
        {
            return bullet;
        }
        self.combat.as_ref().unwrap().bullet(reference)
    }

    pub fn unit(&self, reference: &UnitRef) -> &Unit {
        resolve_unit(self.world, &self.units, &self.detached_units, reference)
    }

    pub fn building(&self, reference: &BuildingRef) -> &Building {
        let buildings: Vec<&Building> = self
            .detached_buildings
            .iter()
            .map(|building| &**building)
            .collect();
        let units: Vec<&Unit> = self.detached_units.iter().map(|unit| &**unit).collect();
        BuildingRefParts {
            buildings: &self.world.buildings,
            retired_buildings: &self.world.retired_buildings,
            payloads: &self.world.payloads.states,
            units: &self.units.units,
            block_units: &self.units.block_units,
            retired_units: &self.units.retired_units,
        }
        .resolve(reference, &buildings, &units, &[])
    }
    pub fn building_mut(&mut self, reference: &BuildingRef) -> &mut Building {
        for building in &mut self.detached_buildings {
            if building.reference == *reference {
                return &mut **building;
            }
        }
        self.world
            .resolve_building_ref_mut(self.units.world, reference, None)
    }
}

fn resolve_unit<'a>(
    world: &'a World,
    units: &'a UnitCombatAccess<'_>,
    detached: &'a [&mut Unit],
    reference: &UnitRef,
) -> &'a Unit {
    for unit in detached {
        if let Some(found) = find_in_unit(unit, reference) {
            return found;
        }
    }
    units.resolve_ref(world, reference, None)
}

/// Both simulation callers expose the same canonical owning parts: the complete
/// UnitWorld and an already split combat borrow. This operation creates no store.
pub trait SimulationUnitStore {
    fn event_access(&mut self) -> UnitCombatAccess<'_>;
}
impl SimulationUnitStore for UnitWorld {
    fn event_access(&mut self) -> UnitCombatAccess<'_> {
        UnitCombatAccess::new(self)
    }
}
impl SimulationUnitStore for UnitCombatAccess<'_> {
    fn event_access(&mut self) -> UnitCombatAccess<'_> {
        self.reborrow()
    }
}

impl UnitFrameContext<'_, '_> {
    pub fn with_script_event_context<R>(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        run: impl FnOnce(&SimulationEventBus, &mut SimulationEventContext<'_>) -> R,
    ) -> R {
        self.with_event_context(
            world,
            units,
            Some(CombatEventScope {
                combat,
                detached_bullet: None,
            }),
            Vec::new(),
            Vec::new(),
            run,
        )
    }

    pub fn set_state<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        combat: &mut CombatWorld,
        next: State,
    ) -> io::Result<()> {
        self.with_event_context(
            world,
            units,
            Some(CombatEventScope {
                combat,
                detached_bullet: None,
            }),
            Vec::new(),
            Vec::new(),
            |events, context| context.set_state(events, next),
        )
    }

    /// Called after create_detached and its source initializers, before the
    /// server add. The result must propagate before any add or notify operation.
    pub fn fire_unit_create<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        combat: &mut CombatWorld,
        newborn: &mut Unit,
        owner: Option<&mut Unit>,
        spawner_building: Option<&mut Building>,
    ) -> io::Result<()> {
        let mut event = UnitCreateEvent::new(
            newborn.unit_ref(),
            spawner_building
                .as_ref()
                .map(|building| building.object_ref()),
            owner.as_ref().map(|unit| unit.unit_ref()),
        );
        let mut detached_units = vec![newborn];
        if let Some(owner) = owner {
            detached_units.push(owner);
        }
        self.with_event_context(
            world,
            units,
            Some(CombatEventScope {
                combat,
                detached_bullet: None,
            }),
            detached_units,
            spawner_building.into_iter().collect(),
            |events, context| events.fire(context, &mut event),
        )
    }

    /// Factories and assemblers fire after the new object has entered its real
    /// payload/unit owning slot. These references resolve without taking it out.
    pub fn fire_unit_create_refs<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        combat: &mut CombatWorld,
        unit: UnitRef,
        spawner: Option<BuildingRef>,
        spawner_unit: Option<UnitRef>,
    ) -> io::Result<()> {
        let mut event = UnitCreateEvent::new(unit, spawner, spawner_unit);
        self.fire_event(world, units, combat, &mut event, None, None)
    }

    pub fn fire_event<U: SimulationUnitStore + ?Sized, E: 'static>(
        &mut self,
        world: &mut World,
        units: &mut U,
        combat: &mut CombatWorld,
        event: &mut E,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        self.with_event_context(
            world,
            units,
            Some(CombatEventScope {
                combat,
                detached_bullet: None,
            }),
            detached_unit.into_iter().collect(),
            detached_building.into_iter().collect(),
            |events, context| events.fire(context, event),
        )
    }

    pub fn fire_combat_event<U: SimulationUnitStore + ?Sized, E: 'static>(
        &mut self,
        world: &mut World,
        units: &mut U,
        combat: &mut CombatWorld,
        event: &mut E,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
        detached_bullet: Option<&mut Bullet>,
    ) -> io::Result<()> {
        self.with_event_context(
            world,
            units,
            Some(CombatEventScope {
                combat,
                detached_bullet,
            }),
            detached_unit.into_iter().collect(),
            detached_building.into_iter().collect(),
            |events, context| events.fire(context, event),
        )
    }

    pub fn fire_combat_trigger<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        combat: &mut CombatWorld,
        trigger: Trigger,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        self.with_event_context(
            world,
            units,
            Some(CombatEventScope {
                combat,
                detached_bullet: None,
            }),
            detached_unit.into_iter().collect(),
            detached_building.into_iter().collect(),
            |events, context| events.fire_trigger(context, trigger),
        )
    }

    pub fn fire_trigger<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        combat: &mut CombatWorld,
        trigger: Trigger,
    ) -> io::Result<()> {
        self.fire_trigger_with_detached(world, units, combat, trigger, None, None)
    }

    pub fn fire_trigger_with_detached<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        combat: &mut CombatWorld,
        trigger: Trigger,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        self.fire_trigger_with_detached_units(
            world,
            units,
            combat,
            trigger,
            detached_unit.into_iter().collect(),
            detached_building,
        )
    }

    pub fn fire_trigger_with_detached_units<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        combat: &mut CombatWorld,
        trigger: Trigger,
        detached_units: Vec<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        self.with_event_context(
            world,
            units,
            Some(CombatEventScope {
                combat,
                detached_bullet: None,
            }),
            detached_units,
            detached_building.into_iter().collect(),
            |events, context| events.fire_trigger(context, trigger),
        )
    }

    pub fn fire_game_over<'a>(
        &'a mut self,
        world: &'a mut World,
        units: &'a mut UnitWorld,
        combat: &'a mut CombatWorld,
        event: &mut crate::game::event_type::GameOverEvent,
        save: Option<&'a mut dyn GameOverSaveHandler>,
    ) -> io::Result<()> {
        self.with_event_context(
            world, units, Some(CombatEventScope { combat, detached_bullet: None }),
            Vec::new(), Vec::new(), |events, context| {
                context.game_over_save = save;
                events.fire(context, event)
            },
        )
    }

    fn with_event_context<'a, U: SimulationUnitStore + ?Sized, R>(
        &'a mut self,
        world: &'a mut World,
        units: &'a mut U,
        combat: Option<CombatEventScope<'a>>,
        detached_units: Vec<&'a mut Unit>,
        detached_buildings: Vec<&'a mut Building>,
        fire: impl FnOnce(&SimulationEventBus, &mut SimulationEventContext<'a>) -> R,
    ) -> R {
        let events = self.services.events.clone();
        let ancestors = self.event_owners.reborrow();
        let mut detached_units = detached_units;
        detached_units.extend(ancestors.units);
        let mut detached_buildings = detached_buildings;
        detached_buildings.extend(ancestors.buildings);
        let mut context = SimulationEventContext {
            game_over_save: None,
            detached_bullets: ancestors.bullets,
            actions: ScriptEventActions {
                effects: &mut *self.effects,
                unit_physics: &mut *self.unit_physics,
                net_server: &mut *self.services.net_server,
                net_client: self.services.net_client.as_deref_mut(),
                universe: &mut *self.services.universe,
                schematics: self.services.schematics.as_deref_mut(),
                schematic_errors: self.services.schematic_errors.as_deref_mut(),
                logic_text: self.services.logic_text,
                marker_textures: self.services.marker_textures,
                marker_graphics: self.services.marker_graphics.as_mut().map(|host| {
                    &mut **host
                        as &mut dyn crate::graphics::objective_marker_renderer::MarkerGraphics
                }),
                announcements: self.services.announcements.clone(),
                placement: self.services.placement.clone(),
                announcement_text: self.services.announcement_text,
                fog_renderer: self.services.fog_renderer.as_deref_mut(),
                player_units: &mut *self.services.player_units,
                command_selection: self.services.command_selection.clone(),
                cutscene: self.services.cutscene.clone(),
                regions: self.services.regions,
                effect_viewport: self.services.effect_viewport,
            },
            weather: &mut *self.weather,
            scripts: crate::modding::console_event_host::ScriptEventScope {
                registry: self.services.registry,
                tech_tree: self.services.script_tech_tree,
                bundle: self.services.logic_text.bundle,
                mouse_world: self.services.script_mouse_world,
                headless: self.services.headless,
                events: self.services.script_events.clone(),
            },
            sound: self
                .services
                .sound
                .as_mut()
                .map(|sound| &mut **sound as &mut dyn crate::audio::playback::SoundPlayback),
            universe_draw: None,
            render: if self.services.headless {
                None
            } else {
                Some(TileRenderContext {
                    blocks: self.services.blocks.as_deref_mut().unwrap(),
                    minimap: self.services.minimap.as_deref_mut().unwrap(),
                    regions: self.services.regions.unwrap(),
                    viewport: self.services.effect_viewport.unwrap(),
                })
            },
            control: None,
            capture: None,
            world,
            units: units.event_access(),
            combat,
            state: &mut *self.state,
            paths: &mut *self.paths,
            spawner: &mut *self.spawner,
            fog: &mut *self.fog,
            players: &mut *self.players,
            local_player_id: self.services.local_player_id,
            planets: &mut *self.services.planets,
            presets: self.services.presets,
            net: &mut *self.services.net,
            settings: &mut *self.services.settings,
            service: self.services.service.as_deref_mut(),
            achievement: AchievementContext {
                console_shown: self.services.achievement.console_shown,
                username: self.services.achievement.username,
            },
            detached_units,
            detached_buildings,
            detached_turrets: self.detached_turrets.clone(),
        };
        fire(&events, &mut context)
    }
}

/// The two Logic BlockBuildEnd listeners retain their original registration
/// order. Later service and UI listeners observe completed plans/stat updates.
pub fn register_logic_block_built(events: &SimulationEventBus) {
    use crate::game::event_type::BlockBuildEndEvent;
    events.on(&EventListener::<SimulationEvents, BlockBuildEndEvent>::new(
        |_, context, event| {
            if !event.breaking() {
                crate::game::building_events::check_overlapping_plans(
                    context.world,
                    context.state,
                    event.team(),
                    &event.tile(),
                );
                if event.team() == context.state.rules.borrow().default_team {
                    let block = context.world.resolve_tile(&event.tile()).block.clone();
                    let count = context
                        .state
                        .stats
                        .placed_block_count
                        .entry(block)
                        .or_default();
                    *count = count.wrapping_add(1);
                }
            }
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, BlockBuildEndEvent>::new(
        |_, context, event| {
            let own_team = event.team() == context.state.rules.borrow().default_team
                || event.unit().as_ref().is_some_and(|unit| {
                    context.unit(unit).team == context.state.rules.borrow().default_team
                });
            if own_team {
                let count = if event.breaking() {
                    &mut context.state.stats.buildings_deconstructed
                } else {
                    &mut context.state.stats.buildings_built
                };
                *count = count.wrapping_add(1);
                if context.state.is_campaign() && !context.net.client() {
                    let planet = context.state.get_planet() as usize;
                    let stats = context.planets[planet]
                        .stat_parent
                        .map_or(planet, |parent| parent as usize);
                    let block = context.world.resolve_tile(&event.tile()).block.clone();
                    let counts = if event.breaking() {
                        &mut context.planets[stats]
                            .campaign_stats
                            .buildings_deconstructed
                    } else {
                        &mut context.planets[stats].campaign_stats.buildings_built
                    };
                    let count = counts.entry(block).or_default();
                    *count = count.wrapping_add(1);
                }
            }
            Ok(())
        },
    ));
}

/// First Logic BlockDestroyEvent listener; addPlan sees the still-live source tile.
pub fn register_logic_block_destroyed_ghost(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, BlockDestroyEvent>::new(
        |_, context, event| {
            let legacy_launch_pads = context.state.is_campaign()
                && context.planets[context.state.get_planet() as usize]
                    .campaign_rules
                    .legacy_launch_pads;
            let visibility = super::logic::build_visibility_for(
                context.world,
                context.state,
                legacy_launch_pads,
            );
            let environment = crate::world::build::BuildEnvironment {
                state: context.state,
                fog: context.fog,
                visibility: &visibility,
                advanced_launch_pad_unlocked: super::logic::advanced_launch_pad_unlocked_for(
                    context.world,
                    context.state,
                    context.net.client(),
                ),
                sun_id: crate::content::Planets::SUN,
            };
            let detached_buildings: Vec<&Building> = context
                .detached_buildings
                .iter()
                .map(|building| &**building)
                .collect();
            let detached_units: Vec<&Unit> =
                context.detached_units.iter().map(|unit| &**unit).collect();
            crate::game::building_events::record_ghost_plan(
                context.world,
                &environment,
                context.units.world,
                &event.tile(),
                &detached_buildings,
                &detached_units,
            )
            .map_err(io::Error::other)
        },
    ));
}

/// Third Logic BlockDestroyEvent listener. The AI-core app-post listener is
/// registered between this and the ghost-plan listener by the application owner.
pub fn register_logic_block_destroyed_stats(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, BlockDestroyEvent>::new(
        |_, context, event| {
            let team = event
                .tile()
                .building_ref(context.world)
                .map_or(crate::game::team::DERELICT, |reference| {
                    context.building(reference).team
                });
            let block = event.tile().block(context.world);
            crate::game::building_events::record_destroyed_stats(
                context.state,
                context.planets,
                context.net.client(),
                team,
                &block,
            );
            Ok(())
        },
    ));
}

pub fn register_service_block_destroyed(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, BlockDestroyEvent>::new(
        |_, context, event| {
            let player_team = context
                .players
                .player(context.local_player_id.unwrap())
                .team;
            let team = event
                .tile()
                .building_ref(context.world)
                .map_or(crate::game::team::DERELICT, |reference| {
                    context.building(reference).team
                });
            context.service.as_deref_mut().unwrap().block_destroyed(
                context.state,
                player_team,
                team,
            );
            Ok(())
        },
    ));
}

pub fn register_service_building_bullet_destroyed(events: &SimulationEventBus) {
    events.on(
        &EventListener::<SimulationEvents, BuildingBulletDestroyEvent>::new(|_, context, event| {
            if !context.state.is_campaign() {
                return Ok(());
            }
            let building = context.building(event.build().as_ref().unwrap());
            if building.block != context.world.block_ref(crate::content::Blocks::SCATTER)
                || building.team != context.state.rules.borrow().wave_team
            {
                return Ok(());
            }
            let bullet = context.bullet(event.bullet().as_ref().unwrap());
            let Some(owner) = &bullet.owner_unit else {
                return Ok(());
            };
            let owner = context.unit(owner);
            if owner.type_ref()
                == context
                    .units
                    .unit_types
                    .builtin_ref(crate::content::UnitTypes::FLARE)
                && owner.team
                    == context
                        .players
                        .player(context.local_player_id.unwrap())
                        .team
            {
                context
                    .service
                    .as_deref_mut()
                    .unwrap()
                    .complete(Achievement::DestroyScatterFlare, &context.achievement);
            }
            Ok(())
        }),
    );
}

/// Only the actual GameService trigger registrations are installed here.
pub fn register_service_triggers(events: &SimulationEventBus) {
    for trigger in [
        Trigger::OpenConsole,
        Trigger::OpenWiki,
        Trigger::ImportMod,
        Trigger::ExclusionDeath,
        Trigger::EnablePixelation,
        Trigger::UnitCommandAttack,
        Trigger::UnitCommandBoost,
        Trigger::ImpactPower,
        Trigger::FlameAmmo,
        Trigger::TurretCool,
        Trigger::SuicideBomb,
        Trigger::BlastGenerator,
        Trigger::ForceProjectorBreak,
        Trigger::NeoplasmReact,
        Trigger::ShockwaveTowerUse,
        Trigger::Shock,
        Trigger::BlastFreeze,
        Trigger::ThoriumReactorOverheat,
    ] {
        events.run(trigger, move |_, context| {
            context.service.as_deref_mut().unwrap().trigger(
                trigger,
                context.state,
                &context.achievement,
            );
            Ok(())
        });
    }
}

/// Universe is constructed before Logic and observes the captured sector before
/// Logic's capture listener clears the enemy base and rewrites the terrain.
pub fn register_universe_sector_capture(events: &SimulationEventBus) {
    events.on(&EventListener::<
        SimulationEvents,
        crate::game::event_type::SectorCaptureEvent,
    >::new(|_, context, _| {
        if !context.net.client() && context.state.is_campaign() {
            context.planets[context.state.get_planet() as usize]
                .update_base_coverage(context.state, context.presets);
        }
        Ok(())
    }));
}

/// The Logic constructor's actual WorldLoadEvent listener: campaign rules and
/// settings persistence. Other world-load subscribers register their own callbacks.
pub fn register_logic_world_loaded(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, WorldLoadEvent>::new(
        |_, context, _| {
            crate::content::runtime_context::world_loaded_state(
                context.state,
                context.planets,
                context.settings,
            )
        },
    ));
}

/// Logic.java:128-132. The server broadcasts each unlock before Control can unlock descendants.
pub fn register_logic_unlock(events: &SimulationEventBus) {
    use crate::game::event_type::UnlockEvent;
    use crate::net::{rpc::RpcPacket, rpc_schema::RpcId};

    events.on(&EventListener::<SimulationEvents, UnlockEvent>::new(
        |_, context, event| {
            if context.net.server() {
                let content = event.content().public_key();
                context.net.send_rpc(&RpcPacket::new(RpcId::Researched, |out| {
                    crate::io::type_io::write_content(out, content.content_type, content.id)
                })?)?;
            }
            Ok(())
        },
    ));
}

pub fn register_logic_play(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, PlayEvent>::new(
        |_, context, _| {
            // Seq.copy retains the same WeatherEntry objects, and only its order is shuffled.
            let mut weather_indexes: Vec<_> =
                (0..context.state.rules.borrow().weather.len()).collect();
            for index in (1..weather_indexes.len()).rev() {
                let other = context.world.rng.random_int_max(index as i32) as usize;
                weather_indexes.swap(index, other);
            }
            let mut sum = 0.0;
            for index in weather_indexes {
                let mut rules = context.state.rules.borrow_mut();
                let weather = &mut rules.weather[index];
                weather.cooldown = sum + context.world.rng.random_max(weather.max_frequency);
                sum += weather.cooldown;
            }
            context.state.tick = 0.0;
            Ok(())
        },
    ));
}

/// Logic registers this listener during construction, before activated service listeners.
pub fn register_logic_unit_created(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, UnitCreateEvent>::new(
        |_, context, event| {
            let (team, unit_type) = {
                let unit = context.unit(&event.unit());
                (unit.team, unit.type_id())
            };
            if team == context.state.rules.borrow().default_team {
                context.state.stats.units_created =
                    context.state.stats.units_created.wrapping_add(1);
                if context.state.is_campaign() && !context.net.client() {
                    let planet = context.state.get_planet() as usize;
                    let stats = context.planets[planet]
                        .stat_parent
                        .map_or(planet, |parent| parent as usize);
                    let count = context.planets[stats]
                        .campaign_stats
                        .units_produced
                        .entry(unit_type)
                        .or_default();
                    *count = count.wrapping_add(1);
                }
            }
            Ok(())
        },
    ));
}

/// Logic's UnitDestroyEvent listener precedes its UnitCreateEvent registration.
pub fn register_logic_unit_destroyed(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, UnitDestroyEvent>::new(
        |_, context, event| {
            let (team, unit_type) = {
                let unit = context.unit(&event.unit());
                (unit.team, unit.type_id())
            };
            if team != context.state.rules.borrow().default_team {
                context.state.stats.enemy_units_destroyed =
                    context.state.stats.enemy_units_destroyed.wrapping_add(1);
            }
            if context.state.is_campaign() && !context.net.client() {
                let planet = context.state.get_planet() as usize;
                let stats = context.planets[planet]
                    .stat_parent
                    .map_or(planet, |parent| parent as usize);
                let counts = if team != context.state.rules.borrow().default_team {
                    &mut context.planets[stats].campaign_stats.enemy_units_destroyed
                } else {
                    &mut context.planets[stats].campaign_stats.units_destroyed
                };
                let count = counts.entry(unit_type).or_default();
                *count = count.wrapping_add(1);
            }
            Ok(())
        },
    ));
}

pub fn register_service_unit_destroyed(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, UnitDestroyEvent>::new(
        |_, context, event| {
            let unit = resolve_unit(
                context.world,
                &context.units,
                &context.detached_units,
                &event.unit(),
            );
            let player_team = context
                .players
                .player(context.local_player_id.unwrap())
                .team;
            context.service.as_deref_mut().unwrap().unit_destroyed(
                unit,
                &context.units.boss_status,
                context.state,
                player_team,
            );
            Ok(())
        },
    ));
}

pub fn register_service_unit_drowned(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, UnitDrownEvent>::new(
        |_, context, event| {
            let unit = resolve_unit(
                context.world,
                &context.units,
                &context.detached_units,
                &event.unit(),
            );
            context.service.as_deref_mut().unwrap().unit_drowned(
                unit,
                context.state,
                &context.achievement,
            );
            Ok(())
        },
    ));
}

/// First GameService UnitCreateEvent listener. The activated service owner calls
/// this at its original registerEvents position, not when the provider is constructed.
pub fn register_service_unit_created_types(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, UnitCreateEvent>::new(
        |_, context, event| {
            let unit = resolve_unit(
                context.world,
                &context.units,
                &context.detached_units,
                &event.unit(),
            );
            context.service.as_deref_mut().unwrap().unit_created_types(
                unit,
                &context.units.unit_types,
                context.state,
                context.settings,
                &context.achievement,
            )
        },
    ));
}

/// Second GameService UnitCreateEvent listener, independently registered in source order.
pub fn register_service_unit_created_count(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, UnitCreateEvent>::new(
        |_, context, event| {
            let unit = resolve_unit(
                context.world,
                &context.units,
                &context.detached_units,
                &event.unit(),
            );
            let player_team = context
                .players
                .player(context.local_player_id.unwrap())
                .team;
            context.service.as_deref_mut().unwrap().unit_created_count(
                unit,
                context.state,
                player_team,
            );
            Ok(())
        },
    ));
}

/// Original World, WaveSpawner and BlockIndexer constructor listeners, in
/// their actual Vars.init registration order. The application installs them
/// before later Logic/Control/Mod listeners.
pub fn register_tile_lifecycle(events: &SimulationEventBus) {
    use crate::game::event_type::{TileFloorChangeEvent, TileOverlayChangeEvent};
    events.on(
        &EventListener::<SimulationEvents, TileFloorChangeEvent>::new(|_, context, _| {
            context.world.floor_changes = context.world.floor_changes.wrapping_add(1);
            Ok(())
        }),
    );
    events.on(
        &EventListener::<SimulationEvents, TileOverlayChangeEvent>::new(|_, context, event| {
            let tile = event.tile().unwrap();
            let previous = event.previous().unwrap();
            let overlay = event.overlay().unwrap();
            let spawn = context.world.block_ref(crate::content::Blocks::SPAWN);
            context
                .spawner
                .overlay_changed(&tile, &previous, &overlay, &spawn);
            Ok(())
        }),
    );
    events.on(
        &EventListener::<SimulationEvents, TileFloorChangeEvent>::new(|_, context, event| {
            let tile = event.tile().unwrap();
            let previous = event.previous().unwrap();
            let floor = event.floor().unwrap();
            let mut indexer = std::mem::take(&mut context.world.block_indexer);
            indexer.remove_floor_index(context.world, context.world.resolve_tile(&tile), &previous);
            indexer.add_floor_index(context.world, context.world.resolve_tile(&tile), &floor);
            context.world.block_indexer = indexer;
            Ok(())
        }),
    );
}

/// The application's actual renderer fields borrowed for one synchronous event.
/// Headless Events never register BlockRenderer's listeners.
pub struct TileRenderContext<'a> {
    pub blocks: &'a mut crate::graphics::BlockRenderer,
    pub minimap: &'a mut dyn crate::graphics::minimap_renderer::MinimapMutation,
    pub regions: &'a dyn crate::graphics::draw::RegionSource,
    pub viewport: crate::graphics::Viewport,
}
impl TileRenderContext<'_> {
    pub fn reborrow(&mut self) -> TileRenderContext<'_> {
        TileRenderContext {
            blocks: &mut *self.blocks,
            minimap: &mut *self.minimap,
            regions: self.regions,
            viewport: self.viewport,
        }
    }
}

fn render_darkness(
    world: &World,
    rules: &crate::game::Rules,
    planets: &[Planet],
    x: i32,
    y: i32,
) -> f32 {
    match rules.sector {
        Some(key) => {
            let planet = &planets[key.planet as usize];
            world.get_darkness_sector(
                x,
                y,
                rules,
                &planet.sectors[key.id as usize].borrow(),
                planet,
            )
        }
        None => world.get_darkness(x, y, rules),
    }
}

/// The original BlockRenderer constructor subscriptions. This is installed
/// after Control and before UI, matching ClientLauncher.setup.
pub fn register_block_renderer(events: &SimulationEventBus) {
    use crate::game::event_type::{TileChangeEvent, TilePreChangeEvent};
    events.on(&EventListener::<SimulationEvents, WorldLoadEvent>::new(
        |_, context, _| {
            let team = context
                .players
                .player(context.local_player_id.unwrap())
                .team;
            let rules = &context.state.rules.borrow();
            let planets = &*context.planets;
            let render = context.render.as_mut().unwrap();
            render.blocks.reload(
                context.world,
                context.units.world,
                render.regions,
                rules,
                team,
                |world, x, y| render_darkness(world, rules, planets, x, y),
            )?;
            // MinimapRenderer follows BlockRenderer on the same WorldLoadEvent.
            let world = &*context.world;
            render.minimap.world_loaded(&crate::graphics::minimap_renderer::MinimapWorld {
                world,
                rules,
                darkness: &|x, y| render_darkness(world, rules, planets, x, y),
            })
        },
    ));
    events.run(Trigger::NewGame, |_, context| {
        let world = &*context.world;
        let rules = &context.state.rules.borrow();
        let planets = &*context.planets;
        let render = context.render.as_mut().unwrap();
        if render.blocks.new_game(world, rules, |world, x, y| {
            render_darkness(world, rules, planets, x, y)
        })? {
            render
                .minimap
                .update_all(&crate::graphics::minimap_renderer::MinimapWorld {
                    world,
                    rules,
                    darkness: &|x, y| render_darkness(world, rules, planets, x, y),
                });
        }
        Ok(())
    });
    events.on(&EventListener::<SimulationEvents, TilePreChangeEvent>::new(
        |_, context, event| {
            let tile = &event.tile().unwrap();
            let center = context
                .world
                .resolve_tile(tile)
                .build
                .as_ref()
                .is_none_or(|building| context.building(building).tile_ref() == tile);
            let darkness = render_darkness(
                context.world,
                &context.state.rules.borrow(),
                context.planets,
                tile.x(),
                tile.y(),
            );
            context.render.as_mut().unwrap().blocks.before_tile_change(
                context.world,
                tile,
                darkness,
                center,
            );
            // MinimapRenderer queues the floor below the old solid block
            // while the original tile still describes the pre-change state.
            context.render.as_mut().unwrap().minimap.tile_pre_change(
                context.world, context.world.resolve_tile(tile),
            );
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, TileChangeEvent>::new(
        |_, context, event| {
            let tile = &event.tile().unwrap();
            let visible = if let Some(reference) = context.world.resolve_tile(tile).build.clone() {
                let building = context.building(&reference);
                let team = context
                    .players
                    .player(context.local_player_id.unwrap())
                    .team;
                let visible = !context
                    .world
                    .defense
                    .in_fog_to(building, team)
                    .unwrap_or_else(|| {
                        context.fog.building_in_fog(
                            building,
                            team,
                            context.world,
                            &context.state.rules.borrow(),
                            context.state.is_campaign(),
                        )
                    });
                context.building_mut(&reference).was_visible = visible;
                visible
            } else {
                true
            };
            let center = context
                .world
                .resolve_tile(tile)
                .build
                .as_ref()
                .is_none_or(|building| context.building(building).tile_ref() == tile);
            let darkness = render_darkness(
                context.world,
                &context.state.rules.borrow(),
                context.planets,
                tile.x(),
                tile.y(),
            );
            let render = context.render.as_mut().unwrap();
            render.blocks.after_tile_change(
                context.world,
                tile,
                render.viewport,
                darkness,
                visible,
                center,
            );
            // EditorTile suppresses the event outside play. Replacements need
            // the same minimap update as cleared cells, including linked tiles.
            render.minimap.tile_changed(
                context.world, context.world.resolve_tile(tile), center, context.state.is_game(),
            );
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, crate::game::event_type::BuildTeamChangeEvent>::new(
        |_, context, event| {
            let tile = context.building(&event.build().unwrap()).tile_ref().clone();
            context.render.as_mut().unwrap().minimap.update_tile(
                context.world, context.world.resolve_tile(&tile), context.state.is_game(),
            );
            Ok(())
        },
    ));
}

// Source: Logic.java WaveEvent campaign-stat listener.
// Runs synchronously on the shared event bus before Control's high-score listener.
pub fn register_logic_wave(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, crate::game::event_type::WaveEvent>::new(
        |_, context, _| {
            if context.state.is_campaign() && !context.net.client() {
                let planet = context.state.get_planet() as usize;
                let stats = context.planets[planet].stat_parent.map_or(planet, |id| id as usize);
                let stats = &mut context.planets[stats].campaign_stats;
                stats.waves_lasted = stats.waves_lasted.wrapping_add(1);
            }
            Ok(())
        },
    ));
}

// Source: Logic.java GameOverEvent campaign-stat listener.
pub fn register_logic_game_over(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, crate::game::event_type::GameOverEvent>::new(
        |_, context, _| {
            if context.state.is_campaign() && !context.net.client() {
                let planet = context.state.get_planet() as usize;
                let stats = context.planets[planet].stat_parent.map_or(planet, |id| id as usize);
                let stats = &mut context.planets[stats].campaign_stats;
                stats.sectors_lost = stats.sectors_lost.wrapping_add(1);
            }
            Ok(())
        },
    ));
}

// Source: Control.java's second GameOverEvent listener; the save completes
// before the following listener receives this same mutable game state.
pub fn register_game_over_save(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, crate::game::event_type::GameOverEvent>::new(
        |_, context, _| {
            if context.state.is_campaign() && !context.net.client() {
                let save = context.game_over_save.take().unwrap();
                let result = save.save(context);
                context.game_over_save = Some(save);
                result?;
            }
            Ok(())
        },
    ));
}
