// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/world/blocks/distribution/Router.java
// Source: core/src/mindustry/world/blocks/distribution/Junction.java
// Source: core/src/mindustry/world/blocks/distribution/Sorter.java
// Source: core/src/mindustry/world/blocks/distribution/OverflowGate.java
use crate::{
    ContentId,
    core::World,
    world::{
        Block,
        blocks::distribution::{Junction, OverflowGate, Router, Sorter, runtime::LogisticsBlock},
    },
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum BlockClass {
    Block,
    Router,
    Junction,
    Sorter,
    OverflowGate,
    Conveyor,
    ArmoredConveyor,
    LiquidBlock,
    Conduit,
    ArmoredConduit,
    LiquidRouter,
    LiquidJunction,
    LongPowerNode,
    HeaterGenerator,
    LegacyBlock,
    LegacyMechPad,
    LegacyUnitFactory,
    LegacyCommandCenter,
}

pub(crate) fn construct(
    class: BlockClass,
    id: ContentId,
    name: &str,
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
        let (base, definition) = super::conveyor_content::construct(id, name, matches!(class, BlockClass::ArmoredConveyor));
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
                replacement: Some(crate::content::blocks::Blocks::AIR),
            }.apply(&mut base);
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
        BlockClass::Conveyor | BlockClass::ArmoredConveyor => unreachable!("handled above"),
        BlockClass::LiquidBlock | BlockClass::Conduit | BlockClass::ArmoredConduit
        | BlockClass::LiquidRouter | BlockClass::LiquidJunction => unreachable!("handled above"),
    };
    base.subclass = Some(class_name.into());
    if let Some(definition) = &logistics {
        definition.apply(&mut base);
    }
    (base, logistics)
}

pub(crate) fn initialize(world: &mut World, id: ContentId) -> Result<(), String> {
    if world.blocks[id as usize].legacy.is_some() {
        // All four original Legacy classes inherit Block.init unchanged.
        world.blocks[id as usize].initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if let Some(LogisticsBlock::HeaterGenerator(config)) = world.logistics.definitions.get_mut(&id) {
        let base = &mut world.blocks[id as usize];
        // ConsumeGenerator.init sets outputs, consumer duration maps and light
        // before invoking the inherited Block.init.
        config.init(base);
        base.initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }
    if let Some(LogisticsBlock::LongPowerNode(config)) = world.logistics.definitions.get(&id) {
        let base = &mut world.blocks[id as usize];
        base.initialize_content(&world.items, &world.liquids, false);
        config.node.init(base);
        return Ok(());
    }
    if matches!(world.logistics.definitions.get(&id), Some(
        LogisticsBlock::LiquidBlock | LogisticsBlock::Conduit(_) | LogisticsBlock::ArmoredConduit(_)
        | LogisticsBlock::LiquidRouter(_) | LogisticsBlock::LiquidJunction
    )) {
        super::liquid_content::initialize(world, id);
        return Ok(());
    }
    if matches!(world.logistics.definitions.get(&id), Some(LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_))) {
        super::conveyor_content::initialize(world, id);
        return Ok(());
    }
    let configuration = matches!(
        world.logistics.definitions.get(&id),
        Some(LogisticsBlock::Sorter(_))
    );
    // First-family subclasses have no extra init override. Other existing
    // concrete subclasses need their own original virtual init path.
    let class = world.blocks[id as usize]
        .subclass
        .as_deref()
        .unwrap_or("Block");
    if !matches!(
        class,
        "Block" | "Router" | "Junction" | "Sorter" | "OverflowGate"
    ) {
        return Err(format!(
            "Block class '{class}' does not yet have a declaration init adapter"
        ));
    }
    world.blocks[id as usize].initialize_content(&world.items, &world.liquids, configuration);
    Ok(())
}
