// Source: core/src/mindustry/service/GameService.java
//! Activated service listener registration on the canonical synchronous bus.
//! The client host calls init once after creating its real backend. The periodic
//! timer, initial content checks and remaining build/research/UI listeners are
//! separate integration work; this module does not activate an absent backend.

use crate::{
    arc::events::EventListener,
    core::simulation_events::{self, SimulationEventBus, SimulationEvents},
    game::event_type::{
        ClientLoadEvent, LaunchItemEvent, MapMakeEvent, MapPublishEvent, SchematicCreateEvent,
        SectorLaunchEvent, WaveEvent, WinEvent,
    },
};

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
    simulation_events::register_service_building_bullet_destroyed(events);
    simulation_events::register_service_unit_created_types(events);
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

    simulation_events::register_service_unit_drowned(events);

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
    events.on(&EventListener::<SimulationEvents, WinEvent>::new(
        |_, context, _| {
            context.service.as_deref_mut().unwrap().win(context.state);
            Ok(())
        },
    ));
}
