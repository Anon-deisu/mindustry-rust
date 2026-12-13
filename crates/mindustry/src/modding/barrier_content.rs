// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/defense/{ForceProjector,BaseShield}.java
use super::{declared_assets::DeclaredReadAssets, patch_fields::string};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass,
        blocks::defense::{ForceProjector, base_shield::BaseShield, runtime::DefenseBlock},
    },
};

pub(super) fn construct(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, config) = match class {
        BlockClass::ForceProjector => ("ForceProjector", DefenseBlock::Force(ForceProjector::new(&mut block))),
        BlockClass::BaseShield => ("BaseShield", DefenseBlock::BaseShield(BaseShield::new(&mut block))),
        _ => unreachable!(),
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.defense.register(&reference, config);
    reference
}

// Scalars, colors, effects and sounds use the existing DefenseBlock field reader.
pub(super) fn read_field(
    world: &World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let array = matches!(name, "teamRegions" | "variantRegions" | "variantShadowRegions");
    if !array && !matches!(name, "itemConsumer" | "coolantConsumer" | "topRegion"
        | "uiIcon" | "fullIcon" | "region" | "customShadowRegion" | "teamRegion")
    {
        return Ok(false);
    }
    let Some(definition) = world.defense.blocks.get(&reference.object_id()) else {
        return Ok(false);
    };
    let mut definition = definition.borrow_mut();
    if matches!(name, "itemConsumer" | "coolantConsumer") {
        let DefenseBlock::Force(force) = &mut *definition else { return Ok(false) };
        // A reflected Consume replaces only this field. The constructor's
        // booster and readBlockConsumers entries stay in consumeBuilder.
        let consumer = super::separator_content::read_typed_consumer(
            value, !world.resolve_block(reference).is_patch_content(), registry, assets, warnings,
        )?;
        if name == "itemConsumer" {
            force.item_consumer = Some(consumer);
        } else {
            force.coolant_consumer = Some(consumer);
        }
        return Ok(true);
    }

    // Block.load and ContentRegions replace the declared sprites. Resolve
    // their names for ContentParser diagnostics when the atlas is available.
    let declared = match &mut *definition {
        DefenseBlock::Force(force) => &mut force.declared_regions,
        DefenseBlock::BaseShield(shield) if name != "topRegion" => &mut shield.declared_regions,
        _ => return Ok(false),
    };
    let values = if array {
        match value {
            Jval::Array(values) => values.as_slice(),
            Jval::Null => &[],
            _ => return Err(format!("Expected a TextureRegion array for '{name}'")),
        }
    } else {
        std::slice::from_ref(value)
    };
    if !assets.headless {
        for value in values {
            let sprite = string(value)?;
            if sprite.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
                declared.push(sprite);
            }
        }
    }
    Ok(true)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(definition) = world.defense.blocks.get(&reference.object_id()) else {
        return false;
    };
    // The same owner handles anonymous built-ins with a no-type Mod override.
    let block = world.blocks.resolve_mut(reference);
    // Only ForceProjector expands clipSize before Block.init derives lightClipSize.
    match &mut *definition.borrow_mut() {
        DefenseBlock::Force(force) => {
            force.init(block);
            block.initialize_content(&world.items, &world.liquids, false);
        }
        DefenseBlock::BaseShield(shield) => {
            block.initialize_content(&world.items, &world.liquids, false);
            shield.init(block);
        }
        _ => return false,
    }
    true
}
