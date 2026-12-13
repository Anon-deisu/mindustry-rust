// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/sandbox/{PowerSource,PowerVoid}.java
// Source: core/src/mindustry/world/blocks/power/{PowerNode,PowerDistributor}.java
use crate::{
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass,
        blocks::{
            distribution::runtime::LogisticsBlock,
            power::power_distributor,
            sandbox::{PowerSource, PowerVoid},
        },
    },
};

pub(super) fn construct(class: BlockClass, base: &mut Block) -> (&'static str, Option<LogisticsBlock>) {
    match class {
        // The common constructor calls LogisticsBlock.apply once before readFields.
        BlockClass::PowerSource => ("PowerSource", Some(LogisticsBlock::PowerSource(PowerSource::default()))),
        BlockClass::PowerVoid => ("PowerVoid", Some(LogisticsBlock::PowerVoid(PowerVoid))),
        BlockClass::PowerDistributor => {
            // PowerDistributor inherits Building and its zero power production.
            power_distributor::apply(base);
            ("PowerDistributor", None)
        }
        _ => unreachable!(),
    }
}

pub(super) fn read_region(
    world: &World,
    reference: &ContentRef,
    value: &Jval,
    headless: bool,
) -> Result<bool, String> {
    let Some(handle) = world.logistics.definitions.get(&reference.object_id()) else {
        return Ok(false);
    };
    let mut definition = handle.borrow_mut();
    let LogisticsBlock::PowerSource(source) = &mut *definition else { return Ok(false) };
    // ContentParser returns null without an atlas. The generated @Load
    // assignments replace both fields, so only the sprite diagnostics survive.
    if !headless {
        let name = super::patch_fields::string(value)?;
        if name.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
            source.declared_regions.push(name);
        }
    }
    Ok(true)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef, class: BlockClass) {
    let block = world.blocks.resolve_mut(reference);
    // PowerNode registers Integer and Point2[] configuration. Neither is UnlockableContent.
    block.initialize_content(&world.items, &world.liquids, false);
    if class == BlockClass::PowerSource {
        world.logistics.definitions[&reference.object_id()].borrow_mut().init(block);
    }
}
