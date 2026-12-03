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
}

pub(crate) fn construct(
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> (Block, Option<LogisticsBlock>) {
    let mut base = Block::new(id, name);
    let (class_name, logistics) = match class {
        BlockClass::Block => ("Block", None),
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
    };
    base.subclass = Some(class_name.into());
    if let Some(definition) = &logistics {
        definition.apply(&mut base);
    }
    (base, logistics)
}

pub(crate) fn initialize(world: &mut World, id: ContentId) -> Result<(), String> {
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
