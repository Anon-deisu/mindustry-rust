// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/ArmoredConveyor.java
use crate::{
    ContentId,
    content::Blocks,
    core::World,
    world::{
        Block,
        blocks::distribution::{Conveyor, runtime::LogisticsBlock},
    },
};

pub(super) fn construct(id: ContentId, name: &str, armored: bool) -> (Block, LogisticsBlock) {
    let mut base = Block::new(id, name);
    let definition = if armored {
        LogisticsBlock::ArmoredConveyor(Conveyor::default())
    } else {
        LogisticsBlock::Conveyor(Conveyor::default())
    };
    base.subclass = Some(
        if armored {
            "ArmoredConveyor"
        } else {
            "Conveyor"
        }
        .into(),
    );
    definition.apply(&mut base);
    (base, definition)
}

pub(super) fn initialize(world: &mut World, id: ContentId) {
    // Conveyor.init invokes Block.init before resolving nullable replacements.
    world.blocks[id as usize].initialize_content(&world.items, &world.liquids, false);
    let replacement = match &world.logistics.definitions[&id] {
        LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => {
            config.bridge_replacement
        }
        _ => unreachable!("Conveyor init requires its actual subtype"),
    };
    // LiquidBridge and BufferedItemBridge inherit ItemBridge in the original;
    // DuctBridge inherits DirectionBridge, while DirectionLiquidBridge does not.
    let valid_bridge = replacement.is_some_and(|replacement| {
        matches!(
            world.logistics.definitions.get(&replacement),
            Some(
                LogisticsBlock::ItemBridge(_)
                    | LogisticsBlock::BufferedItemBridge(_)
                    | LogisticsBlock::LiquidBridge(_)
                    | LogisticsBlock::DuctBridge(_)
            )
        )
    });
    let (LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config)) =
        world.logistics.definitions.get_mut(&id).unwrap()
    else {
        unreachable!()
    };
    if config.junction_replacement.is_none() {
        config.junction_replacement = Some(Blocks::JUNCTION);
    }
    if !valid_bridge {
        config.bridge_replacement = Some(Blocks::ITEM_BRIDGE);
    }
}
