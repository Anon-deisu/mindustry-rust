// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/mod/ContentParser.java
use super::Field;
use crate::world::{Block, blocks::logic::{LogicBlock, runtime::LogicDefinition}};

pub(super) fn construct(base: &mut Block) -> LogicDefinition {
    let processor = LogicBlock::default();
    processor.apply(base);
    LogicDefinition::Processor(processor)
}

// Bind the definition read by LogicBuild::new and valid_link. The live
// building owns its current ipt, program, tag and connections.
pub(super) fn field<'a>(processor: &'a mut LogicBlock, name: &str) -> Option<Field<'a>> {
    Some(match name {
        "maxInstructionScale" => Field::I32(&mut processor.max_instruction_scale),
        "instructionsPerTick" => Field::I32(&mut processor.instructions_per_tick),
        "maxInstructionsPerTick" => Field::I32(&mut processor.max_instructions_per_tick),
        "range" => Field::F32(&mut processor.range),
        _ => return None,
    })
}
