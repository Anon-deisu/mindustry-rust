// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/game/EventType.java
// Source: core/src/mindustry/entities/abilities/UnitSpawnAbility.java
// Source: core/src/mindustry/service/GameService.java
//! Synchronous simulation listeners operating on the live world and entities.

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
            BlockDestroyEvent, BuildingBulletDestroyEvent, GameOverEvent, PlayEvent,
            SectorCaptureEvent, Trigger, UnitCreateEvent, UnitDestroyEvent, UnitDrownEvent,
            UnlockEvent, WaveEvent, WorldLoadEvent,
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
    pub events: &'a SimulationEventBus,
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub combat: &'a mut CombatWorld,
    pub state: &'a mut GameState,
    pub paths: &'a mut WorldPathfinder,
    pub fog: &'a mut FogControl,
    pub players: &'a mut PlayerWorld,
    pub local_player_id: EntityId,
    pub planets: &'a mut [Planet],
    pub net: &'a mut Net,
    pub settings: &'a mut Settings,
    pub service: Option<&'a mut ActiveGameService>,
    pub achievement: AchievementContext<'a>,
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
    context.control.as_deref_mut().unwrap().handle(
        ControlEventScope {
            events,
            world: context.world,
            units: context.units.world,
            combat: context.combat.as_mut().unwrap().combat,
            state: context.state,
            paths: context.paths,
            fog: context.fog,
            players: context.players,
            local_player_id: context.local_player_id.unwrap(),
            planets: context.planets,
            net: context.net,
            settings: context.settings,
            service: context.service.as_deref_mut(),
            achievement: AchievementContext {
                console_shown: context.achievement.console_shown,
                username: context.achievement.username,
            },
        },
        hosting,
    )
}

/// All objects here remain in their canonical owning slots or are the actual
/// detached objects being updated/created. The vectors contain only borrowed owners.
pub struct SimulationEventContext<'a> {
    pub control: Option<&'a mut dyn ControlEventHandler>,
    pub world: &'a mut World,
    pub units: UnitCombatAccess<'a>,
    pub combat: Option<CombatEventScope<'a>>,
    pub state: &'a mut GameState,
    pub paths: &'a mut WorldPathfinder,
    pub fog: &'a mut FogControl,
    pub fog_renderer: Option<&'a mut crate::graphics::fog_renderer::FogRenderer>,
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
}

impl SimulationEventContext<'_> {
    pub fn set_state(&mut self, events: &SimulationEventBus, next: State) -> io::Result<()> {
        let previous = self.state.get_state();
        if previous == next {
            return Ok(());
        }
        events.fire(
            self,
            &mut StateChangeEvent {
                from: previous,
                to: next,
            },
        )?;
        self.state.set_state_value(next);
        Ok(())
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
    pub fn set_state<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        next: State,
    ) -> io::Result<()> {
        self.with_event_context(
            world,
            units,
            None,
            Vec::new(),
            Vec::new(),
            |events, context, _| context.set_state(events, next),
        )
    }

    /// Called after create_detached and its source initializers, before the
    /// server add. The result must propagate before any add or notify operation.
    pub fn fire_unit_create<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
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
            None,
            detached_units,
            spawner_building.into_iter().collect(),
            |events, context, server| fire_with_java(events, context, server, &mut event),
        )
    }

    /// Factories and assemblers fire after the new object has entered its real
    /// payload/unit owning slot. These references resolve without taking it out.
    pub fn fire_unit_create_refs<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        unit: UnitRef,
        spawner: Option<BuildingRef>,
        spawner_unit: Option<UnitRef>,
    ) -> io::Result<()> {
        let mut event = UnitCreateEvent::new(unit, spawner, spawner_unit);
        self.fire_event(world, units, &mut event, None, None)
    }

    pub fn fire_event<U: SimulationUnitStore + ?Sized, E: 'static>(
        &mut self,
        world: &mut World,
        units: &mut U,
        event: &mut E,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        self.with_event_context(
            world,
            units,
            None,
            detached_unit.into_iter().collect(),
            detached_building.into_iter().collect(),
            |events, context, server| fire_with_java(events, context, server, event),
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
            |events, context, server| fire_with_java(events, context, server, event),
        )
    }

    pub fn fire_trigger<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        trigger: Trigger,
    ) -> io::Result<()> {
        self.fire_trigger_with_detached(world, units, trigger, None, None)
    }

    pub fn fire_trigger_with_detached<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        trigger: Trigger,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        self.fire_trigger_with_detached_units(
            world,
            units,
            trigger,
            detached_unit.into_iter().collect(),
            detached_building,
        )
    }

    pub fn fire_trigger_with_detached_units<U: SimulationUnitStore + ?Sized>(
        &mut self,
        world: &mut World,
        units: &mut U,
        trigger: Trigger,
        detached_units: Vec<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        self.with_event_context(
            world,
            units,
            None,
            detached_units,
            detached_building.into_iter().collect(),
            |events, context, server| {
                server.dispatch_java_frame(context, Some(trigger), |provider| {
                    provider.fire_trigger(trigger.name())
                })?;
                events.fire_trigger(context, trigger)
            },
        )
    }

    fn with_event_context<'a, U: SimulationUnitStore + ?Sized>(
        &'a mut self,
        world: &'a mut World,
        units: &'a mut U,
        combat: Option<CombatEventScope<'a>>,
        detached_units: Vec<&'a mut Unit>,
        detached_buildings: Vec<&'a mut Building>,
        fire: impl FnOnce(
            &SimulationEventBus,
            &mut SimulationEventContext<'a>,
            &mut crate::core::net_server::NetServer,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        let events = self.services.events.clone();
        let mut context = SimulationEventContext {
            control: None,
            world,
            units: units.event_access(),
            combat,
            state: &mut *self.state,
            paths: &mut *self.paths,
            fog: &mut *self.fog,
            fog_renderer: self.services.fog_renderer.as_deref_mut(),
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
        };
        fire(&events, &mut context, self.services.net_server)
    }
}

/// Constructor/loadContent listeners precede Logic; Mod.init listeners follow
/// it. Detached newborns, payloads and dying units remain borrowed throughout.
fn fire_with_java<E: 'static>(
    events: &SimulationEventBus,
    context: &mut SimulationEventContext<'_>,
    server: &mut crate::core::net_server::NetServer,
    event: &mut E,
) -> io::Result<()> {
    let Some(pending) = server.client_commands.prepare_java_simulation(context, event)? else {
        return events.fire(context, event);
    };
    server.dispatch_java_frame(context, None, |provider| provider.fire_simulation(&pending, true))?;
    events.fire(context, event)?;
    server.dispatch_java_frame(context, None, |provider| provider.fire_simulation(&pending, false))
}

/// The same listeners are installed on the desktop and the dedicated server.
/// Core cleanup retains the original CoreBuild until the application post runs.
pub fn register_logic_building_events(events: &SimulationEventBus) {
    use crate::{
        entities::application_tasks::ApplicationTask,
        game::{
            event_type::{CoreChangeEvent, PayloadDropEvent},
            team::Team,
        },
        world::blocks::distribution::runtime::LogisticsBlock,
    };
    crate::ai::WorldPathfinder::register_events(events);
    FogControl::register_events(events);
    register_logic_block_destroyed_ghost(events);
    register_logic_block_built(events);
    events.on(&EventListener::<SimulationEvents, PayloadDropEvent>::new(
        |_, context, event| {
            if let Some(reference) = &event.build {
                let building = context.building(reference);
                let (team, tile) = (building.team, building.tile_ref().clone());
                crate::game::building_events::check_overlapping_plans(
                    context.world, context.state, team, &tile,
                );
            }
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, BlockDestroyEvent>::new(
        |_, context, event| {
            if let Some(reference) = event.tile.building_ref(context.world) {
                let building = context.building(reference);
                if context.state.rules.core_destroy_clear
                    && Team::get(i32::from(building.team))
                        .is_ai(&context.state.rules, context.state.is_campaign())
                    && context
                        .world
                        .logistics
                        .definitions
                        .get(&building.block.object_id())
                        .is_some_and(|block| matches!(&*block.borrow(), LogisticsBlock::Core(_)))
                {
                    context
                        .world
                        .app_tasks
                        .post(ApplicationTask::CoreDestroyed(reference.clone()));
                }
            }
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, CoreChangeEvent>::new(
        |_, context, event| {
            context
                .world
                .app_tasks
                .post(ApplicationTask::CoreChanged(event.core.clone()));
            Ok(())
        },
    ));
    register_logic_block_destroyed_stats(events);
}

/// The two Logic BlockBuildEnd listeners retain their original registration
/// order. Later service and UI listeners observe completed plans/stat updates.
pub fn register_logic_block_built(events: &SimulationEventBus) {
    use crate::game::event_type::BlockBuildEndEvent;
    events.on(&EventListener::<SimulationEvents, BlockBuildEndEvent>::new(
        |_, context, event| {
            if !event.breaking {
                crate::game::building_events::check_overlapping_plans(
                    context.world,
                    context.state,
                    event.team,
                    &event.tile,
                );
                if event.team == context.state.rules.default_team {
                    let block = context.world.resolve_tile(&event.tile).block.clone();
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
            let own_team = event.team == context.state.rules.default_team
                || event.unit.as_ref().is_some_and(|unit| {
                    context.unit(unit).team == context.state.rules.default_team
                });
            if own_team {
                let count = if event.breaking {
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
                    let block = context.world.resolve_tile(&event.tile).block.clone();
                    let counts = if event.breaking {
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
                &event.tile,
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
                .tile
                .building_ref(context.world)
                .map_or(crate::game::team::DERELICT, |reference| {
                    context.building(reference).team
                });
            let block = event.tile.block(context.world);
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
                .tile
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
            let building = context.building(&event.build);
            if building.block != context.world.block_ref(crate::content::Blocks::SCATTER)
                || building.team != context.state.rules.wave_team
            {
                return Ok(());
            }
            let bullet = context.combat.as_ref().unwrap().bullet(&event.bullet);
            let Some(owner) = bullet.owner_unit() else {
                return Ok(());
            };
            let owner = context.unit(owner);
            if owner.type_id == crate::content::UnitTypes::FLARE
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

pub fn register_logic_play(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, PlayEvent>::new(
        |_, context, _| {
            // Seq.copy retains the same WeatherEntry objects, and only its order is shuffled.
            let mut weather_indexes: Vec<_> = (0..context.state.rules.weather.len()).collect();
            for index in (1..weather_indexes.len()).rev() {
                let other = context.world.rng.random_int_max(index as i32) as usize;
                weather_indexes.swap(index, other);
            }
            let mut sum = 0.0;
            for index in weather_indexes {
                let weather = &mut context.state.rules.weather[index];
                weather.cooldown = sum + context.world.rng.random_max(weather.max_frequency);
                sum += weather.cooldown;
            }
            context.state.tick = 0.0;
            Ok(())
        },
    ));
}

/// Logic.java broadcasts host-side unlocks so campaign clients can apply the
/// shared research state and fire the corresponding local UnlockEvent.
pub fn register_logic_unlock(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, UnlockEvent>::new(
        |_, context, event| {
            if context.net.server() {
                let rpc = crate::net::rpc_schema::RpcId::Researched;
                if context.net.transmits(rpc) {
                    context.net.send_rpc(&researched_packet(&event.content)?)?;
                }
            }
            Ok(())
        },
    ));
}

fn researched_packet(
    content: &crate::ctype::ContentValue,
) -> io::Result<crate::net::rpc::RpcPacket> {
    let key = content.key();
    crate::net::rpc::RpcPacket::new(crate::net::rpc_schema::RpcId::Researched, |output| {
        crate::io::type_io::write_content(output, key.content_type, key.id)
    })
}

#[cfg(test)]
mod progression_tests {
    use super::*;
    use crate::ctype::{ContentKey, ContentType, ContentValue};

    #[test]
    fn unlock_broadcast_uses_content_type_and_id_wire_fields() {
        let content = ContentValue::Other(ContentKey {
            content_type: ContentType::Unit,
            id: 37,
        });
        let packet = researched_packet(&content).unwrap();
        assert_eq!(packet.id, crate::net::rpc_schema::RpcId::Researched);
        assert_eq!(
            packet
                .read(|input| crate::io::type_io::read_content(input))
                .unwrap(),
            (ContentType::Unit, 37)
        );
    }
}

/// Logic registers this listener during construction, before activated service listeners.
pub fn register_logic_unit_created(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, UnitCreateEvent>::new(
        |_, context, event| {
            let (team, unit_type) = {
                let unit = context.unit(&event.unit);
                (unit.team, unit.type_id)
            };
            if team == context.state.rules.default_team {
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
                let unit = context.unit(&event.unit);
                (unit.team, unit.type_id)
            };
            if team != context.state.rules.default_team {
                context.state.stats.enemy_units_destroyed =
                    context.state.stats.enemy_units_destroyed.wrapping_add(1);
            }
            if context.state.is_campaign() && !context.net.client() {
                let planet = context.state.get_planet() as usize;
                let stats = context.planets[planet]
                    .stat_parent
                    .map_or(planet, |parent| parent as usize);
                let counts = if team != context.state.rules.default_team {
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

/// Logic's campaign counters are updated by the same events as the Java
/// implementation.  These listeners run only on the authoritative campaign
/// simulation; clients must never mutate persistent planet statistics.
pub fn register_logic_campaign_stats(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, SectorCaptureEvent>::new(
        |_, context, _| {
            if context.state.is_campaign() && !context.net.client() {
                let planet = context.state.get_planet() as usize;
                let stats = context.planets[planet]
                    .stat_parent
                    .map_or(planet, |parent| parent as usize);
                let count = &mut context.planets[stats].campaign_stats.sectors_captured;
                *count = count.wrapping_add(1);
            }
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, WaveEvent>::new(
        |_, context, _| {
            if context.state.is_campaign() && !context.net.client() {
                let planet = context.state.get_planet() as usize;
                let stats = context.planets[planet]
                    .stat_parent
                    .map_or(planet, |parent| parent as usize);
                let count = &mut context.planets[stats].campaign_stats.waves_lasted;
                *count = count.wrapping_add(1);
            }
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, GameOverEvent>::new(
        |_, context, _| {
            if context.state.is_campaign() && !context.net.client() {
                let planet = context.state.get_planet() as usize;
                let stats = context.planets[planet]
                    .stat_parent
                    .map_or(planet, |parent| parent as usize);
                let count = &mut context.planets[stats].campaign_stats.sectors_lost;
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
                &event.unit,
            );
            let player_team = context
                .players
                .player(context.local_player_id.unwrap())
                .team;
            context.service.as_deref_mut().unwrap().unit_destroyed(
                unit,
                context.units.boss_status,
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
                &event.unit,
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
                &event.unit,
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
                &event.unit,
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
