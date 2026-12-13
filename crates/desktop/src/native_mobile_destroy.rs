// Source: core/src/mindustry/input/MobileInput.java (UnitDestroyEvent listener).
use std::{cell::Cell, rc::Rc};

use mindustry::{
    arc::events::EventListener,
    core::simulation_events::{SimulationEventBus, SimulationEvents},
    entities::units::unit_controller::UnitControllerKind,
    game::event_type::UnitDestroyEvent,
    input::MobileInput,
};

/// The event can fire inside MobileInput.update, while MobileInput is borrowed.
/// Resolve its unit in the synchronous event scope and retain only the resulting
/// state change, never a reference to a unit which may already be removed later.
pub struct MobileUnitDestroyListener {
    clear_manual_shooting: Rc<Cell<bool>>,
    listener: EventListener<SimulationEvents, UnitDestroyEvent>,
}

impl MobileUnitDestroyListener {
    pub fn register(events: &SimulationEventBus) -> Self {
        let clear_manual_shooting = Rc::new(Cell::new(false));
        let pending = clear_manual_shooting.clone();
        let listener =
            EventListener::<SimulationEvents, UnitDestroyEvent>::new(move |_, context, event| {
                let unit = context.unit(&event.unit());
                if let UnitControllerKind::Player(player) = &unit.controller {
                    if context.players.resolve_handle(player).local
                        && context
                            .units
                            .resolve_unit_type(unit.type_ref())
                            .weapons
                            .iter()
                            .any(|weapon| {
                                context.combat.as_ref().unwrap().combat.bullet_types
                                    [weapon.borrow().bullet as usize]
                                    .kill_shooter
                            })
                    {
                        pending.set(true);
                    }
                }
                Ok(())
            });
        events.on(&listener);
        Self {
            clear_manual_shooting,
            listener,
        }
    }

    /// Drain at mobile-call boundaries and after simulation, before the next
    /// input action can enable shooting for a new touch.
    pub fn drain(&self, input: &mut MobileInput) {
        if self.clear_manual_shooting.replace(false) {
            input.manual_shooting = false;
        }
    }

    pub fn unregister(&self, events: &SimulationEventBus) {
        events.remove(&self.listener);
    }
}
