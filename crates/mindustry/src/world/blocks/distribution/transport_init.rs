// Source: core/src/mindustry/world/blocks/distribution/{Conveyor,Duct}.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
use crate::{content::Blocks, core::World, ctype::ContentRef};

use super::runtime::LogisticsBlock;

/// The shared original init path for built-in and declared transport blocks.
/// All content fields and forward declarations exist before this is called.
pub(crate) fn initialize(world: &mut World, reference: &ContentRef) {
    // Each of these subclasses calls super.init() before resolving replacements.
    world
        .blocks
        .resolve_mut(reference)
        .initialize_content(&world.items, &world.liquids, false);

    let definition = world.logistics.definitions[&reference.object_id()].clone();
    let (junction, bridge, accepts_duct_bridge) = match &*definition.borrow() {
        LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_) => {
            (Some(Blocks::JUNCTION), Blocks::ITEM_BRIDGE, true)
        }
        // The original Duct.junctionReplacement assignment is commented out.
        LogisticsBlock::Duct(_) => (None, Blocks::DUCT_BRIDGE, true),
        LogisticsBlock::Conduit(_) | LogisticsBlock::ArmoredConduit(_) => {
            (Some(Blocks::LIQUID_JUNCTION), Blocks::BRIDGE_CONDUIT, false)
        }
        LogisticsBlock::LiquidBlock
        | LogisticsBlock::LiquidRouter(_)
        | LogisticsBlock::LiquidJunction => return,
        _ => unreachable!("transport init requires its actual subtype"),
    };

    if let Some(junction) = junction {
        let junction = world.block_ref(junction);
        let mut config = definition.borrow_mut();
        let replacement = match &mut *config {
            LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => {
                &mut config.junction_replacement
            }
            LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
                &mut config.junction_replacement
            }
            _ => unreachable!(),
        };
        if replacement.is_none() {
            *replacement = Some(junction);
        }
    }

    // End the receiver borrow before inspecting a replacement which may be
    // that same original definition. A self-reference fails the source class
    // predicate; it must not introduce a RefCell reentrant-borrow failure.
    let replacement = match &*definition.borrow() {
        LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => {
            config.bridge_replacement.clone()
        }
        LogisticsBlock::Duct(config) => config.bridge_replacement.clone(),
        LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
            config.bridge_replacement.clone()
        }
        _ => unreachable!(),
    };
    let valid = replacement.is_some_and(|replacement| {
        world
            .logistics
            .definitions
            .get(&replacement.object_id())
            .is_some_and(|candidate| match &*candidate.borrow() {
                // Both original subclasses extend ItemBridge.
                LogisticsBlock::ItemBridge(_)
                | LogisticsBlock::BufferedItemBridge(_)
                | LogisticsBlock::LiquidBridge(_) => true,
                LogisticsBlock::DuctBridge(_) => accepts_duct_bridge,
                _ => false,
            })
    });
    if !valid {
        // These are the exact named Blocks.* defaults in the source init(),
        // not an arbitrary bridge chosen to make a missing value work.
        let bridge = world.block_ref(bridge);
        match &mut *definition.borrow_mut() {
            LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => {
                config.bridge_replacement = Some(bridge);
            }
            LogisticsBlock::Duct(config) => config.bridge_replacement = Some(bridge),
            LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
                config.bridge_replacement = Some(bridge);
            }
            _ => unreachable!(),
        }
    }
    // Conduit.rotBridgeReplacement remains exactly the supplied nullable ref.
}
