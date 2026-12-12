// Source: core/src/mindustry/input/MobileInput.java; ClientLauncher input lifecycle.
//! Native touch transport around the canonical MobileInput and simulation.
use crate::{
    client_input::Touch,
    mobile_gestures::{MobileGesture, MobileGestures},
};
use mindustry::{
    ContentId,
    arc::math::Vec2,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentValue,
    entities::{CombatWorld, UnitWorld, entity_pool::EntityHandle},
    input::{
        MobileInput,
        mobile_input::{MobileGestureEvent, MobileUpdateView},
    },
    ui::fragments::{
        block_config_fragment::BlockConfigFragment,
        block_inventory_fragment::BlockInventoryFragment,
    },
    world::{TILE_SIZE, meta::VisibilityContext},
};
use std::{io, time::Instant};

pub struct NativeMobileInput {
    pub controller: MobileInput,
    gestures: MobileGestures,
    destroy_listener: crate::native_mobile_destroy::MobileUnitDestroyListener,
    pub pointer: [f32; 2],
}

/// Values from the current surface, camera and scene, never a second game world.
pub struct MobileGestureView<'a> {
    pub camera: &'a mut Vec2,
    pub camera_size: Vec2,
    /// Last rendered projection, including the pixelator's snapped origin.
    pub projection: mindustry::graphics::Viewport,
    pub screen_size: Vec2,
    pub renderer_scale: f32,
    pub scene_has_mouse: bool,
    pub scene_has_dialog: bool,
    pub scene_has_keyboard: bool,
    pub renderer_is_cutscene: bool,
    pub double_tap_mine: bool,
    pub diagonal: bool,
    pub swap_diagonal: bool,
    pub conveyor_pathfinding: bool,
    pub block_replace: bool,
}

impl MobileGestureView<'_> {
    fn world_point(&self, point: [f32; 2]) -> Vec2 {
        Vec2::new(
            self.projection.x + (point[0] / self.screen_size.x - 0.5) * self.projection.width,
            self.projection.y + (point[1] / self.screen_size.y - 0.5) * self.projection.height,
        )
    }
}

/// Renderer scale and network ping are consumed by Application after frame borrows end.
#[derive(Default)]
#[must_use]
pub struct MobileGestureOutput {
    pub renderer_scale: Option<f32>,
    pub pings: Vec<Vec2>,
}

impl NativeMobileInput {
    pub fn new(
        ui_scale: f32,
        events: &mindustry::core::simulation_events::SimulationEventBus,
    ) -> Self {
        Self {
            controller: MobileInput::new(ui_scale),
            gestures: MobileGestures::default(),
            destroy_listener: crate::native_mobile_destroy::MobileUnitDestroyListener::register(
                events,
            ),
            pointer: [0.0; 2],
        }
    }

    pub fn touched_primary(&self) -> bool {
        self.gestures.pointer_position(0).is_some()
    }

    pub fn drain_simulation_events(&mut self) {
        self.destroy_listener.drain(&mut self.controller);
    }

    pub fn unregister(&self, events: &mindustry::core::simulation_events::SimulationEventBus) {
        self.destroy_listener.unregister(events);
    }

    /// The returned schematic is opened with SchematicsDialog::show_capture_save.
    /// Pass the consumed flag to scene ownership before dispatching world gestures.
    pub fn ui_input(
        &mut self,
        event: &mindustry::ui::UiInput,
        pointer: [f32; 2],
        view: &mindustry::input::mobile_input::MobileUiView,
        logic: &mut mindustry::core::Logic,
        player_id: mindustry::EntityId,
        settings: &mut mindustry::arc::settings::Settings,
    ) -> io::Result<(bool, Option<mindustry::game::SchematicHandle>)> {
        let (consumed, action) = self.controller.mobile_ui_input(
            event,
            pointer,
            view,
            logic.players.player(player_id),
            &logic.world,
            &logic.units,
            settings,
        );
        let saved = match action {
            Some(action) => {
                let visibility = logic.build_visibility();
                let environment = mindustry::world::build::BuildEnvironment {
                    state: &logic.state,
                    fog: &logic.fog,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(),
                    sun_id: mindustry::content::Planets::SUN,
                };
                self.controller.apply_mobile_ui_action(
                    action,
                    logic.players.player(player_id),
                    &mut logic.world,
                    &mut logic.units,
                    &environment,
                    settings,
                )?
            }
            None => None,
        };
        Ok((consumed, saved))
    }

    /// Poll even when no touch moved, so a stationary long press fires on time.
    pub fn poll_long_press(&mut self, now: Instant) -> Option<MobileGesture> {
        self.gestures.poll_long_press(now)
    }

    /// Dispatch a due long press before calling this, as in Arc's input multiplexer.
    pub fn touch(&mut self, touch: Touch, height: f32, now: Instant) -> Vec<MobileGesture> {
        let gestures = self.gestures.touch(touch, height, now);
        for gesture in &gestures {
            match gesture {
                MobileGesture::TouchDown { pointer: 0, point }
                | MobileGesture::TouchDragged { pointer: 0, point }
                | MobileGesture::TouchUp { pointer: 0, point, .. } => self.pointer = *point,
                _ => {}
            }
        }
        gestures
    }

    /// Suppress world gesture recognition for a UI-owned contact while retaining
    /// native pointer IDs and positions for its subsequent move/up events.
    pub fn cancel_world_gesture(&mut self) {
        self.gestures.cancel();
    }

    pub fn focus_lost(&mut self) {
        self.gestures.reset();
        self.controller.cancel_ui_touch();
        self.controller.cancel_touch();
    }

    pub fn update(
        &mut self,
        view: &mut MobileUpdateView<'_>,
        player: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        visibility: &VisibilityContext,
        advanced: bool,
        sun: ContentId,
    ) -> io::Result<f32> {
        self.drain_simulation_events();
        view.pointer_screen = Vec2::new(self.pointer[0], self.pointer[1]);
        view.touched_primary = self.touched_primary();
        let result = self.controller.update(
            view, player, world, units, combat, frame, visibility, advanced, sun,
        );
        self.drain_simulation_events();
        result
    }

    pub fn dispatch(
        &mut self,
        gesture: MobileGesture,
        view: &mut MobileGestureView<'_>,
        player: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        visibility: &VisibilityContext,
        advanced: bool,
        sun: ContentId,
        config: &mut BlockConfigFragment,
        inventory: &mut BlockInventoryFragment,
        unlock_events: &mut Vec<ContentValue>,
    ) -> io::Result<MobileGestureOutput> {
        self.drain_simulation_events();
        let mut output = MobileGestureOutput::default();
        let locked = self.controller.handler.locked(view.renderer_is_cutscene);
        match gesture {
            MobileGesture::TouchDown { pointer, point } => {
                if pointer == 0 {
                    self.pointer = point;
                }
                self.controller.touch_down(
                    view.world_point(point),
                    pointer as i32,
                    view.scene_has_mouse,
                    frame.services.settings.get_bool("keyboard"),
                    locked,
                    world,
                    units,
                    frame,
                    player,
                );
            }
            MobileGesture::TouchDragged { pointer, point } => {
                if pointer == 0 {
                    self.pointer = point;
                }
            }
            MobileGesture::TouchUp {
                pointer,
                point,
                any_touch,
                cancelled,
            } => {
                if pointer == 0 {
                    self.pointer = point;
                }
                if cancelled {
                    self.controller.cancel_ui_touch();
                    self.controller.cancel_touch();
                    self.controller.down = any_touch;
                } else {
                    self.controller.touch_up(
                        view.world_point(point),
                        view.renderer_scale,
                        any_touch,
                        *view.camera,
                        world,
                        units,
                        combat,
                        frame,
                        player,
                        visibility,
                        advanced,
                        sun,
                    )?;
                }
            }
            MobileGesture::Tap { point, count } => {
                let events = self.controller.tap(
                    view.world_point(point),
                    point,
                    count,
                    view.scene_has_mouse,
                    locked,
                    view.double_tap_mine,
                    world,
                    units,
                    combat,
                    frame,
                    player,
                    visibility,
                    advanced,
                    sun,
                    config,
                    unlock_events,
                )?;
                for event in events {
                    match event {
                        MobileGestureEvent::TappedBuilding(reference) => {
                            mindustry::world::blocks::defense::runtime::DefenseRuntime::tapped_door(world, units, combat, frame, &reference)?;
                        }
                        MobileGestureEvent::ShowInventory(id) => {
                            let block = world.resolve_block(&world.buildings[&id].block);
                            let accessible = world
                                .logistics
                                .is_accessible(block)
                                .unwrap_or_else(|| block.is_accessible());
                            inventory.show_for(world, units, id, accessible);
                        }
                        MobileGestureEvent::HideInventory => inventory.hide(),
                        MobileGestureEvent::PingLocation(point) => output.pings.push(point),
                    }
                }
            }
            MobileGesture::LongPress { point } => {
                let handled = self.controller.long_press(
                    view.world_point(point),
                    view.scene_has_mouse,
                    locked,
                    world,
                    units,
                    frame,
                    player,
                    visibility,
                    advanced,
                    sun,
                    view.diagonal,
                    view.swap_diagonal,
                    view.conveyor_pathfinding,
                    view.block_replace,
                )?;
                self.gestures.long_press_result(handled);
            }
            MobileGesture::Pan { delta, .. } => {
                let world_size = Vec2::new(
                    world.width() as f32 * TILE_SIZE,
                    world.height() as f32 * TILE_SIZE,
                );
                self.controller.pan(
                    Vec2::new(delta[0], delta[1]),
                    view.camera,
                    view.screen_size.x,
                    view.camera_size,
                    world_size,
                    view.scene_has_dialog,
                    frame.services.settings.get_bool("keyboard"),
                    locked,
                    self.gestures.second_touch(),
                );
            }
            MobileGesture::PanStop { .. } => {
                self.controller.pan_stop();
            }
            MobileGesture::Zoom {
                initial_distance,
                distance,
            } => {
                output.renderer_scale = self.controller.zoom(
                    initial_distance,
                    distance,
                    view.renderer_scale,
                    frame.services.settings.get_bool("keyboard"),
                );
            }
            // Arc invokes the inherited empty pinchStop; touchUp records lastZoom.
            MobileGesture::PinchStop => {}
        }
        self.drain_simulation_events();
        Ok(output)
    }
}
