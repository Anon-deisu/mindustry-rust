// Source: core/src/mindustry/world/blocks/liquid/LiquidBlock.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
// Source: core/src/mindustry/world/blocks/liquid/ArmoredConduit.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidRouter.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidJunction.java
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    world::{
        Block,
        blocks::{
            distribution::runtime::LogisticsBlock,
            liquid::{Conduit, LiquidRouter, armored_conduit},
        },
    },
};

/// Move the actual base definition and its subtype into their canonical owners.
pub(super) fn construct(class: &str, id: ContentId, name: &str) -> (Block, LogisticsBlock) {
    let mut base = Block::new(id, name);
    let definition = match class {
        "LiquidBlock" => LogisticsBlock::LiquidBlock,
        "Conduit" => LogisticsBlock::Conduit(Conduit::default()),
        "ArmoredConduit" => LogisticsBlock::ArmoredConduit(armored_conduit::defaults()),
        "LiquidRouter" => LogisticsBlock::LiquidRouter(LiquidRouter::default()),
        "LiquidJunction" => LogisticsBlock::LiquidJunction,
        _ => unreachable!("liquid constructor requires its resolved concrete class"),
    };
    base.subclass = Some(class.into());
    definition.apply(&mut base);
    (base, definition)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) {
    crate::world::blocks::distribution::transport_init::initialize(world, reference);
}
