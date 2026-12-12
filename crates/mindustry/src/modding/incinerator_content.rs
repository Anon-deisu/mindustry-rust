// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/production/Incinerator.java
// Source: core/src/mindustry/world/blocks/production/ItemIncinerator.java
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    world::{
        Block, BlockClass, Definition,
        blocks::production::{Incinerator, ItemIncinerator, ProductionBlock},
    },
};

pub(super) fn construct(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> ContentRef {
    let mut base = Block::new(id, name);
    let (subclass, config) = match class {
        BlockClass::Incinerator => (
            "Incinerator",
            ProductionBlock::Incinerator(Incinerator::new(&mut base)),
        ),
        BlockClass::ItemIncinerator => (
            "ItemIncinerator",
            ProductionBlock::ItemIncinerator(ItemIncinerator::new(&mut base)),
        ),
        _ => unreachable!("incinerator declaration requires an incinerator class"),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.production.blocks.insert(
        reference.object_id(),
        Definition::new(reference.clone(), config),
    );
    reference
}

// A mod can also override an anonymous built-in without specifying a type.
pub(super) fn is_incinerator(world: &World, reference: &ContentRef) -> bool {
    world.production.blocks.get(&reference.object_id()).is_some_and(|definition| {
        matches!(
            &*definition.borrow(),
            ProductionBlock::Incinerator(_) | ProductionBlock::ItemIncinerator(_)
        )
    })
}
