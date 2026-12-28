// Source: Arc/arc-core/src/arc/input/KeyboardDevice.java
// Source: Arc/arc-core/src/arc/scene/Scene.java
// Source: core/src/mindustry/input/MobileInput.java
use super::{MobileAction, MobileContext, MobileInput, TouchEvent, TouchPhase};
use crate::input::{DesktopInputEvent, InputState, Key};
use std::io;

pub const MAX_TOUCHES: usize = 20;

/// A native client lends its live simulation, camera and input state for each
/// operation. Camera changes must reach the renderer before the next event.
pub trait MobileClient {
    fn input_state(&mut self) -> &mut InputState;
    /// Dispatch to the scene. A handled Down retains touch focus until Up/Cancel.
    fn scene_touch(&mut self, event: TouchEvent) -> io::Result<bool>;
    /// Scene callbacks queue the matching mobile button while dispatching UI
    /// clicks; actions drain on this same input frame and borrow of the world.
    fn take_actions(&mut self) -> Vec<MobileAction>;
    fn with_mobile_context<R>(
        &mut self,
        run: impl FnOnce(&mut MobileContext<'_, '_, '_>) -> io::Result<R>,
    ) -> io::Result<R>;
    fn input_events(&mut self, events: Vec<DesktopInputEvent>) -> io::Result<()>;
}

struct Contact {
    position: [f32; 2],
    scene: bool,
}

/// Shared Android/iOS input order: keyboard device, scene, game. The client
/// calls InputState::end_frame after drawing, not between individual touches.
#[derive(Default)]
pub struct MobileDriver {
    pub input: MobileInput,
    contacts: [Option<Contact>; MAX_TOUCHES],
}

impl MobileDriver {
    pub fn touch(&mut self, event: TouchEvent, client: &mut impl MobileClient) -> io::Result<()> {
        let primary_in_scene = self.contacts[0]
            .as_ref()
            .is_some_and(|contact| contact.scene);
        let slot = &mut self.contacts[event.pointer];
        if event.phase != TouchPhase::Down && slot.is_none() {
            // The platform may still send the end of a touch after a world reset.
            return Ok(());
        }
        let state = client.input_state();
        if event.pointer == 0 {
            state.pointer = event.position;
        }
        match event.phase {
            TouchPhase::Down => state.key_down(Key::MouseLeft),
            TouchPhase::Up | TouchPhase::Cancel if event.pointer == 0 => {
                state.key_up(Key::MouseLeft)
            }
            _ => {}
        }
        let handled = client.scene_touch(event)?;
        let captured = match event.phase {
            TouchPhase::Down => {
                // A finger on a menu button must not become the first point
                // of a world pinch when a second finger lands on the map.
                let scene = handled || (event.pointer > 0 && primary_in_scene);
                *slot = Some(Contact {
                    position: event.position,
                    scene,
                });
                scene
            }
            TouchPhase::Drag => {
                let contact = slot.as_mut().unwrap();
                contact.position = event.position;
                contact.scene
            }
            TouchPhase::Up | TouchPhase::Cancel => slot.take().unwrap().scene,
        };
        if !captured {
            let events = client.with_mobile_context(|ctx| self.input.touch(event, ctx))?;
            client.input_events(events)?;
            if event.phase == TouchPhase::Cancel {
                self.finish_game_gesture();
            }
        }
        self.dispatch_actions(client)
    }

    /// Called even on frames without OS events: held gestures and movement
    /// advance on the client clock, independently of touch sampling.
    pub fn update(
        &mut self,
        now_ns: u64,
        delta_ticks: f32,
        client: &mut impl MobileClient,
    ) -> io::Result<()> {
        let (events, in_menu) = client.with_mobile_context(|ctx| {
            let events = self.input.update(now_ns, delta_ticks, ctx)?;
            Ok((events, ctx.frame.state.is_menu()))
        })?;
        client.input_events(events)?;
        if in_menu {
            self.finish_game_gesture();
        }
        self.dispatch_actions(client)
    }

    /// MobileInput clears its whole detector on a world cancellation or menu
    /// transition. Scene focus, including a press spanning menu frames, stays
    /// alive until the platform delivers a real Up/Cancel.
    fn finish_game_gesture(&mut self) {
        for contact in self.contacts.iter_mut().flatten() {
            contact.scene = true;
        }
    }

    pub fn action(
        &mut self,
        action: MobileAction,
        client: &mut impl MobileClient,
    ) -> io::Result<()> {
        client.with_mobile_context(|ctx| self.input.action(action, ctx))
    }

    fn dispatch_actions(&mut self, client: &mut impl MobileClient) -> io::Result<()> {
        for action in client.take_actions() {
            self.action(action, client)?;
        }
        Ok(())
    }

    fn release_contacts(&mut self, now_ns: u64, client: &mut impl MobileClient) -> io::Result<()> {
        client.input_state().release_all();
        for (pointer, slot) in self.contacts.iter_mut().enumerate() {
            let Some(contact) = slot.take() else { continue };
            client.scene_touch(TouchEvent {
                phase: TouchPhase::Cancel,
                pointer,
                position: contact.position,
                time_ns: now_ns,
            })?;
        }
        Ok(())
    }

    pub fn cancel(&mut self, now_ns: u64, client: &mut impl MobileClient) -> io::Result<()> {
        self.release_contacts(now_ns, client)?;
        client.with_mobile_context(|ctx| {
            self.input.cancel(ctx.handler);
            ctx.frame.players.resolve_handle_mut(ctx.player).shooting = false;
            Ok(())
        })
    }

    pub fn reset(&mut self, now_ns: u64, client: &mut impl MobileClient) -> io::Result<()> {
        self.release_contacts(now_ns, client)?;
        client.with_mobile_context(|ctx| {
            self.input.reset(
                ctx.handler,
                ctx.frame.players.resolve_handle_mut(ctx.player),
            );
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct CapturingScene<'a, 'world, 'frame, 'services> {
        input: InputState,
        phases: Vec<TouchPhase>,
        context: Option<&'a mut MobileContext<'world, 'frame, 'services>>,
    }

    impl MobileClient for CapturingScene<'_, '_, '_, '_> {
        fn input_state(&mut self) -> &mut InputState {
            &mut self.input
        }

        fn scene_touch(&mut self, event: TouchEvent) -> io::Result<bool> {
            if event.pointer == 0 {
                assert_eq!(self.input.pointer, event.position);
            }
            self.phases.push(event.phase);
            Ok(event.phase == TouchPhase::Down && event.pointer == 0)
        }

        fn take_actions(&mut self) -> Vec<MobileAction> {
            Vec::new()
        }

        fn with_mobile_context<R>(
            &mut self,
            run: impl FnOnce(&mut MobileContext<'_, '_, '_>) -> io::Result<R>,
        ) -> io::Result<R> {
            run(self
                .context
                .as_deref_mut()
                .expect("scene-owned gesture reached gameplay"))
        }

        fn input_events(&mut self, events: Vec<DesktopInputEvent>) -> io::Result<()> {
            assert!(events.is_empty());
            Ok(())
        }
    }

    #[test]
    fn menu_frame_preserves_pressed_button_and_focus_loss_cancels_it() -> io::Result<()> {
        use TouchPhase::*;
        super::super::movement::with_mobile_context(|ctx| {
            ctx.frame.state.set(crate::core::State::Menu, |_, _| {});
            let mut driver = MobileDriver::default();
            let mut client = CapturingScene {
                context: Some(ctx),
                ..Default::default()
            };
            let down = TouchEvent {
                phase: Down,
                pointer: 0,
                position: [110.0, 140.0],
                time_ns: 1,
            };
            driver.touch(down, &mut client)?;
            driver.update(2, 1.0, &mut client)?;
            assert_eq!(client.phases, [Down]);
            assert!(client.input.pressed(Key::MouseLeft));
            driver.touch(
                TouchEvent {
                    phase: Up,
                    time_ns: 3,
                    ..down
                },
                &mut client,
            )?;
            driver.touch(TouchEvent { time_ns: 4, ..down }, &mut client)?;
            driver.cancel(5, &mut client)?;
            assert_eq!(client.phases, [Down, Up, Down, Cancel]);
            assert!(!client.input.pressed(Key::MouseLeft));
            Ok(())
        })
    }

    #[test]
    fn scene_owns_the_pointer_until_up_or_cancel_even_if_only_down_was_handled() {
        use TouchPhase::*;
        let mut driver = MobileDriver::default();
        let mut client = CapturingScene::default();
        let phases = [Down, Drag, Up, Down, Drag, Cancel];
        for (index, phase) in phases.into_iter().enumerate() {
            let event = TouchEvent {
                phase,
                pointer: 0,
                position: [index as f32, 100.0],
                time_ns: index as u64,
            };
            driver.touch(event, &mut client).unwrap();
            assert_eq!(
                client.input.pressed(Key::MouseLeft),
                matches!(phase, Down | Drag)
            );
            client.input.end_frame();
        }
        assert_eq!(client.phases, phases);
        assert!(driver.contacts[0].is_none());
    }
}
