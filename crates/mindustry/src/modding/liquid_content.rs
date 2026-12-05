// Source: core/src/mindustry/world/blocks/liquid/LiquidBlock.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
// Source: core/src/mindustry/world/blocks/liquid/ArmoredConduit.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidRouter.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidJunction.java
use crate::{
    ContentId,
    content::Blocks,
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
    // Conduit.init performs super.init before nullable replacement resolution;
    // the remaining supported liquid classes inherit that base init unchanged.
    world
        .blocks
        .resolve_mut(reference)
        .initialize_content(&world.items, &world.liquids, false);
    let object_id = reference.object_id();
    let replacement = {
        let definition = world.logistics.definitions[&object_id].borrow();
        match &*definition {
            LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
                config.bridge_replacement.clone()
            }
            LogisticsBlock::LiquidBlock
            | LogisticsBlock::LiquidRouter(_)
            | LogisticsBlock::LiquidJunction => return,
            _ => unreachable!("liquid init requires its actual subtype"),
        }
    };
    // LiquidBridge and BufferedItemBridge both inherit ItemBridge. A
    // DirectionLiquidBridge is not an ItemBridge and belongs in rotBridgeReplacement.
    let valid_bridge = replacement.is_some_and(|replacement| {
        world
            .logistics
            .definitions
            .get(&replacement.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    LogisticsBlock::ItemBridge(_)
                        | LogisticsBlock::BufferedItemBridge(_)
                        | LogisticsBlock::LiquidBridge(_)
                )
            })
    });
    let junction = world.block_ref(Blocks::LIQUID_JUNCTION);
    let bridge = world.block_ref(Blocks::BRIDGE_CONDUIT);
    let mut definition = world.logistics.definitions[&object_id].borrow_mut();
    let (LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config)) =
        &mut *definition
    else {
        unreachable!()
    };
    if config.junction_replacement.is_none() {
        config.junction_replacement = Some(junction);
    }
    if !valid_bridge {
        config.bridge_replacement = Some(bridge);
    }
}
