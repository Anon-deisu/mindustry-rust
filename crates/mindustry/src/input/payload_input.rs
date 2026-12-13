// Source: core/src/mindustry/input/DesktopInput.java:updateMovement,update
// Source: core/src/mindustry/input/InputHandler.java:tryPickupPayload,tryDropPayload
use super::{Binding, DesktopInput, InputState, KeyBindings, remote_payload};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld, entity_pool::EntityHandle},
    net::net::now_millis,
};
use std::io;

#[derive(Default)]
pub(crate) struct PayloadInput {
    last_key_tap_millis: i64,
    last_key_hold_millis: i64,
}

impl DesktopInput {
    /// Runs immediately after updateMovement, inside the same live/unpaused/
    /// no-text-field/unlocked gate. Both cargo keys share the original timers.
    pub(crate) fn update_payload_input(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        player_handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let player = player_handle.id();
        if frame.players.resolve_handle(player_handle).unit(world, units)
            .is_some_and(remote_payload::is_payload_unit)
        {
            if input.tap(bindings, Binding::PickupCargo) {
                remote_payload::try_pickup_payload(frame, world, units, combat, player)?;
                self.payload_input.last_key_tap_millis = now_millis();
            }
            if input.down(bindings, Binding::PickupCargo)
                && now_millis() - self.payload_input.last_key_hold_millis > 20
                && now_millis() - self.payload_input.last_key_tap_millis > 200
            {
                remote_payload::try_pickup_payload(frame, world, units, combat, player)?;
                self.payload_input.last_key_hold_millis = now_millis();
            }
            if input.tap(bindings, Binding::DropCargo) {
                remote_payload::try_drop_payload(frame, world, units, combat, player)?;
                self.payload_input.last_key_tap_millis = now_millis();
            }
            if input.down(bindings, Binding::DropCargo)
                && now_millis() - self.payload_input.last_key_hold_millis > 20
                && now_millis() - self.payload_input.last_key_tap_millis > 200
            {
                remote_payload::try_drop_payload(frame, world, units, combat, player)?;
                self.payload_input.last_key_hold_millis = now_millis();
            }
        }
        if input.tap(bindings, Binding::Respawn) {
            self.handler.controlled_type = None;
            self.handler.recent_respawn_timer = 1.0;
            self.handler.dropping_item = false;
            super::remote_control::call_unit_clear(frame, world, units, combat, Some(player))?;
        }
        Ok(())
    }
}
