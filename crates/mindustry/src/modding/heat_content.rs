// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/heat/HeatProducer.java
// Source: core/src/mindustry/world/blocks/heat/HeatConductor.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::{heat::{HeatConductor, HeatProducer}, production::ProductionBlock},
    },
};

pub(super) fn construct(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    let mut base = Block::new(id, name);
    let (subclass, config) = match class {
        BlockClass::HeatProducer => (
            "HeatProducer", ProductionBlock::HeatProducer(HeatProducer::new(&mut base)),
        ),
        BlockClass::HeatConductor => (
            "HeatConductor", ProductionBlock::HeatConductor(HeatConductor::new(&mut base)),
        ),
        _ => unreachable!(),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.production.blocks.insert(
        reference.object_id(), Definition::new(reference.clone(), config),
    );
    reference
}

// A no-type mod override can target an anonymous built-in conductor.
pub(super) fn is_conductor(world: &World, reference: &ContentRef) -> bool {
    world.production.blocks.get(&reference.object_id()).is_some_and(|definition| {
        matches!(&*definition.borrow(), ProductionBlock::HeatConductor(_))
    })
}

pub(super) fn read_conductor_drawer(
    world: &World,
    reference: &ContentRef,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let drawer = super::crafter_content::read_drawer(
        value, registry, !world.resolve_block(reference).content.is_patch_content(), warnings,
    )?;
    let mut definition = world.production.blocks[&reference.object_id()].borrow_mut();
    let ProductionBlock::HeatConductor(conductor) = &mut *definition else { unreachable!() };
    conductor.drawer = drawer;
    Ok(())
}
