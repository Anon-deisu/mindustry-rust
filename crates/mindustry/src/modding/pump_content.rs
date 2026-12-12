// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/production/Pump.java
// Source: core/src/mindustry/world/blocks/production/SolidPump.java
// Source: core/src/mindustry/world/blocks/production/Fracker.java
use crate::{
    ContentId,
    content::{ContentRegistry, Liquids},
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::production::{Fracker, ProductionBlock, Pump, SolidPump},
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
        BlockClass::Pump => ("Pump", ProductionBlock::Pump(Pump::new(&mut base))),
        BlockClass::SolidPump | BlockClass::Fracker => {
            let water = world.processors.registry.liquid_builtin_reference(Liquids::WATER);
            let solid = SolidPump::new(&mut base, water);
            if class == BlockClass::Fracker {
                ("Fracker", ProductionBlock::Fracker(Fracker::new(&mut base, solid)))
            } else {
                ("SolidPump", ProductionBlock::SolidPump(solid))
            }
        }
        _ => unreachable!("pump constructor requires a pump class"),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.production.blocks.insert(
        reference.object_id(),
        Definition::new(reference.clone(), config),
    );
    reference
}

pub(super) fn is_pump(config: &ProductionBlock) -> bool {
    matches!(
        config,
        ProductionBlock::Pump(_) | ProductionBlock::SolidPump(_) | ProductionBlock::Fracker(_)
    )
}

// Numeric fields, result, attribute and updateEffect use the inherited
// ProductionBlock field readers, including the declaration's asset context.
pub(super) fn assign_drawer(
    world: &World,
    reference: &ContentRef,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let Some(definition) = world.production.blocks.get(&reference.object_id()) else {
        return Ok(false);
    };
    let mut config = definition.borrow_mut();
    let pump = match &mut *config {
        ProductionBlock::Pump(pump) => pump,
        ProductionBlock::SolidPump(solid) => &mut solid.pump,
        ProductionBlock::Fracker(fracker) => &mut fracker.pump.pump,
        _ => return Ok(false),
    };
    pump.drawer = super::crafter_content::read_drawer(
        value, registry, !world.resolve_block(reference).content.is_patch_content(), warnings,
    )?;
    Ok(true)
}
