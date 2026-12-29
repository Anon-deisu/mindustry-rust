// Source: Arc/arc-core/src/arc/input/KeyboardDevice.java
// Source: Arc/arc-core/src/arc/scene/Scene.java
// Source: core/src/mindustry/input/MobileInput.java
use super::{MobileInput, TouchEvent, TouchPhase};
use crate::{
    entities::comp::Player,
    input::{InputHandler, InputState, Key, PlaceMode},
};

pub const MAX_TOUCHES: usize = 20;

struct Contact {
    position: [f32; 2],
    scene: bool,
}

/// Arc's touch slots belong to the application, not the current game handler:
/// switching to keyboard controls still leaves the Scene accepting touches.
#[derive(Default)]
pub struct TouchFocus {
    contacts: [Option<Contact>; MAX_TOUCHES],
}

impl TouchFocus {
    /// KeyboardDevice runs before the scene. Every down taps mouseLeft but
    /// only pointer zero moves the primary cursor or releases that button.
    pub fn begin(&mut self, event: TouchEvent, input: &mut InputState) -> bool {
        if event.phase == TouchPhase::Down {
            let primary_in_scene = self.contacts[0].as_ref().is_some_and(|c| c.scene);
            self.contacts[event.pointer] = Some(Contact {
                position: event.position,
                scene: event.pointer > 0 && primary_in_scene,
            });
            input.key_down(Key::MouseLeft);
        } else {
            // A platform can finish a contact invalidated by a world reset.
            let Some(contact) = &mut self.contacts[event.pointer] else {
                return false;
            };
            contact.position = event.position;
            if event.pointer == 0 && matches!(event.phase, TouchPhase::Up | TouchPhase::Cancel) {
                input.key_up(Key::MouseLeft);
            }
        }
        if event.pointer == 0 {
            input.pointer = event.position;
        }
        true
    }

    /// Only the down decides scene ownership. The game keeps an unhandled
    /// drag even as it crosses a HUD actor, and never pinches through a menu.
    pub fn world(&mut self, event: TouchEvent, scene_handled: bool) -> bool {
        let slot = &mut self.contacts[event.pointer];
        let contact = slot.as_mut().unwrap();
        if event.phase == TouchPhase::Down {
            contact.scene |= scene_handled;
        }
        let world = !contact.scene;
        if matches!(event.phase, TouchPhase::Up | TouchPhase::Cancel) {
            *slot = None;
        }
        if world && event.phase == TouchPhase::Cancel {
            self.finish_world_gesture();
        }
        world
    }

    /// The detector cancels as a group. Keep outstanding releases for the
    /// keyboard and for scene-owned buttons, including a press spanning frames.
    pub fn finish_world_gesture(&mut self) -> bool {
        let mut world = false;
        for contact in self.contacts.iter_mut().flatten() {
            world |= !contact.scene;
            contact.scene = true;
        }
        world
    }

    pub fn cancel(&mut self, now_ns: u64) -> impl Iterator<Item = TouchEvent> + use<> {
        std::mem::take(&mut self.contacts)
            .into_iter()
            .enumerate()
            .filter_map(move |(pointer, slot)| {
                slot.map(|contact| TouchEvent {
                    phase: TouchPhase::Cancel,
                    pointer,
                    position: contact.position,
                    time_ns: now_ns,
                })
            })
    }
}

/// One handler is borrowed in place by Scene callbacks, network resets and
/// simulation frames. Its host supplies the same InputState to all of them.
#[derive(Default)]
pub struct MobileDriver {
    pub input: MobileInput,
    reset_touch_focus: bool,
}

impl MobileDriver {
    pub fn take_focus_reset(&mut self) -> bool {
        std::mem::take(&mut self.reset_touch_focus)
    }

    pub fn cancel(&mut self, handler: &mut InputHandler, player: &mut Player) {
        self.input.cancel(handler);
        player.shooting = false;
    }

    pub fn reset(&mut self, handler: &mut InputHandler, player: &mut Player) {
        // Save/network callbacks run without a Scene borrow. The host clears
        // its touch focus before dispatching another native event or frame.
        self.reset_touch_focus = true;
        self.input.reset(handler, player);
        // A direct map switch can skip the menu update entirely.
        self.input.mode = PlaceMode::None;
        self.input.queue_command_mode = false;
        self.input.schematic_mode = false;
        self.input.rebuild_mode = false;
        self.input.target = None;
        self.input.last_target = None;
        self.input.payload_target = None;
        self.input.unit_tapped = None;
        self.input.building_tapped = None;
        self.input.removals.clear();
        self.input.last_block = None;
        self.input.last_placed = None;
        self.input.last_schematic = None;
        *handler.block_mut() = None;
        handler.command_mode = false;
        handler.controlled_type = None;
        handler.spectating = None;
        handler.select_plans.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn menu_frame_preserves_pressed_button_and_focus_loss_cancels_it() -> io::Result<()> {
        use TouchPhase::*;
        super::super::movement::with_mobile_context(|ctx| {
            ctx.frame.state.set(crate::core::State::Menu, |_, _| {});
            let mut driver = MobileDriver::default();
            let mut focus = TouchFocus::default();
            let mut keys = InputState::default();
            let down = TouchEvent {
                phase: Down,
                pointer: 0,
                position: [110.0, 140.0],
                time_ns: 1,
            };
            assert!(focus.begin(down, &mut keys));
            assert!(!focus.world(down, true));
            assert!(driver.input.update(2, 1.0, ctx)?.is_empty());
            focus.finish_world_gesture();
            assert!(keys.pressed(Key::MouseLeft));
            let up = TouchEvent {
                phase: Up,
                time_ns: 3,
                ..down
            };
            assert!(focus.begin(up, &mut keys));
            assert!(!focus.world(up, false));
            let second = TouchEvent { time_ns: 4, ..down };
            assert!(focus.begin(second, &mut keys));
            assert!(!focus.world(second, true));
            keys.release_all();
            assert_eq!(
                focus.cancel(5).collect::<Vec<_>>(),
                [TouchEvent {
                    phase: Cancel,
                    time_ns: 5,
                    ..down
                }]
            );
            driver.cancel(
                ctx.handler,
                ctx.frame.players.resolve_handle_mut(ctx.player),
            );
            assert!(!keys.pressed(Key::MouseLeft));
            Ok(())
        })
    }

    #[test]
    fn scene_owns_the_pointer_until_up_or_cancel_even_if_only_down_was_handled() {
        use TouchPhase::*;
        let mut focus = TouchFocus::default();
        let mut keys = InputState::default();
        for (index, phase) in [Down, Drag, Up, Down, Drag, Cancel].into_iter().enumerate() {
            let event = TouchEvent {
                phase,
                pointer: 0,
                position: [index as f32, 100.0],
                time_ns: index as u64,
            };
            assert!(focus.begin(event, &mut keys));
            assert_eq!(keys.pointer, event.position);
            assert!(!focus.world(event, phase == Down));
            assert_eq!(keys.pressed(Key::MouseLeft), matches!(phase, Down | Drag));
            keys.end_frame();
        }
        assert!(focus.contacts[0].is_none());
    }
}
