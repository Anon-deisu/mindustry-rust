// Source: core/src/mindustry/entities/comp/BuildingComp.java:onCommand
// Source: core/src/mindustry/world/blocks/{storage,units,payloads} commandPos fields.
use crate::{
    ContentId, TeamId,
    arc::math::Vec2,
    core::World,
    entities::UnitWorld,
    world::{
        BuildingRef,
        blocks::{
            distribution::runtime::LogisticsState,
            payloads::{PayloadExtraState, PayloadState, update::with_payload_state},
            units::UnitState,
        },
    },
};
use std::{cell::RefCell, rc::Rc};

/// Java's onCommand(Vec2) retains this same position object in each receiver.
/// Snapping one factory's command changes the position observed by every holder.
pub type CommandPositionRef = Rc<RefCell<Vec2>>;

/// Shared tail of UnitFactoryBuild and ReconstructorBuild.onCommand.
/// The receiver has already stored `target` before this original world query.
pub(crate) fn snap_to_building(
    world: &World,
    units: &UnitWorld,
    team: TeamId,
    command: Option<ContentId>,
    target: &CommandPositionRef,
) {
    if command.is_some_and(|command| world.unit_commands[command as usize].snap_to_building) {
        let position = *target.borrow();
        if let Some(reference) = world
            .tile_world(position.x, position.y)
            .and_then(|tile| tile.build.as_ref())
        {
            let other = world.resolve_building_ref(units, reference, None);
            if other.team == team {
                *target.borrow_mut() = Vec2::new(other.x, other.y);
            }
        }
    }
}

/// Building.onCommand virtual dispatch on the original live, carried or retired
/// receiver. No event runs until all short state/target borrows have ended.
pub fn on_command(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    target: &CommandPositionRef,
) {
    if let Some(LogisticsState::Core(core)) = world.logistics.states.get_ref_mut(reference) {
        core.command(target);
        return;
    }
    // A carried or retired Core keeps the same original subtype in its bundle.
    if let Some(payload) = world
        .building_ref_parts_mut(units)
        .find_payload(reference, None, None)
    {
        if let Some(LogisticsState::Core(core)) = payload.logistics.as_deref_mut() {
            core.command(target);
            return;
        }
    }

    let has_payload_state = if let Some((&id, _)) = world
        .buildings
        .iter()
        .find(|(_, building)| building.reference == *reference)
    {
        world.payloads.states.contains_key(&id)
    } else {
        world
            .building_ref_parts(units)
            .find_payload(reference)
            .unwrap()
            .payloads
            .is_some()
    };
    // BuildingComp.onCommand itself is empty. Only these concrete subclasses
    // own an override; commandable=true on another Block does not invent one.
    if !has_payload_state {
        return;
    }
    let snap = with_payload_state(
        world,
        units,
        reference,
        None,
        |building, state| match state {
            PayloadState::Units(UnitState::Factory(state)) => {
                state.command_position = Some(target.clone());
                Some((building.team, state.command))
            }
            PayloadState::Units(UnitState::Reconstructor(state)) => {
                state.command_position = Some(target.clone());
                Some((building.team, state.command))
            }
            PayloadState::Units(UnitState::Assembler(state)) => {
                state.command_position = Some(target.clone());
                None
            }
            PayloadState::Extra(PayloadExtraState::Source(state)) => {
                state.on_command(target);
                None
            }
            _ => None,
        },
    );
    if let Some((team, command)) = snap {
        snap_to_building(world, units, team, command, target);
    }
}
