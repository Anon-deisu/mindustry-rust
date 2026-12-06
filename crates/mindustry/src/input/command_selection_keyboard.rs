// Source: core/src/mindustry/input/DesktopInput.java:315-420.
use super::{
    Binding, DesktopInput, InputState, KeyBindings,
    command_selection_queries::{
        is_commandable_building, is_commandable_unit, selected_command_units,
    },
};
use crate::{
    TeamId,
    arc::{
        math::{Rect, Vec2},
        settings::Settings,
    },
    core::World,
    entities::{Unit, UnitWorld},
    game::GameState,
    graphics::Viewport,
    type_::UnitEntityKind,
    world::TILE_SIZE,
};

const CONTROL_GROUP_BINDINGS: [Binding; 10] = [
    Binding::BlockSelect01,
    Binding::BlockSelect02,
    Binding::BlockSelect03,
    Binding::BlockSelect04,
    Binding::BlockSelect05,
    Binding::BlockSelect06,
    Binding::BlockSelect07,
    Binding::BlockSelect08,
    Binding::BlockSelect09,
    Binding::BlockSelect10,
];

fn is_payload_unit(unit: &Unit) -> bool {
    matches!(
        unit.entity_kind,
        UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
    )
}

/// Called in the original commandMode / !hasField / !hasDialog branch.
/// `camera` is the actual camera position written by DesktopInput's camera phase.
pub fn update_keyboard_selection(
    desktop: &mut DesktopInput,
    input: &InputState,
    bindings: &KeyBindings,
    world: &World,
    units: &UnitWorld,
    state: &GameState,
    settings: &Settings,
    team: TeamId,
    view: Viewport,
    camera: &mut Vec2,
    now_millis: i64,
) {
    let bounds = Rect::new(
        view.x - view.width / 2.0,
        view.y - view.height / 2.0,
        view.width,
        view.height,
    );

    if input.tap(bindings, Binding::SelectAllUnits) {
        desktop.handler.command_units.borrow_mut().clear();
        desktop.handler.command_buildings.clear();
        if input.down(bindings, Binding::SelectAcrossScreen) {
            let mut selected = selected_command_units(
                world,
                units,
                team,
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                |_| true,
            );
            // This is a second removeAll pass over tmpUnits (Seq(false)),
            // after selectedCommandUnits already filtered commandability.
            let mut index = 0;
            while index < selected.len() {
                let unit = units.resolve_ref(world, &selected[index], None);
                if units.resolve_unit_type(unit.type_ref()).control_select_global {
                    index += 1;
                } else {
                    selected.swap_remove(index);
                }
            }
            desktop.handler.command_units.borrow_mut().extend(selected);
        } else if let Some(data) = state.teams.get(team) {
            let mut selected = desktop.handler.command_units.borrow_mut();
            for reference in &data.units {
                let unit = units.resolve_ref(world, reference, None);
                if is_commandable_unit(unit) && units.resolve_unit_type(unit.type_ref()).control_select_global
                {
                    selected.push(reference.clone());
                }
            }
        }
    }

    if input.tap(bindings, Binding::SelectAllUnitTransport) {
        desktop.handler.command_units.borrow_mut().clear();
        desktop.handler.command_buildings.clear();
        if input.down(bindings, Binding::SelectAcrossScreen) {
            let selected = selected_command_units(
                world,
                units,
                team,
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                is_payload_unit,
            );
            desktop.handler.command_units.borrow_mut().extend(selected);
        } else if let Some(data) = state.teams.get(team) {
            let mut selected = desktop.handler.command_units.borrow_mut();
            for reference in &data.units {
                let unit = units.resolve_ref(world, reference, None);
                if is_commandable_unit(unit) && is_payload_unit(unit) {
                    selected.push(reference.clone());
                }
            }
        }
    }

    if input.tap(bindings, Binding::SelectAllUnitFactories) {
        desktop.handler.command_units.borrow_mut().clear();
        desktop.handler.command_buildings.clear();
        if let Some(data) = state.teams.get(team) {
            for id in data.buildings().iter() {
                let building = &world.buildings[id];
                if is_commandable_building(world, building, &state.rules.borrow()) {
                    desktop
                        .handler
                        .command_buildings
                        .push(building.reference.clone());
                }
            }
        }
        if input.down(bindings, Binding::SelectAcrossScreen) {
            // commandBuildings is Seq(false): retainAll swaps the last member
            // into a removed slot and visits that slot again.
            let mut index = 0;
            while index < desktop.handler.command_buildings.len() {
                let reference = &desktop.handler.command_buildings[index];
                let building = world.resolve_building_ref(units, reference, None);
                let tile = world.resolve_tile(building.tile_ref());
                let hit_size = world.blocks.resolve(&tile.block).size as f32 * TILE_SIZE;
                if bounds.overlaps_xy(
                    building.x - hit_size / 2.0,
                    building.y - hit_size / 2.0,
                    hit_size,
                    hit_size,
                ) {
                    index += 1;
                } else {
                    desktop.handler.command_buildings.swap_remove(index);
                }
            }
        }
    }

    for (index, binding) in CONTROL_GROUP_BINDINGS.into_iter().enumerate() {
        if !input.tap(bindings, binding) {
            continue;
        }
        desktop.handler.control_groups[index].get_or_insert_with(Vec::new);
        let creating = input.down(bindings, Binding::CreateControlGroup);
        if creating {
            desktop.handler.control_groups[index]
                .as_mut()
                .unwrap()
                .clear();
            let ids = desktop
                .handler
                .command_units
                .borrow()
                .iter()
                .map(|reference| units.resolve_ref(world, reference, None).id)
                .collect::<Vec<_>>();
            if settings.get_bool_or("distinctcontrolgroups", true) {
                for group in desktop.handler.control_groups.iter_mut().flatten() {
                    // IntSeq.removeAll removes the first occurrence for each
                    // selected ID, preserving any remaining duplicate IDs.
                    for id in &ids {
                        if let Some(position) = group.iter().position(|member| member == id) {
                            group.remove(position);
                        }
                    }
                }
            }
            desktop.handler.control_groups[index]
                .as_mut()
                .unwrap()
                .extend(ids);
        }

        // Control groups intentionally store current network IDs in the source.
        // A selected Unit, in contrast, is retained by its original UnitRef.
        let group = desktop.handler.control_groups[index].as_mut().unwrap();
        group.retain(|id| {
            units
                .units
                .get(id)
                .is_some_and(|unit| is_commandable_unit(unit) && unit.is_valid())
        });

        if !group.is_empty() && !creating {
            desktop.handler.command_units.borrow_mut().clear();
            desktop.handler.command_buildings.clear();
            {
                let mut selected = desktop.handler.command_units.borrow_mut();
                for id in group.iter() {
                    if let Some(unit) = units.units.get(id) {
                        selected.push(unit.unit_ref());
                    }
                }
            }
            if desktop.last_ctrl_group == index
                && now_millis.wrapping_sub(desktop.last_ctrl_group_select_millis) < 400
            {
                let selected = desktop.handler.command_units.borrow();
                let (mut x, mut y) = (0.0, 0.0);
                for reference in selected.iter() {
                    let unit = units.resolve_ref(world, reference, None);
                    x += unit.x;
                    y += unit.y;
                }
                desktop.panning = true;
                *camera = Vec2::new(x / selected.len() as f32, y / selected.len() as f32);
            }
            desktop.last_ctrl_group = index;
            desktop.last_ctrl_group_select_millis = now_millis;
        }
    }
}
