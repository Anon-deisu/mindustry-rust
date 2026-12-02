// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
use super::{
    LogicBuild, LogicDisplayBuild, MemoryBuild, MessageBuild,
    runtime::{LogicDefinition, LogicState},
};
use crate::{
    ContentId, EntityId, TilePosition,
    core::World,
    ctype::ContentType,
    game::Rules,
    io::data::{Reads, Writes},
    logic::{AssembleError, GlobalVars},
    world::{Block, Building},
};
use std::io::{self, Read, Write};

impl LogicDefinition {
    /// Constructs a detached subclass. Display membership is installed only on placement.
    pub fn new_saved_state(
        &self,
        id: EntityId,
        privileged: bool,
        globals: &GlobalVars,
    ) -> LogicState {
        match self {
            Self::Processor(definition) => {
                LogicState::Processor(LogicBuild::new(definition, privileged, globals))
            }
            Self::Memory(definition) => {
                LogicState::Memory(MemoryBuild::new(definition.memory_capacity))
            }
            Self::Message(_) => LogicState::Message(MessageBuild::default()),
            Self::Display(_) => LogicState::Display(LogicDisplayBuild::new(id, -1)),
        }
    }
}

impl LogicState {
    pub fn version(&self) -> u8 {
        match self {
            Self::Processor(_) => LogicBuild::VERSION,
            Self::Memory(_) => MemoryBuild::VERSION,
            Self::Message(_) => 0,
            Self::Display(_) => LogicDisplayBuild::VERSION,
        }
    }

    pub fn read_saved<R: Read>(
        &mut self,
        definition: &LogicDefinition,
        block: &Block,
        input: &mut Reads<R>,
        revision: u8,
    ) -> io::Result<()> {
        match (self, definition) {
            (Self::Processor(state), LogicDefinition::Processor(definition)) => {
                state.read_saved(input, revision, definition, block.privileged)
            }
            (Self::Memory(state), LogicDefinition::Memory(_)) => state.read_saved(input, revision),
            (Self::Message(state), LogicDefinition::Message(_)) => state.read_saved(input),
            (Self::Display(state), LogicDefinition::Display(_)) => state.read(input, revision),
            _ => unreachable!("logic state belongs to its block definition"),
        }
    }

    pub fn write_saved<W: Write>(
        &self,
        definition: &LogicDefinition,
        privileged: bool,
        output: &mut Writes<W>,
        building_position: &impl Fn(EntityId) -> Option<TilePosition>,
    ) -> io::Result<()> {
        match (self, definition) {
            (Self::Processor(state), LogicDefinition::Processor(definition)) => {
                state.write_saved(output, definition, privileged, building_position)
            }
            (Self::Memory(state), LogicDefinition::Memory(_)) => {
                state.write_saved(output, building_position)
            }
            (Self::Message(state), LogicDefinition::Message(_)) => state.write(output),
            (Self::Display(state), LogicDefinition::Display(_)) => state.write(output),
            _ => unreachable!("logic state belongs to its block definition"),
        }
    }

    pub fn finish_read(
        &mut self,
        definition: &LogicDefinition,
        building: &Building,
        world: &World,
        rules: &Rules,
        globals: &GlobalVars,
        content: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
        unit_exists: &impl Fn(EntityId) -> bool,
    ) -> Result<(), AssembleError> {
        match (self, definition) {
            (Self::Processor(state), LogicDefinition::Processor(definition)) => state.finish_read(
                definition,
                building,
                world,
                rules,
                globals,
                content,
                unit_exists,
            ),
            (Self::Memory(state), LogicDefinition::Memory(_)) => {
                state.finish_read(
                    content,
                    &|position| world.build_at(position).map(|building| building.id),
                    unit_exists,
                );
                Ok(())
            }
            (Self::Message(_), LogicDefinition::Message(_))
            | (Self::Display(_), LogicDefinition::Display(_)) => Ok(()),
            _ => unreachable!("logic state belongs to its block definition"),
        }
    }
}
