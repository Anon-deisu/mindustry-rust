// Source: core/src/mindustry/world/blocks/distribution/StackConveyor.java
// Source: core/src/mindustry/world/blocks/distribution/StackRouter.java
// Source: core/src/mindustry/world/blocks/distribution/DuctRouter.java
use crate::{
    type_::{ItemStore, LiquidStore},
    world::{
        Block, BlockClass,
        blocks::distribution::{StackConveyor, StackRouter, runtime::LogisticsBlock},
    },
};

// block_content_init applies this definition once, before deferred field reads.
pub(super) fn construct(class: BlockClass) -> (&'static str, LogisticsBlock) {
    match class {
        BlockClass::StackConveyor => (
            "StackConveyor",
            LogisticsBlock::StackConveyor(StackConveyor::default()),
        ),
        BlockClass::StackRouter => (
            "StackRouter",
            LogisticsBlock::StackRouter(StackRouter::default()),
        ),
        _ => unreachable!("stack transport constructor requires a stack transport class"),
    }
}

pub(super) fn initialize(
    block: &mut Block,
    definition: &LogisticsBlock,
    items: &ItemStore,
    liquids: &LiquidStore,
) {
    // StackRouter inherits DuctRouter's Item.class configuration registration.
    block.initialize_content(items, liquids, matches!(definition, LogisticsBlock::StackRouter(_)));
}
