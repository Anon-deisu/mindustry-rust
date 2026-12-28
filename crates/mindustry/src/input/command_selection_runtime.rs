// Source: core/src/mindustry/input/InputHandler.java:446-452,963-967,1104-1208.
// Source: core/src/mindustry/input/DesktopInput.java:313-421,904-935.
// Source: core/src/mindustry/input/MobileInput.java:600,704-708,799-805.
// Source: core/src/mindustry/ui/fragments/PlacementFragment.java:580-603,656-666.
use super::{
    Binding, BindingValue, DesktopInput, InputHandler, InputState, Key, KeyBindings,
    command_selection_keyboard::update_keyboard_selection,
    command_selection_queries::{
        is_commandable_building, is_commandable_unit, selected_command_buildings,
        selected_command_unit, selected_command_units, selected_enemy_unit,
    },
};
use crate::{
    ContentId, TeamId,
    ai::types::ControllerState,
    arc::{math::Vec2, settings::Settings},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitRef, UnitWorld, entity_pool::EntityHandle},
    game::{GameState, Rules, event_type::Trigger},
    graphics::Viewport,
    net::input_calls::{InputCall, call_input},
};
use std::io;

impl DesktopInput {
    pub(crate) fn validate_command_buildings(
        &mut self,
        team: TeamId,
        world: &World,
        units: &UnitWorld,
        rules: &Rules,
    ) {
        self.handler
            .validate_command_buildings(team, world, units, rules);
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
        self.handler.validate_command_units(team, world, units);
        if self.handler.command_mode && !scene_has_field && !scene_has_dialog {
            update_keyboard_selection(
                self, input, bindings, world, units, state, settings, team, view, camera,
                now_millis,
            );
        }
    }

    pub(crate) fn select_units_rect(
        &mut self,
        point: Vec2,
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        self.handler
            .select_units_rect(point, world, units, frame, player)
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
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        if !self.handler.command_mode {
            return Ok(());
        }
        self.handler.tapped_one = true;
        if button != Key::MouseLeft {
            return Ok(());
        }
        if count < 2 {
            return self
                .handler
                .tap_command_unit(point, world, units, frame, player);
        }
        let team = frame.players.resolve_handle(player).team;
        if let Some(reference) = selected_command_unit(world, units, team, point.x, point.y) {
            let type_id = units.resolve_ref(world, &reference, None).type_id;
            self.handler.command_units.borrow_mut().clear();
            let selected = selected_command_units(
                world,
                units,
                team,
                view.x - view.width / 2.0,
                view.y - view.height / 2.0,
                view.width,
                view.height,
                |unit| unit.type_id == type_id,
            );
            self.handler.command_units.borrow_mut().extend(selected);
            frame.fire_trigger(world, units, Trigger::UnitCommandChange)?;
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
        if !self.handler.command_mode {
            return Ok(());
        }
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
        self.handler
            .command_tap_position(point, queue, world, units, combat, frame, player)
    }
}

impl InputHandler {
    /// commandBuildings is an unordered Seq; validate the swapped-in entry next.
    pub(crate) fn validate_command_buildings(
        &mut self,
        team: TeamId,
        world: &World,
        units: &UnitWorld,
        rules: &Rules,
    ) {
        let mut index = 0;
        while index < self.command_buildings.len() {
            let building = world.resolve_building_ref(units, &self.command_buildings[index], None);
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

    /// selectedUnits is ordered and shared with objective readers.
    pub(crate) fn validate_command_units(
        &mut self,
        team: TeamId,
        world: &World,
        units: &UnitWorld,
    ) {
        self.command_units.borrow_mut().retain(|reference| {
            let unit = units.resolve_ref(world, reference, None);
            is_commandable_unit(unit) && unit.is_valid() && unit.team == team
        });
    }

    pub(crate) fn select_units_rect(
        &mut self,
        point: Vec2,
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        if self.command_mode && self.command_rect {
            if !self.tapped_one {
                let team = frame.players.resolve_handle(player).team;
                let (x, y) = (self.command_rect_x, self.command_rect_y);
                let (width, height) = (point.x - x, point.y - y);
                let selected =
                    selected_command_units(world, units, team, x, y, width, height, |_| true);
                // Both platforms inherit InputHandler.multiUnitSelect() == false.
                self.command_units.borrow_mut().clear();
                self.command_buildings.clear();
                self.command_units.borrow_mut().extend(selected);
                if self.command_units.borrow().is_empty() {
                    self.command_buildings.extend(selected_command_buildings(
                        world,
                        units,
                        team,
                        x,
                        y,
                        width,
                        height,
                        &frame.state.rules,
                    ));
                }
                frame.fire_trigger(world, units, Trigger::UnitCommandChange)?;
            }
            self.command_rect = false;
        }
        Ok(())
    }

    /// Only the desktop gesture callback sets tappedOne. A mobile long press
    /// must still be able to select a rectangle after a single tap.
    pub(crate) fn tap_command_unit(
        &mut self,
        point: Vec2,
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        if !self.command_mode {
            return Ok(());
        }
        let team = frame.players.resolve_handle(player).team;
        if let Some(reference) = selected_command_unit(world, units, team, point.x, point.y) {
            let mut selected = self.command_units.borrow_mut();
            if let Some(index) = selected.iter().position(|other| other == &reference) {
                selected.remove(index);
            } else {
                selected.push(reference);
            }
            self.command_buildings.clear();
        } else {
            self.command_units.borrow_mut().clear();
            let reference = world
                .tile_world(point.x, point.y)
                .and_then(|tile| tile.build.clone());
            if let Some(reference) = reference.filter(|reference| {
                let building = world.resolve_building_ref(units, reference, None);
                building.team == team
                    && is_commandable_building(world, building, &frame.state.rules)
            }) {
                if let Some(index) = self
                    .command_buildings
                    .iter()
                    .position(|other| other == &reference)
                {
                    self.command_buildings.swap_remove(index);
                } else {
                    self.command_buildings.push(reference);
                }
            } else {
                self.command_buildings.clear();
            }
        }
        frame.fire_trigger(world, units, Trigger::UnitCommandChange)
    }

    /// Resolve the whole ordered selection before the first synchronous RPC.
    /// The selectedUnits borrow must not survive a call into simulation events.
    fn selected_unit_ids(
        &self,
        world: &World,
        units: &UnitWorld,
        allowed: impl Fn(&UnitRef, &Unit) -> bool,
    ) -> Vec<i32> {
        self.command_units
            .borrow()
            .iter()
            .filter_map(|reference| {
                let unit = units.resolve_ref(world, reference, None);
                allowed(reference, unit).then_some(unit.id)
            })
            .collect()
    }

    pub fn set_unit_command_chunked(
        &self,
        command: ContentId,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        let ids = self.selected_unit_ids(world, units, |_, unit| {
            units.unit_type(unit.type_id).allow_command(command)
        });
        call_unit_chunks(
            &ids,
            1000,
            world,
            units,
            combat,
            frame,
            player,
            |unit_ids, _| InputCall::SetUnitCommand {
                unit_ids,
                command: Some(command),
            },
        )
    }

    pub fn set_unit_stance_chunked(
        &self,
        stance: ContentId,
        enable: bool,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player: &EntityHandle,
    ) -> io::Result<()> {
        let ids = self.selected_unit_ids(world, units, |reference, unit| {
            let current = match units.controller_ref(world, reference) {
                Some(ControllerState::Command(ai)) => {
                    Some(&world.unit_commands[ai.current_command() as usize])
                }
                _ => None,
            };
            units
                .unit_type(unit.type_id)
                .allow_stance(unit, current, world, stance)
        });
        call_unit_chunks(
            &ids,
            1000,
            world,
            units,
            combat,
            frame,
            player,
            |unit_ids, _| InputCall::SetUnitStance {
                unit_ids,
                stance: Some(stance),
                enable,
            },
        )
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
        if !self.command_mode {
            return Ok(());
        }
        let team = frame.players.resolve_handle(player).team;
        if !self.command_units.borrow().is_empty() {
            let mut build_target = world
                .tile_world(point.x, point.y)
                .and_then(|tile| tile.build.clone());
            let mut unit_target = None;
            if build_target.as_ref().is_none_or(|reference| {
                world.resolve_building_ref(units, reference, None).team == team
            }) {
                build_target = None;
                unit_target = selected_enemy_unit(
                    world,
                    units,
                    team,
                    point.x,
                    point.y,
                    frame.fog,
                    frame.state,
                );
            }
            let ids = self.selected_unit_ids(world, units, |_, _| true);
            call_unit_chunks(
                &ids,
                200,
                world,
                units,
                combat,
                frame,
                player,
                |unit_ids, final_batch| InputCall::CommandUnits {
                    unit_ids,
                    build_target: build_target.clone(),
                    unit_target: unit_target.clone(),
                    pos_target: Some(point),
                    queue_command: queue,
                    final_batch,
                },
            )?;
        }
        if !self.command_buildings.is_empty() {
            let buildings = self
                .command_buildings
                .iter()
                .map(|reference| {
                    let building = world.resolve_building_ref(units, reference, None);
                    world.resolve_tile(building.tile_ref()).pos()
                })
                .collect();
            call_input(
                frame,
                world,
                units,
                combat,
                Some(player.id()),
                InputCall::CommandBuilding {
                    buildings,
                    target: Some(crate::world::command_building::CommandPositionRef::new(
                        std::cell::RefCell::new(point),
                    )),
                },
            )?;
        }
        Ok(())
    }
}

fn call_unit_chunks(
    ids: &[i32],
    chunk_size: usize,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    player: &EntityHandle,
    request: impl Fn(Vec<i32>, bool) -> InputCall,
) -> io::Result<()> {
    let mut chunks = ids.chunks(chunk_size);
    while let Some(chunk) = chunks.next() {
        call_input(
            frame,
            world,
            units,
            combat,
            Some(player.id()),
            request(chunk.to_vec(), chunks.len() == 0),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entities::units::unit_controller::UnitControllerKind,
        game::team::{CRUX, SHARDED},
        type_::UnitType,
        world::{Block, BlockClass, BlockStore},
    };

    #[test]
    fn command_validation_preserves_the_shared_selection_and_rpc_order() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let world = World::new(blocks, 0, 0);
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            1,
        );
        let mut handler = InputHandler::default();
        let selected = handler.command_units.clone();
        let definition = UnitType::new(0, "unit");
        for id in [9, 4, 5, 6, 2] {
            let mut unit = Unit::new(id, &definition, if id == 6 { CRUX } else { SHARDED });
            unit.added = id != 4;
            unit.controller = if id == 5 {
                UnitControllerKind::Ground
            } else {
                UnitControllerKind::Command
            };
            selected.borrow_mut().push(unit.unit_ref());
            units.units.insert(id, unit);
        }

        handler.validate_command_units(SHARDED, &world, &units);
        assert_eq!(
            selected.borrow().as_slice(),
            &[units.units[&9].unit_ref(), units.units[&2].unit_ref()]
        );
        assert_eq!(
            handler.selected_unit_ids(&world, &units, |_, _| true),
            [9, 2]
        );
    }
}
