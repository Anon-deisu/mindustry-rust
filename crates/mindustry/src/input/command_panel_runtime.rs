// Source: core/src/mindustry/ui/fragments/PlacementFragment.java:495-666
// Source: core/src/mindustry/input/InputHandler.java:setUnitCommandChunked/setUnitStanceChunked
//! The command panel reads the same selectedUnits sequence and controller bodies
//! as ordinary command selection. Only the existing remote-call wire arguments
//! are copied when the user chooses a command or stance.
use super::{CommandSelection, InputState, KeyBindings};
use crate::{
    ai::types::ControllerState,
    core::World,
    ctype::ContentRef,
    entities::{UnitWorld, units::unit_controller::UnitControllerKind},
    net::input_calls::InputCall,
    ui::{
        Bundle,
        fragments::command_panel::{
            CommandButtonView, CommandPanelAction, CommandPanelView, CommandUnitTypeView,
        },
    },
};
use std::collections::BTreeSet;

/// Builds the source's type rows in content-ID order. Commands follow each
/// distinct type's declared command order; stances follow selected-unit order.
/// Active toggles are the union of the actual selected CommandAI states.
pub fn build_command_panel_view(
    selection: &CommandSelection,
    world: &World,
    units: &UnitWorld,
    bundle: &Bundle,
) -> CommandPanelView {
    let selected = selection.borrow();
    let mut types: Vec<(ContentRef, usize)> = Vec::new();
    let mut active_commands = BTreeSet::new();
    let mut active_stances = BTreeSet::new();
    let mut used_stances = BTreeSet::new();
    let mut stance_ids = Vec::new();
    let mut stances_out = Vec::new();

    for reference in selected.iter() {
        let unit = units.resolve_ref(world, reference, None);
        let definition = units.resolve_unit_type(unit.type_ref());
        if let Some((_, count)) = types.iter_mut().find(|(kind, _)| kind == unit.type_ref()) {
            *count += 1;
        } else {
            types.push((unit.type_ref().clone(), 1));
        }

        let command = match (&unit.controller, units.controller_ref(world, reference)) {
            (UnitControllerKind::Command, Some(ControllerState::Command(ai))) => {
                let id = ai.current_command();
                active_commands.insert(id);
                for stance in &world.unit_stances.all {
                    if ai.stances.get(stance.id()) {
                        active_stances.insert(stance.id());
                    }
                }
                Some(&world.unit_commands[id as usize])
            }
            _ => None,
        };
        stances_out.clear();
        definition.get_unit_stances(unit, command, world, &mut stances_out);
        for &id in &stances_out {
            if used_stances.insert(id) {
                stance_ids.push(id);
            }
        }
    }
    types.sort_by_key(|(reference, _)| units.resolve_unit_type(reference).id());

    let mut used_commands = BTreeSet::new();
    let mut command_ids = Vec::new();
    let mut type_rows = Vec::with_capacity(types.len());
    for (reference, count) in types {
        let definition = units.resolve_unit_type(&reference);
        type_rows.push(CommandUnitTypeView {
            unit_type: reference,
            icon: definition.ui_icon.as_ref().unwrap().clone(),
            name: definition.localized_name.clone(),
            count,
        });
        for &id in &definition.commands {
            if used_commands.insert(id) {
                command_ids.push(id);
            }
        }
    }

    let commands = command_ids
        .into_iter()
        .map(|id| {
            let command = &world.unit_commands[id as usize];
            CommandButtonView {
                id,
                icon: command.get_icon(),
                tooltip: command.localized(bundle).to_owned(),
                checked: active_commands.contains(&id),
                enabled: true,
                keybind: command.keybind,
            }
        })
        .collect();
    let stances = stance_ids
        .into_iter()
        .map(|id| {
            let stance = &world.unit_stances.all[id as usize];
            CommandButtonView {
                id,
                icon: stance.get_icon(&world.items),
                tooltip: stance.localized(bundle, &world.items),
                checked: active_stances.contains(&id),
                enabled: true,
                keybind: stance.keybind,
            }
        })
        .collect();

    CommandPanelView {
        units: type_rows,
        commands,
        stances,
    }
}

/// The caller dispatches these through its existing InputCall path and emits
/// Trigger.unitCommandChange after a type-filter click, as PlacementFragment does.
#[derive(Default)]
pub struct CommandPanelApply {
    pub calls: Vec<InputCall>,
    pub selection_changed: bool,
}

pub fn apply_command_panel_action(
    selection: &CommandSelection,
    world: &World,
    units: &UnitWorld,
    action: &CommandPanelAction,
) -> CommandPanelApply {
    match action {
        CommandPanelAction::KeepType(kind) => {
            selection
                .borrow_mut()
                .retain(|reference| units.resolve_ref(world, reference, None).type_ref() == kind);
            CommandPanelApply {
                calls: Vec::new(),
                selection_changed: true,
            }
        }
        CommandPanelAction::RemoveType(kind) => {
            selection
                .borrow_mut()
                .retain(|reference| units.resolve_ref(world, reference, None).type_ref() != kind);
            CommandPanelApply {
                calls: Vec::new(),
                selection_changed: true,
            }
        }
        CommandPanelAction::SetCommand(command) => {
            let ids = selected_ids(selection, world, units, |reference| {
                let unit = units.resolve_ref(world, reference, None);
                units.resolve_unit_type(unit.type_ref()).allow_command(*command)
            });
            CommandPanelApply {
                calls: ids
                    .chunks(1000)
                    .map(|chunk| InputCall::SetUnitCommand {
                        unit_ids: chunk.to_vec(),
                        command: Some(*command),
                    })
                    .collect(),
                selection_changed: false,
            }
        }
        CommandPanelAction::SetStance { stance, enabled } => {
            let ids = selected_ids(selection, world, units, |reference| {
                let unit = units.resolve_ref(world, reference, None);
                let definition = units.resolve_unit_type(unit.type_ref());
                let command = match (&unit.controller, units.controller_ref(world, reference)) {
                    (UnitControllerKind::Command, Some(ControllerState::Command(ai))) => {
                        Some(&world.unit_commands[ai.current_command() as usize])
                    }
                    _ => None,
                };
                definition.allow_stance(unit, command, world, *stance)
            });
            CommandPanelApply {
                calls: ids
                    .chunks(1000)
                    .map(|chunk| InputCall::SetUnitStance {
                        unit_ids: chunk.to_vec(),
                        stance: Some(*stance),
                        enable: *enabled,
                    })
                    .collect(),
                selection_changed: false,
            }
        }
    }
}

fn selected_ids(
    selection: &CommandSelection,
    world: &World,
    units: &UnitWorld,
    allowed: impl Fn(&crate::entities::UnitRef) -> bool,
) -> Vec<i32> {
    selection
        .borrow()
        .iter()
        .filter(|reference| allowed(reference))
        .map(|reference| units.resolve_ref(world, reference, None).id)
        .collect()
}

/// PlacementFragment checks stance bindings first, then command bindings. The
/// original arrays include single entries even when their button row is hidden.
pub fn command_panel_shortcuts(
    view: &CommandPanelView,
    input: &InputState,
    bindings: &KeyBindings,
) -> Vec<CommandPanelAction> {
    let mut actions = Vec::new();
    for stance in &view.stances {
        if stance.keybind.is_some_and(|binding| input.tap(bindings, binding)) {
            actions.push(CommandPanelAction::SetStance {
                stance: stance.id,
                enabled: !stance.checked,
            });
        }
    }
    for command in &view.commands {
        if command.keybind.is_some_and(|binding| input.tap(bindings, binding)) {
            actions.push(CommandPanelAction::SetCommand(command.id));
        }
    }
    actions
}
