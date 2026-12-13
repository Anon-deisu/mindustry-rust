// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/defense/TargetDummy.java
use crate::{
    ContentId,
    content::{ContentRegistry, UnitTypes},
    core::World,
    ctype::ContentRef,
    world::{
        Block, BlockClass,
        blocks::defense::{runtime::DefenseBlock, target_dummy::TargetDummy},
    },
};

pub(super) fn construct(
    world: &mut World,
    id: ContentId,
    name: &str,
    registry: &ContentRegistry,
) -> ContentRef {
    let mut block = Block::new(id, name);
    let dummy = TargetDummy::new(&mut block, registry.unit_builtin_reference(UnitTypes::DUMMY));
    block.subclass = Some("TargetDummy".into());
    let reference = world.blocks.declare(block, BlockClass::TargetDummy);
    world.defense.register(&reference, DefenseBlock::TargetDummy(dummy));
    reference
}
