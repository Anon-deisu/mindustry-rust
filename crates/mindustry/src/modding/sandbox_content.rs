// Source: core/src/mindustry/world/blocks/sandbox/ItemSource.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidSource.java
// Source: core/src/mindustry/world/blocks/sandbox/ItemVoid.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidVoid.java
use crate::{
    type_::{ItemStore, LiquidStore},
    world::{
        Block, BlockClass,
        blocks::{
            distribution::runtime::LogisticsBlock,
            sandbox::{ItemSource, ItemVoid, LiquidSource, LiquidVoid},
        },
    },
};

/// The shared constructor applies this definition before reading declared fields.
/// The same definition supplies the source icon layers and the live building state.
pub(super) fn construct(class: BlockClass) -> (&'static str, LogisticsBlock) {
    match class {
        BlockClass::ItemSource => ("ItemSource", LogisticsBlock::ItemSource(ItemSource::default())),
        BlockClass::LiquidSource => ("LiquidSource", LogisticsBlock::LiquidSource(LiquidSource)),
        BlockClass::ItemVoid => ("ItemVoid", LogisticsBlock::ItemVoid(ItemVoid)),
        BlockClass::LiquidVoid => ("LiquidVoid", LogisticsBlock::LiquidVoid(LiquidVoid)),
        _ => unreachable!("sandbox constructor receives a source or void class"),
    }
}

pub(super) fn initialize(
    block: &mut Block,
    definition: &LogisticsBlock,
    items: &ItemStore,
    liquids: &LiquidStore,
) {
    // Block.init checks configuration key types, not the configurable flag.
    // Only the sources register Item.class or Liquid.class.
    let content_config = matches!(definition, LogisticsBlock::ItemSource(_) | LogisticsBlock::LiquidSource(_));
    block.initialize_content(items, liquids, content_config);
}
