// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
// Source: core/src/mindustry/world/blocks/power/LightBlock.java
use super::{
    LogicBuild, LogicDisplayBuild, MemoryBuild, MessageBuild,
    runtime::{LogicDefinition, LogicRuntime, LogicState},
};
use crate::{
    EntityId, TilePosition,
    core::World,
    game::Rules,
    io::data::{Reads, Writes},
    logic::{AssembleError, GlobalVars},
    world::{Block, Building, building_ref::BuildingRef},
};
use std::io::{self, Read, Write};

impl LogicDefinition {
    /// Constructs a detached subclass. Display membership is installed only on placement.
    pub fn new_saved_state(
        &self,
        reference: BuildingRef,
        privileged: bool,
        globals: &GlobalVars,
    ) -> LogicState {
        match self {
            Self::Canvas(definition) => LogicState::Canvas(super::CanvasBuild::new(definition)),
            Self::TileableDisplay(_) => {
                LogicState::TileableDisplay(super::TileableLogicDisplayBuild::new(reference, -1))
            }
            Self::Light(_) => {
                LogicState::Light(crate::world::blocks::power::light_block::LightBuild::default())
            }
            Self::Processor(definition) => {
                LogicState::Processor(LogicBuild::new(definition, privileged, globals))
            }
            Self::Memory(definition) => {
                LogicState::Memory(MemoryBuild::new(definition.memory_capacity))
            }
            Self::Message(_) => LogicState::Message(MessageBuild::default()),
            Self::Display(_) => LogicState::Display(LogicDisplayBuild::new(reference, -1)),
        }
    }
}

impl LogicRuntime {
    /// SaveVersion.allBuildings retains the objects in read order, including
    /// objects subsequently removed by a map filter. Finish their same states.
    pub fn after_read_building_refs(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        rules: &Rules,
        references: &[crate::world::building_ref::BuildingRef],
    ) -> io::Result<()> {
        use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
        self.rules = rules.clone();
        for reference in references {
            let result =
                with_building_ref(
                    world,
                    units,
                    reference,
                    |target, world, units| match target {
                        BuildingRefTarget::Live(id) => {
                            let base = &world.buildings[&id];
                            let Some(definition) = self.definitions.get(&base.block.object_id())
                            else {
                                return Ok(());
                            };
                            let mut state = self.states.remove(&id).unwrap();
                            let result = state.finish_read(
                                &definition.borrow(),
                                base,
                                world,
                                rules,
                                &self.globals,
                                &|id| units.unit_ref(id),
                            );
                            self.states.insert(id, state);
                            result
                        }
                        BuildingRefTarget::Payload(payload) => {
                            let Some(definition) =
                                self.definitions.get(&payload.build.block.object_id())
                            else {
                                return Ok(());
                            };
                            payload.logic.as_mut().unwrap().finish_read(
                                &definition.borrow(),
                                &payload.build,
                                world,
                                rules,
                                &self.globals,
                                &|id| units.unit_ref(id),
                            )
                        }
                    },
                );
            result.map_err(|error: AssembleError| {
                io::Error::new(io::ErrorKind::InvalidData, error)
            })?;
        }
        Ok(())
    }
}

impl LogicState {
    pub fn version(&self) -> u8 {
        match self {
            Self::Canvas(_) | Self::Light(_) => 0,
            Self::TileableDisplay(_) => LogicDisplayBuild::VERSION,
            Self::Processor(_) => LogicBuild::VERSION,
            Self::Memory(_) => MemoryBuild::VERSION,
            Self::Message(_) => 0,
            Self::Display(_) => LogicDisplayBuild::VERSION,
        }
    }

    /// These fields are read directly from the stream, including in the
    /// detached MapIO preview where boxed object owners are not installed.
    pub(crate) fn read_without_objects<R: Read>(
        &mut self,
        definition: &LogicDefinition,
        input: &mut Reads<R>,
        revision: u8,
    ) -> io::Result<bool> {
        match (self, definition) {
            (Self::Canvas(state), LogicDefinition::Canvas(_)) => state.read_saved(input)?,
            (Self::Light(state), LogicDefinition::Light(_)) => state.read_saved(input)?,
            (Self::TileableDisplay(state), LogicDefinition::TileableDisplay(_)) => {
                state.read(input, revision)?;
            }
            (Self::Message(state), LogicDefinition::Message(_)) => state.read_saved(input)?,
            (Self::Display(state), LogicDefinition::Display(_)) => state.read(input, revision)?,
            (Self::Memory(state), LogicDefinition::Memory(_)) if revision == 0 => {
                state.read_v0(input)?;
            }
            (Self::Processor(_), LogicDefinition::Processor(_))
            | (Self::Memory(_), LogicDefinition::Memory(_)) => return Ok(false),
            _ => unreachable!("logic state belongs to its block definition"),
        }
        Ok(true)
    }

    pub fn read_saved<R: Read>(
        &mut self,
        definition: &LogicDefinition,
        block: &Block,
        input: &mut Reads<R>,
        revision: u8,
        content: &crate::io::type_io::ObjectContent<'_>,
        resolve: &impl Fn(crate::io::type_io::WireObject) -> io::Result<crate::io::type_io::Object>,
    ) -> io::Result<()> {
        if self.read_without_objects(definition, input, revision)? {
            return Ok(());
        }
        match (self, definition) {
            (Self::Processor(state), LogicDefinition::Processor(definition)) => {
                state.read_saved(input, revision, definition, block.privileged, content, resolve)
            }
            (Self::Memory(state), LogicDefinition::Memory(_)) => {
                state.read_saved(input, revision, content, resolve)
            }
            _ => unreachable!("logic state belongs to its block definition"),
        }
    }

    pub fn write_saved<W: Write>(
        &self,
        definition: &LogicDefinition,
        privileged: bool,
        output: &mut Writes<W>,
        building_position: &impl Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<()> {
        match (self, definition) {
            (Self::Canvas(state), LogicDefinition::Canvas(_)) => state.write_saved(output),
            (Self::Light(state), LogicDefinition::Light(_)) => state.write_saved(output),
            (Self::TileableDisplay(state), LogicDefinition::TileableDisplay(_)) => {
                state.write(output)
            }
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
        unit_exists: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) -> Result<(), AssembleError> {
        match (self, definition) {
            (Self::Processor(state), LogicDefinition::Processor(definition)) => state.finish_read(
                definition,
                building,
                world,
                rules,
                globals,
                unit_exists,
            ),
            (Self::Memory(state), LogicDefinition::Memory(_)) => {
                state.finish_read(&|position| world.current_build_ref(position), unit_exists);
                Ok(())
            }
            (Self::Message(_), LogicDefinition::Message(_))
            | (Self::Display(_), LogicDefinition::Display(_))
            | (Self::Canvas(_), LogicDefinition::Canvas(_))
            | (Self::Light(_), LogicDefinition::Light(_))
            | (Self::TileableDisplay(_), LogicDefinition::TileableDisplay(_)) => Ok(()),
            _ => unreachable!("logic state belongs to its block definition"),
        }
    }
}
