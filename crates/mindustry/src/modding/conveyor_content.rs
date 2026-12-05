// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/ArmoredConveyor.java
use crate::{
    ContentId,
    content::Blocks,
    core::World,
    ctype::ContentRef,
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

pub(super) fn initialize(world: &mut World, reference: &ContentRef) {
    // Conveyor.init invokes Block.init before resolving nullable replacements.
    world
        .blocks
        .resolve_mut(reference)
        .initialize_content(&world.items, &world.liquids, false);
    let object_id = reference.object_id();
    let replacement = {
        let definition = world.logistics.definitions[&object_id].borrow();
        match &*definition {
            LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => {
                config.bridge_replacement.clone()
            }
            _ => unreachable!("Conveyor init requires its actual subtype"),
        }
    };
    // LiquidBridge and BufferedItemBridge inherit ItemBridge in the original;
    // the other accepted class is DuctBridge, not its DirectionBridge parent.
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
                        | LogisticsBlock::DuctBridge(_)
                )
            })
    });
    let junction = world.block_ref(Blocks::JUNCTION);
    let bridge = world.block_ref(Blocks::ITEM_BRIDGE);
    let mut definition = world.logistics.definitions[&object_id].borrow_mut();
    let (LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config)) =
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
