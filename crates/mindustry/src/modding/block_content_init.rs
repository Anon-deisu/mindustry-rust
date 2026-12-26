// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/world/blocks/distribution/Router.java
// Source: core/src/mindustry/world/blocks/distribution/Junction.java
// Source: core/src/mindustry/world/blocks/distribution/Sorter.java
// Source: core/src/mindustry/world/blocks/distribution/OverflowGate.java
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    world::{
        Block, BlockClass,
        blocks::distribution::{Junction, OverflowGate, Router, Sorter, runtime::LogisticsBlock},
    },
};

pub(crate) fn construct(
    class: BlockClass,
    id: ContentId,
    name: &str,
    world: &World,
) -> (Block, Option<LogisticsBlock>) {
    let liquid_class = match class {
        BlockClass::LiquidBlock => Some("LiquidBlock"),
        BlockClass::Conduit => Some("Conduit"),
        BlockClass::ArmoredConduit => Some("ArmoredConduit"),
        BlockClass::LiquidRouter => Some("LiquidRouter"),
        BlockClass::LiquidJunction => Some("LiquidJunction"),
        _ => None,
    };
    if let Some(class) = liquid_class {
        let (base, definition) = super::liquid_content::construct(class, id, name);
        return (base, Some(definition));
    }
    if matches!(class, BlockClass::Conveyor | BlockClass::ArmoredConveyor) {
        let (base, definition) = super::conveyor_content::construct(
            id,
            name,
            matches!(class, BlockClass::ArmoredConveyor),
        );
        return (base, Some(definition));
    }
    let mut base = Block::new(id, name);
    let (class_name, logistics) = match class {
        BlockClass::Block => ("Block", None),
        BlockClass::LegacyBlock => {
            crate::world::blocks::legacy::LegacyDefinition::Block.apply(&mut base);
            return (base, None);
        }
        BlockClass::LegacyMechPad => {
            crate::world::blocks::legacy::LegacyDefinition::MechPad.apply(&mut base);
            return (base, None);
        }
        BlockClass::LegacyUnitFactory => {
            crate::world::blocks::legacy::LegacyDefinition::UnitFactory {
                replacement: Some(world.block_ref(crate::content::blocks::Blocks::AIR)),
            }
            .apply(&mut base);
            return (base, None);
        }
        BlockClass::LegacyCommandCenter => {
            crate::world::blocks::legacy::LegacyDefinition::CommandCenter.apply(&mut base);
            return (base, None);
        }
        BlockClass::Router => ("Router", Some(LogisticsBlock::Router(Router::default()))),
        BlockClass::Junction => (
            "Junction",
            Some(LogisticsBlock::Junction(Junction::default())),
        ),
        BlockClass::Sorter => ("Sorter", Some(LogisticsBlock::Sorter(Sorter::default()))),
        BlockClass::OverflowGate => (
            "OverflowGate",
            Some(LogisticsBlock::OverflowGate(OverflowGate::default())),
        ),
        BlockClass::LongPowerNode => (
            "LongPowerNode",
            Some(LogisticsBlock::LongPowerNode(
                crate::world::blocks::power::long_power_node::LongPowerNode::default(),
            )),
        ),
        BlockClass::HeaterGenerator => (
            "HeaterGenerator",
            Some(LogisticsBlock::HeaterGenerator(
                crate::world::blocks::power::HeaterGenerator::default(),
            )),
        ),
        BlockClass::LaunchPad => (
            "LaunchPad",
            Some(LogisticsBlock::LaunchPad(
                crate::world::blocks::campaign::LaunchPad::default(),
            )),
        ),
        BlockClass::LandingPad => (
            "LandingPad",
            Some(LogisticsBlock::LandingPad(
                crate::world::blocks::campaign::LandingPad::default(),
            )),
        ),
        BlockClass::Accelerator => (
            "Accelerator",
            Some(LogisticsBlock::Accelerator(
                crate::world::blocks::campaign::Accelerator::new(
                    world.block_ref(crate::content::Blocks::CORE_NUCLEUS),
                ),
            )),
        ),
        BlockClass::Conveyor | BlockClass::ArmoredConveyor => unreachable!("handled above"),
        BlockClass::LiquidBlock
        | BlockClass::Conduit
        | BlockClass::ArmoredConduit
        | BlockClass::LiquidRouter
        | BlockClass::LiquidJunction => unreachable!("handled above"),
        _ => unreachable!("resolve_class only accepts concrete classes with a constructor"),
    };
    base.subclass = Some(class_name.into());
    if let Some(definition) = &logistics {
        definition.apply(&mut base);
    }
    (base, logistics)
}

pub(crate) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    if world.blocks.resolve(reference).legacy.is_some() {
        // All four original Legacy classes inherit Block.init unchanged.
        world
            .blocks
            .resolve_mut(reference)
            .initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    // A built-in anonymous subclass still runs its concrete parent's virtual
    // initializer. Read the actual subtype owner, not the mutable subclass name
    // or an equality test against its distinct anonymous class identity.
    let class = if let Some(definition) = world.logistics.definitions.get(&reference.object_id()) {
        match &*definition.borrow() {
            LogisticsBlock::HeaterGenerator(_) => BlockClass::HeaterGenerator,
            LogisticsBlock::LaunchPad(_) => BlockClass::LaunchPad,
            LogisticsBlock::LandingPad(_) => BlockClass::LandingPad,
            LogisticsBlock::Accelerator(_) => BlockClass::Accelerator,
            LogisticsBlock::LongPowerNode(_) => BlockClass::LongPowerNode,
            LogisticsBlock::LiquidBlock => BlockClass::LiquidBlock,
            LogisticsBlock::Conduit(_) => BlockClass::Conduit,
            LogisticsBlock::ArmoredConduit(_) => BlockClass::ArmoredConduit,
            LogisticsBlock::LiquidRouter(_) => BlockClass::LiquidRouter,
            LogisticsBlock::LiquidJunction => BlockClass::LiquidJunction,
            LogisticsBlock::Conveyor(_) => BlockClass::Conveyor,
            LogisticsBlock::ArmoredConveyor(_) => BlockClass::ArmoredConveyor,
            LogisticsBlock::Duct(_) => BlockClass::Duct,
            LogisticsBlock::Router(_) => BlockClass::Router,
            LogisticsBlock::Junction(_) => BlockClass::Junction,
            LogisticsBlock::Sorter(_) => BlockClass::Sorter,
            LogisticsBlock::OverflowGate(_) => BlockClass::OverflowGate,
            _ => {
                return Err(format!(
                    "Block class '{:?}' does not yet have a declaration init adapter",
                    world.blocks.class(reference)
                ));
            }
        }
    } else {
        world.blocks.class(reference)
    };
    if matches!(
        class,
        BlockClass::LaunchPad | BlockClass::LandingPad | BlockClass::Accelerator
    ) {
        crate::world::blocks::campaign::content_init::initialize(world, reference);
        return Ok(());
    }
    if class == BlockClass::HeaterGenerator {
        let definition = world.logistics.definitions[&reference.object_id()].clone();
        let mut definition = definition.borrow_mut();
        let LogisticsBlock::HeaterGenerator(config) = &mut *definition else {
            unreachable!()
        };
        let base = world.blocks.resolve_mut(reference);
        // ConsumeGenerator.init sets outputs, consumer duration maps and light
        // before invoking the inherited Block.init.
        config.init(base);
        base.initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if class == BlockClass::LongPowerNode {
        let definition = world.logistics.definitions[&reference.object_id()].clone();
        let definition = definition.borrow();
        let LogisticsBlock::LongPowerNode(config) = &*definition else {
            unreachable!()
        };
        let base = world.blocks.resolve_mut(reference);
        base.initialize_content(&world.items, &world.liquids, false);
        config.node.init(base);
        return Ok(());
    }
    if matches!(
        class,
        BlockClass::LiquidBlock
            | BlockClass::Conduit
            | BlockClass::ArmoredConduit
            | BlockClass::LiquidRouter
            | BlockClass::LiquidJunction
    ) {
        super::liquid_content::initialize(world, reference);
        return Ok(());
    }
    if matches!(class, BlockClass::Conveyor | BlockClass::ArmoredConveyor) {
        super::conveyor_content::initialize(world, reference);
        return Ok(());
    }
    if class == BlockClass::Duct {
        crate::world::blocks::distribution::transport_init::initialize(world, reference);
        return Ok(());
    }
    let configuration = class == BlockClass::Sorter;
    // First-family subclasses have no extra init override. Other existing
    // concrete subclasses need their own original virtual init path.
    if !matches!(
        class,
        BlockClass::Block
            | BlockClass::Router
            | BlockClass::Junction
            | BlockClass::Sorter
            | BlockClass::OverflowGate
    ) {
        return Err(format!(
            "Block class '{class:?}' does not yet have a declaration init adapter"
        ));
    }
    world.blocks.resolve_mut(reference).initialize_content(
        &world.items,
        &world.liquids,
        configuration,
    );
    Ok(())
}
