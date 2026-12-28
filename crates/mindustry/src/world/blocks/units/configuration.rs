// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
use super::{UnitDefinition, UnitState};
use crate::{
    ContentId,
    arc::math::Vec2,
    core::World,
    ctype::ContentType,
    io::type_io::Object,
    type_::UnitType,
    world::{Block, Building},
};
use std::{collections::BTreeMap, sync::Arc};
impl UnitDefinition {
    pub fn configure(
        &self,
        base: &Block,
        state: &mut UnitState,
        value: &Object,
        unit_types: &BTreeMap<ContentId, Arc<UnitType>>,
    ) -> bool {
        match (self, state, value) {
            (Self::Factory(config), UnitState::Factory(state), Object::Integer(plan)) => {
                state.configure_plan(config, base, unit_types, *plan)
            }
            (
                Self::Factory(config),
                UnitState::Factory(state),
                Object::Content(ContentType::Unit, unit),
            ) => state.configure_unit(config, base, unit_types, *unit),
            (Self::Factory(_), UnitState::Factory(state), Object::UnitCommand(command)) => {
                state.command = Some(*command as ContentId)
            }
            (
                Self::Factory(_),
                UnitState::Factory(state),
                Object::Content(ContentType::UnitCommand, command),
            ) => state.command = Some(*command),
            (Self::Factory(_), UnitState::Factory(state), Object::Null) => state.command = None,
            (
                Self::Reconstructor(_),
                UnitState::Reconstructor(state),
                Object::UnitCommand(command),
            ) => state.command = Some(*command as ContentId),
            (
                Self::Reconstructor(_),
                UnitState::Reconstructor(state),
                Object::Content(ContentType::UnitCommand, command),
            ) => state.command = Some(*command),
            (Self::Reconstructor(_), UnitState::Reconstructor(state), Object::Null) => {
                state.command = None
            }
            _ => return false,
        }
        true
    }
    pub fn configuration(&self, state: &UnitState) -> Object {
        match (self, state) {
            (Self::Factory(_), UnitState::Factory(state)) => Object::Integer(state.current_plan),
            (Self::Reconstructor(_), UnitState::Reconstructor(state)) => state
                .command
                .map_or(Object::Null, |command| Object::UnitCommand(command as u16)),
            (Self::Block(_), UnitState::Block(_))
            | (Self::Assembler(_), UnitState::Assembler(_))
            | (Self::AssemblerModule(_), UnitState::AssemblerModule(_)) => Object::Null,
            _ => unreachable!("unit definition matches state"),
        }
    }
    pub fn on_command(
        &self,
        state: &mut UnitState,
        world: &World,
        units: &crate::entities::UnitWorld,
        building: &Building,
        target: &crate::world::command_building::CommandPositionRef,
    ) {
        match (self, state) {
            (Self::Factory(_), UnitState::Factory(state)) => {
                state.on_command(world, units, building, &world.unit_commands, target)
            }
            (Self::Reconstructor(_), UnitState::Reconstructor(state)) => {
                state.on_command(world, units, building, &world.unit_commands, target)
            }
            (Self::Assembler(_), UnitState::Assembler(state)) => {
                state.command_position = Some(target.clone())
            }
            (Self::Block(_), UnitState::Block(_))
            | (Self::AssemblerModule(_), UnitState::AssemblerModule(_)) => {}
            _ => unreachable!("unit definition matches state"),
        }
    }
}
