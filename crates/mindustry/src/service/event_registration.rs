// Source: core/src/mindustry/service/GameService.java
//! Activated service listener registration on the canonical synchronous bus.
//! The client host calls init once after creating its real backend.

use crate::{
    arc::events::EventListener,
    content::{Blocks, Items, UnitTypes},
    core::simulation_events::{self, SimulationEventBus, SimulationEventContext, SimulationEvents},
    ctype::ContentType,
    entities::bullet::BulletDefinition,
    game::event_type::{
        ClientChatEvent, ClientLoadEvent, ClientPreConnectEvent, GeneratorPressureExplodeEvent,
        LaunchItemEvent, MapMakeEvent, MapPublishEvent, PayloadDropEvent, PickupEvent, PlayerJoin,
        SchematicCreateEvent, SectorCaptureEvent, SectorLaunchEvent, Trigger, TurnEvent,
        UnitBulletDestroyEvent, UnitControlEvent, UnlockEvent, WaveEvent, WinEvent,
    },
    service::Achievement,
    world::blocks::defense::runtime::DefenseBlock,
};

fn complete(context: &mut SimulationEventContext<'_>, achievement: Achievement) {
    context
        .service
        .as_deref_mut()
        .unwrap()
        .complete(achievement, &context.achievement);
}

/// The same immediate-versus-ClientLoad branch as GameService.init.
pub fn init(events: &SimulationEventBus, client_loaded: bool) {
    if client_loaded {
        register_events(events);
    } else {
        events.on(&EventListener::<SimulationEvents, ClientLoadEvent>::new(
            |events, _, _| {
                register_events(events);
                Ok(())
            },
        ));
    }
}

fn register_events(events: &SimulationEventBus) {
    simulation_events::register_service_triggers(events);
    simulation_events::register_service_unit_destroyed(events);
    events.on(&EventListener::<SimulationEvents, TurnEvent>::new(
        |_, context, _| {
            context.service.as_deref_mut().unwrap().turn(
                context.planets,
                context.state,
                context.world,
                context.units.world,
                context.net.client(),
                &context.achievement,
            );
            Ok(())
        },
    ));
    events.run(Trigger::Update, |_, context| {
        if !context.state.is_campaign() {
            return Ok(());
        }
        let service = context.service.as_deref_mut().unwrap();
        if !service
            .achievements
            .is_achieved(Achievement::HoverUnitLiquid, &service.backend)
            && service.frame_id % 20 == 0
            && context
                .state
                .teams
                .get(context.state.rules.default_team)
                .and_then(|team| team.unit_cache(UnitTypes::ELUDE))
                .is_some_and(|units| {
                    units.iter().any(|reference| {
                        let unit = context.unit(reference);
                        context
                            .world
                            .tile_world(unit.x, unit.y)
                            .is_some_and(|tile| context.world.floor(&tile.floor).unwrap().is_liquid)
                    })
                })
        {
            complete(context, Achievement::HoverUnitLiquid);
        }
        let player = context.players.player(context.local_player_id.unwrap());
        if player.unit.as_ref().is_some_and(|reference| {
            let unit = context.unit(reference);
            unit.is_valid()
                && context.units.unit_type(unit.type_id).can_boost
                && unit.elevation >= 0.25
        }) {
            complete(context, Achievement::BoostUnit);
        }
        Ok(())
    });
    simulation_events::register_service_building_bullet_destroyed(events);
    simulation_events::register_service_unit_created_types(events);
    events.on(&EventListener::<SimulationEvents, UnitControlEvent>::new(
        |_, context, event| {
            if let Some(reference) = event
                .unit
                .as_ref()
                .and_then(|unit| context.units.unit_block_building(unit))
            {
                let block = context.building(&reference).block.clone();
                if block == context.world.block_ref(Blocks::ROUTER) {
                    complete(context, Achievement::BecomeRouter);
                }
                if context
                    .world
                    .defense
                    .turrets
                    .blocks
                    .contains_key(&block.object_id())
                {
                    complete(context, Achievement::ControlTurret);
                }
            }
            Ok(())
        },
    ));
    simulation_events::register_service_block_destroyed(events);

    events.on(&EventListener::<SimulationEvents, MapMakeEvent>::new(
        |_, context, _| {
            context.service.as_deref_mut().unwrap().map_made();
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, MapPublishEvent>::new(
        |_, context, _| {
            context.service.as_deref_mut().unwrap().map_published();
            Ok(())
        },
    ));
    // SchematicCreateEvent increments the persistent schematics-created stat.
    // The upstream service registers this independently of campaign state.
    events.on(
        &EventListener::<SimulationEvents, SchematicCreateEvent>::new(|_, context, _| {
            context.service.as_deref_mut().unwrap().schematic_created();
            Ok(())
        }),
    );

    events.on(&EventListener::<SimulationEvents, UnlockEvent>::new(
        |_, context, event| {
            let key = event.content.key();
            if key.content_type == ContentType::Item {
                match key.id {
                    Items::THORIUM => complete(context, Achievement::ObtainThorium),
                    Items::TITANIUM => complete(context, Achievement::ObtainTitanium),
                    _ => {}
                }
            }
            Ok(())
        },
    ));
    simulation_events::register_service_unit_drowned(events);
    events.on(&EventListener::<
        SimulationEvents,
        GeneratorPressureExplodeEvent,
    >::new(|_, context, event| {
        if context.state.is_campaign()
            && context.building(&event.build).block
                == context.world.block_ref(Blocks::NEOPLASIA_REACTOR)
        {
            complete(context, Achievement::NeoplasiaExplosion);
        }
        Ok(())
    }));
    events.on(
        &EventListener::<SimulationEvents, UnitBulletDestroyEvent>::new(|_, context, event| {
            let Some(player_id) = context
                .local_player_id
                .filter(|_| context.state.is_campaign())
            else {
                return Ok(());
            };
            let scope = context.combat.as_ref().unwrap();
            let bullet = scope.bullet(&event.bullet);
            if context.players.player(player_id).team != bullet.team {
                return Ok(());
            }
            let owner = bullet
                .owner_building()
                .map(|reference| context.building(reference));
            let wall = owner
                .and_then(|building| {
                    context
                        .world
                        .defense
                        .blocks
                        .get(&building.block.object_id())
                })
                .is_some_and(|definition| {
                    matches!(
                        &*definition.borrow(),
                        DefenseBlock::Wall(_)
                            | DefenseBlock::ShieldWall(_)
                            | DefenseBlock::Thruster(_)
                    )
                });
            let eclipse_duo = context.unit(&event.unit).type_id == UnitTypes::ECLIPSE
                && owner
                    .is_some_and(|building| building.block == context.world.block_ref(Blocks::DUO));
            let driver = matches!(
                scope.combat.bullet_types[bullet.type_id as usize],
                BulletDefinition::MassDriver(_)
            );
            if wall {
                complete(context, Achievement::KillEnemyPhaseWall);
            }
            if eclipse_duo {
                complete(context, Achievement::KillEclipseDuo);
            }
            if driver {
                complete(context, Achievement::KillMassDriver);
            }
            Ok(())
        }),
    );

    // These are two separate LaunchItemEvent listeners in the source.
    events.on(&EventListener::<SimulationEvents, LaunchItemEvent>::new(
        |_, context, _| {
            context
                .service
                .as_deref_mut()
                .unwrap()
                .item_launched_achievement(context.state, &context.achievement);
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, PickupEvent>::new(
        |_, context, event| {
            let picked_up = event.unit.as_ref().is_some_and(|unit| {
                crate::core::simulation_events::ActiveGameService::is_t5(context.unit(unit))
            });
            if context.unit(&event.carrier).is_player() && context.state.is_campaign() && picked_up
            {
                complete(context, Achievement::PickupT5);
            }
            Ok(())
        },
    ));
    simulation_events::register_service_unit_created_count(events);
    events.on(&EventListener::<SimulationEvents, SectorLaunchEvent>::new(
        |_, context, _| {
            context.service.as_deref_mut().unwrap().sector_launched();
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, LaunchItemEvent>::new(
        |_, context, event| {
            context
                .service
                .as_deref_mut()
                .unwrap()
                .item_launched_count(event);
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, WaveEvent>::new(
        |_, context, _| {
            context
                .service
                .as_deref_mut()
                .unwrap()
                .wave(context.state, &context.achievement);
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, PlayerJoin>::new(
        |_, context, _| {
            context.service.as_deref_mut().unwrap().player_joined(
                context.net.server(),
                context.players.player_group.size(),
                &context.achievement,
            );
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, WinEvent>::new(
        |_, context, _| {
            context.service.as_deref_mut().unwrap().win(context.state);
            Ok(())
        },
    ));
    events.on(
        &EventListener::<SimulationEvents, ClientPreConnectEvent>::new(|_, context, event| {
            context
                .service
                .as_deref_mut()
                .unwrap()
                .pre_connect(Some(&event.host), &context.achievement);
            Ok(())
        }),
    );
    events.on(&EventListener::<SimulationEvents, SectorCaptureEvent>::new(
        |_, context, event| {
            let planet = &context.planets[event.sector.planet as usize];
            let sector = &planet.sectors[event.sector.id as usize];
            context.service.as_deref_mut().unwrap().sector_captured(
                sector,
                planet,
                sector.preset.map(|id| &context.presets[id as usize]),
                context.state,
                context.net.client(),
                &context.achievement,
            );
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, PayloadDropEvent>::new(
        |_, context, event| {
            let rules = &context.state.rules;
            if context.state.is_campaign()
                && let Some(reference) = &event.unit
                && context.unit(&event.carrier).team == rules.default_team
                && context
                    .state
                    .teams
                    .cores(rules.wave_team)
                    .iter()
                    .any(|core| {
                        let core = context.building(core);
                        context.unit(reference).within(
                            core.x,
                            core.y,
                            rules.enemy_core_build_radius,
                        )
                    })
            {
                complete(context, Achievement::DropUnitsCoreZone);
            }
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, ClientChatEvent>::new(
        |_, context, event| {
            // Iconc.alphaaaa: the codepoint in core/assets/icons/icons.properties.
            if event.message.contains('\u{f6aa}') {
                complete(context, Achievement::UseAnimdustryEmoji);
            }
            Ok(())
        },
    ));
}
