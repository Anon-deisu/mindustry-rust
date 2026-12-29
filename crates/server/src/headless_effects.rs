// Source: core/src/mindustry/entities/Effect.java (shouldCreate, shake)
// Source: Arc/arc-core/src/arc/mock/MockAudio.java
use mindustry::{
    core::Logic,
    entities::{comp::unit_comp::UnitEvent, fires::FireEvent},
    world::blocks::{
        defense::{runtime::DefenseEvent, turrets::turret::TurretEvent},
        production::runtime::ProductionEvent,
    },
};

/// The desktop consumes these deferred sounds and camera shakes after simulation.
/// The server has no mixer or renderer. Gameplay events on mixed queues remain
/// available to their dispatchers, including triggers emitted on the last tick.
pub fn finish_frame(logic: &mut Logic) {
    logic.fog_discovered_buildings.clear();
    logic.fog_render_events.clear();
    logic.units.weapon_events.clear();
    logic.units.events.retain(|event| {
        !matches!(
            event,
            UnitEvent::Sound { .. } | UnitEvent::SoundLoop { .. } | UnitEvent::WeaponSoundStop { .. }
        )
    });
    logic.combat.events.clear();
    let world = &mut logic.world;
    // BlockRenderer is the consumer of WorldEvent; simulation/JS events are
    // delivered separately through the event bus and world.script_events.
    world.events.clear();
    world.payloads.events.clear();
    world.logistics.launch_events.clear();
    world.production.events.retain(|event| !matches!(event, ProductionEvent::BurstDrill { .. }));
    world.defense.events.retain(|event| !matches!(event, DefenseEvent::Sound { .. }));
    world.defense.turrets.events.retain(|event| matches!(event, TurretEvent::Trigger(_)));
    world.fires.events.retain(|event| !matches!(event, FireEvent::SoundLoop { .. }));
}
