// Source: core/src/mindustry/input/InputHandler.java:963-967,1104-1208.
// Source: core/src/mindustry/input/DesktopInput.java:300-421,904-935.
use super::{
    Binding, BindingValue, DesktopInput, InputHandler, InputState, Key, KeyBindings,
    command_selection_keyboard::update_keyboard_selection,
    command_selection_queries::{
        is_commandable_building, is_commandable_unit, selected_command_buildings,
        selected_command_unit, selected_command_units, selected_enemy_unit,
    },
};
use crate::{
    TeamId,
    arc::{math::Vec2, settings::Settings},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld, comp::Player, entity_pool::EntityHandle},
    game::{GameState, Rules, event_type::Trigger},
    graphics::Viewport,
    net::input_calls::{InputCall, call_input},
};
use std::io;

impl DesktopInput {
    /// Resolve command mode once before the HUD polls the shared digit keys.
    /// Selection and double-tap centering still use the camera after its update.
    pub fn begin_command_selection(
        &mut self, input: &InputState, bindings: &KeyBindings,
        scene_has_field: bool, scene_has_dialog: bool, player: &Player,
        world: &World, units: &UnitWorld, state: &GameState, settings: &Settings,
        renderer_is_cutscene: bool,
    ) -> bool {
        self.handler.validate_command_buildings(player.team, world, units, &state.rules.borrow());
        if !self.handler.command_mode {
            self.handler.command_rect = false;
        }
        if let Some(reference) = &self.handler.spectating {
            let unit = units.resolve_ref(world, reference, None);
            if !Player::unit_valid(unit, world, units) || unit.team != player.team {
                self.handler.spectating = None;
            }
        }
        self.sync_player_unit(player);
        if units.network_client && player.dead(world, units) {
            self.handler.dropping_item = false;
        }
        // InputHandler.update and DesktopInput.update each query the predicates.
        if self.handler.locked(renderer_is_cutscene) { self.handler.block = None; }
        let locked = self.handler.locked(renderer_is_cutscene);
        let binding_key = |binding| match bindings.get(binding) {
            BindingValue::Key(key) => Some(key), BindingValue::Axis(_, _) => None,
        };
        let boost_conflict = !player.dead(world, units)
            && units.resolve_unit_type(player.unit(world, units).unwrap().type_ref()).can_boost
            && binding_key(Binding::CommandMode) == binding_key(Binding::Boost);
        if !locked && self.handler.block.is_none() && !scene_has_field && !scene_has_dialog && !boost_conflict {
            if settings.get_bool("commandmodehold") {
                self.handler.command_mode = input.down(bindings, Binding::CommandMode);
            } else if input.tap(bindings, Binding::CommandMode) { self.handler.command_mode = !self.handler.command_mode; }
        } else { self.handler.command_mode = false; }
        // selectedUnits is the source's ordered Seq; retain preserves its order.
        self.handler.command_units.borrow_mut().retain(|reference| {
            let unit = units.resolve_ref(world, reference, None);
            is_commandable_unit(unit) && unit.is_valid() && unit.team == player.team
        });
        locked
    }

    /// Uses the real camera bounds and the original shared selectedUnits Seq.
    pub fn update_command_selection(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        scene_has_field: bool,
        scene_has_dialog: bool,
        world: &World,
        units: &UnitWorld,
        state: &GameState,
        settings: &Settings,
        team: TeamId,
        view: Viewport,
        camera: &mut Vec2,
        now_millis: i64,
    ) {
        if self.handler.command_mode && !scene_has_field && !scene_has_dialog {
            update_keyboard_selection(
                self, input, bindings, world, units, state, settings, team,
                view, camera, now_millis,
            );
        }
    }

    pub(crate) fn select_units_rect(
        &mut self,
        point: Vec2,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        self.handler.select_units_rect(point, world, units, combat, frame, player)
    }

    /// Invoked by the actual GestureDetector tap callback, before update polls
    /// keyRelease. No simulation state is synthesized to select a unit.
    pub fn command_tap(
        &mut self,
        count: i32,
        button: Key,
        point: Vec2,
        view: Viewport,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        if !self.handler.command_mode { return Ok(()); }
        self.handler.tapped_one = true;
        if button != Key::MouseLeft { return Ok(()); }
        let team = frame.players.resolve_handle(player).team;
        if count >= 2 {
            if let Some(reference) = selected_command_unit(world, units, team, point.x, point.y) {
                let type_ref = units.resolve_ref(world, &reference, None).type_ref().clone();
                self.handler.command_units.borrow_mut().clear();
                let selected = selected_command_units(
                    world, units, team, view.x - view.width / 2.0,
                    view.y - view.height / 2.0, view.width, view.height,
                    |unit| unit.type_ref() == &type_ref,
                );
                self.handler.command_units.borrow_mut().extend(selected);
                frame.fire_trigger(world, units, combat, Trigger::UnitCommandChange)?;
            }
        } else {
            if let Some(reference) = selected_command_unit(world, units, team, point.x, point.y) {
                let mut selected = self.handler.command_units.borrow_mut();
                if let Some(index) = selected.iter().position(|other| other == &reference) {
                    selected.remove(index);
                } else {
                    selected.push(reference);
                }
                self.handler.command_buildings.clear();
            } else {
                self.handler.command_units.borrow_mut().clear();
                let reference = world.tile_world(point.x, point.y).and_then(|tile| tile.build.clone());
                if let Some(reference) = reference.filter(|reference| {
                    let building = world.resolve_building_ref(units, reference, None);
                    building.team == team && is_commandable_building(world, building, &frame.state.rules.borrow())
                }) {
                    if let Some(index) = self.handler.command_buildings.iter().position(|other| other == &reference) {
                        self.handler.command_buildings.swap_remove(index);
                    } else {
                        self.handler.command_buildings.push(reference);
                    }
                } else {
                    self.handler.command_buildings.clear();
                }
            }
            frame.fire_trigger(world, units, combat, Trigger::UnitCommandChange)?;
        }
        Ok(())
    }

    pub fn command_pointer_down(
        &mut self,
        button: Key,
        point: Vec2,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
        bindings: &KeyBindings,
    ) -> io::Result<()> {
        if !self.handler.command_mode { return Ok(()); }
        if button == Key::MouseRight {
            self.command_tap_position(point, false, world, units, combat, frame, player)?;
        }
        if bindings.get(Binding::CommandQueue) == BindingValue::Key(button) {
            self.command_tap_position(point, true, world, units, combat, frame, player)?;
        }
        Ok(())
    }

    pub(crate) fn command_tap_position(
        &mut self,
        point: Vec2,
        queue: bool,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        self.handler.command_tap_position(point, queue, world, units, combat, frame, player)
    }
}

// The same InputHandler command state and algorithms serve desktop and mobile.
impl InputHandler {
    pub(crate) fn validate_command_buildings(
        &mut self,
        team: TeamId,
        world: &World,
        units: &UnitWorld,
        rules: &Rules,
    ) {
        let mut index = 0;
        while index < self.command_buildings.len() {
            let building = world.resolve_building_ref(
                units, &self.command_buildings[index], None,
            );
            if !world.building_is_valid(building)
                || !is_commandable_building(world, building, rules)
                || building.team != team
            {
                self.command_buildings.swap_remove(index);
            } else {
                index += 1;
            }
        }
    }

    pub(crate) fn select_units_rect(
        &mut self,
        point: Vec2,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        if self.command_mode && self.command_rect {
            if !self.tapped_one {
                let team = frame.players.resolve_handle(player).team;
                let selected = selected_command_units(
                    world, units, team,
                    self.command_rect_x, self.command_rect_y,
                    point.x - self.command_rect_x,
                    point.y - self.command_rect_y, |_| true,
                );
                // Pinned desktop inherits InputHandler.multiUnitSelect() == false.
                // Shift is not an additional selection toggle in this source.
                self.command_units.borrow_mut().clear();
                self.command_buildings.clear();
                self.command_units.borrow_mut().extend(selected);
                if self.command_units.borrow().is_empty() {
                    self.command_buildings.extend(selected_command_buildings(
                        world, units, team,
                        self.command_rect_x, self.command_rect_y,
                        point.x - self.command_rect_x,
                        point.y - self.command_rect_y, &frame.state.rules.borrow(),
                    ));
                }
                frame.fire_trigger(world, units, combat, Trigger::UnitCommandChange)?;
            }
            self.command_rect = false;
        }
        Ok(())
    }

    pub(crate) fn command_tap_position(
        &mut self,
        point: Vec2,
        queue: bool,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        if !self.command_mode { return Ok(()); }
        let team = frame.players.resolve_handle(player).team;
        if !self.command_units.borrow().is_empty() {
            let mut build_target = world.tile_world(point.x, point.y).and_then(|tile| tile.build.clone());
            let mut unit_target = None;
            if build_target.as_ref().is_none_or(|reference| {
                world.resolve_building_ref(units, reference, None).team == team
            }) {
                build_target = None;
                unit_target = selected_enemy_unit(world, units, team, point.x, point.y, frame.fog, frame.state);
            }
            // The source captures an int[] before dispatch. This is its actual
            // RPC wire argument, not a replacement selected-units collection.
            let ids = self.command_units.borrow().iter()
                .map(|reference| units.resolve_ref(world, reference, None).id).collect::<Vec<_>>();
            for (index, chunk) in ids.chunks(200).enumerate() {
                call_input(frame, world, units, combat, Some(player.id()), InputCall::CommandUnits {
                    unit_ids: chunk.to_vec(), build_target: build_target.clone(),
                    unit_target: unit_target.clone(), pos_target: Some(point),
                    queue_command: queue, final_batch: (index + 1) * 200 >= ids.len(),
                })?;
            }
        }
        if !self.command_buildings.is_empty() {
            let buildings = self.command_buildings.iter().map(|reference| {
                let building = world.resolve_building_ref(units, reference, None);
                world.resolve_tile(building.tile_ref()).pos()
            }).collect();
            call_input(frame, world, units, combat, Some(player.id()), InputCall::CommandBuilding {
                buildings,
                target: Some(crate::world::command_building::CommandPositionRef::new(
                    std::cell::RefCell::new(point),
                )),
            })?;
        }
        Ok(())
    }
}
