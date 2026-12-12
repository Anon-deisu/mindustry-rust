// Source: core/src/mindustry/world/blocks/power/{BeamNode,PowerDiode,LightBlock}.java
// Source: core/src/mindustry/mod/ContentParser.java
// Source: annotations/src/main/java/mindustry/annotations/misc/LoadRegionProcessor.java
use crate::{
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    type_::{ItemStore, LiquidStore},
    world::{
        Block, BlockClass,
        blocks::{
            distribution::runtime::LogisticsBlock,
            logic::runtime::LogicDefinition,
            power::{BeamNode, PowerDiode},
        },
    },
};

// The common logistics constructor applies the defaults before readFields.
pub(super) fn construct(class: BlockClass) -> (&'static str, LogisticsBlock) {
    match class {
        BlockClass::BeamNode => ("BeamNode", LogisticsBlock::BeamNode(BeamNode::default())),
        BlockClass::PowerDiode => ("PowerDiode", LogisticsBlock::PowerDiode(PowerDiode)),
        _ => unreachable!(),
    }
}

pub(super) fn initialize(
    block: &mut Block,
    definition: &LogisticsBlock,
    items: &ItemStore,
    liquids: &LiquidStore,
) {
    // PowerDiode inherits Block.init. BeamNode expands clipSize only after
    // Block.init has computed lightClipSize and applied the final consumers.
    block.initialize_content(items, liquids, false);
    if let LogisticsBlock::BeamNode(beam) = definition {
        beam.init(block);
    }
}

pub(super) fn read_region(
    world: &World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    headless: bool,
) -> Result<bool, String> {
    let declared = match name {
        "laser" | "laserEnd" => matches!(
            world.logistics.definition(reference).as_deref(), Some(LogisticsBlock::BeamNode(_))
        ),
        "arrow" => matches!(
            world.logistics.definition(reference).as_deref(), Some(LogisticsBlock::PowerDiode(_))
        ),
        "topRegion" => world.processors.definitions.get(&reference.object_id())
            .is_some_and(|handle| matches!(&*handle.borrow(), LogicDefinition::Light(_))),
        _ => return Ok(false),
    };
    // ContentParser reads a scalar when an atlas exists. Block.load then
    // replaces these fields with @Load regions. The existing draw paths
    // resolve -beam, -beam-end, -arrow and -top against the live atlas.
    if declared && !headless {
        super::patch_fields::string(value)?;
    }
    Ok(declared)
}
