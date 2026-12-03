// Source: core/src/mindustry/world/blocks/liquid/LiquidBlock.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
// Source: core/src/mindustry/world/blocks/liquid/ArmoredConduit.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidRouter.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidJunction.java
use crate::{
    ContentId,
    content::Blocks,
    core::World,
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

pub(super) fn initialize(world: &mut World, id: ContentId) {
    // Conduit.init performs super.init before nullable replacement resolution;
    // the remaining supported liquid classes inherit that base init unchanged.
    world.blocks[id as usize].initialize_content(&world.items, &world.liquids, false);
    let replacement = match &world.logistics.definitions[&id] {
        LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
            config.bridge_replacement
        }
        LogisticsBlock::LiquidBlock
        | LogisticsBlock::LiquidRouter(_)
        | LogisticsBlock::LiquidJunction => return,
        _ => unreachable!("liquid init requires its actual subtype"),
    };
    // LiquidBridge and BufferedItemBridge both inherit ItemBridge. A
    // DirectionLiquidBridge is not an ItemBridge and belongs in rotBridgeReplacement.
    let valid_bridge = replacement.is_some_and(|replacement| {
        matches!(
            world.logistics.definitions.get(&replacement),
            Some(
                LogisticsBlock::ItemBridge(_)
                    | LogisticsBlock::BufferedItemBridge(_)
                    | LogisticsBlock::LiquidBridge(_)
            )
        )
    });
    let (LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config)) =
        world.logistics.definitions.get_mut(&id).unwrap()
    else {
        unreachable!()
    };
    if config.junction_replacement.is_none() {
        config.junction_replacement = Some(Blocks::LIQUID_JUNCTION);
    }
    if !valid_bridge {
        config.bridge_replacement = Some(Blocks::BRIDGE_CONDUIT);
    }
}
