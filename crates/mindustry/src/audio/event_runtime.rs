// Source: core/src/mindustry/audio/SoundControl.java
//! SoundControl listeners on the application's original synchronous Events bus.
use crate::{
    arc::{events::EventListener, util::time::Time},
    core::simulation_events::{SimulationEventBus, SimulationEvents},
    entities::simulation_timers::SimulationTask,
    game::event_type::{ClientLoadEvent, MusicRegisterEvent, ResetEvent, WaveEvent},
};

/// Registered when desktop Control creates SoundControl, before its other
/// listeners. The headless server has no Control and does not call this method.
pub fn register(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, ClientLoadEvent>::new(
        |events, context, _| {
            context.sound.as_deref_mut().unwrap().music_control().unwrap().reload_music();
            // reload publishes its completed lists and UI bus bindings before
            // listeners see MusicRegisterEvent; no native borrow spans fire.
            events.fire(context, &mut MusicRegisterEvent)
        },
    ));
    events.on(&EventListener::<SimulationEvents, WaveEvent>::new(
        |_, context, _| {
            let delay = context.world.rng.random(8.0, 15.0) * 60.0;
            context.world.timers.run(delay, SimulationTask::AudioWaveMusic);
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, ResetEvent>::new(
        |_, context, _| {
            context.sound.as_deref_mut().unwrap().music_control().unwrap().reset_music(&mut context.world.rng, Time::millis());
            Ok(())
        },
    ));
}
