// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/environment/{TreeBlock,StaticTree,TallBlock}.java
use super::patch_fields::Field;
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::environment::{EnvironmentBlock, StaticTree, TallBlock, TreeBlock},
    },
};

pub(super) fn construct(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::TreeBlock => ("TreeBlock", EnvironmentBlock::TreeBlock(TreeBlock::new(&mut block))),
        BlockClass::StaticTree => ("StaticTree", EnvironmentBlock::StaticTree(StaticTree::new(&mut block))),
        BlockClass::TallBlock => ("TallBlock", EnvironmentBlock::TallBlock(TallBlock::new(&mut block))),
        _ => unreachable!("tree declaration class"),
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.environment.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), definition),
    );
    reference
}

// Dispatch on the real body so no-type overrides of anonymous builtins keep
// their identity. TallBlock.init re-enables hasShadow *after* Block.init
// disables the standard shadow for blocks with customShadow.
pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(handle) = world.environment.definitions.get(&reference.object_id()) else {
        return false;
    };
    let mut definition = handle.borrow_mut();
    let declared = match &mut *definition {
        EnvironmentBlock::TreeBlock(tree) => Some(&mut tree.variant_shadows),
        EnvironmentBlock::TallBlock(tall) => Some(&mut tall.variant_shadows),
        EnvironmentBlock::StaticTree(_) => None,
        _ => return false,
    };
    let block = world.blocks.resolve_mut(reference);
    block.initialize_content(&world.items, &world.liquids, false);
    if let Some(shadows) = declared {
        // Block.load replaces a declared shadow array only for customShadow.
        // Make the choice once, after the complete field pass, not per draw.
        if block.variants > 0 && block.custom_shadow {
            *shadows = None;
        }
    }
    if let EnvironmentBlock::TallBlock(tall) = &mut *definition {
        tall.init(block);
    }
    true
}

// Block.load and @Load replace the main and shadow regions. The explicit
// shadow array survives when customShadow is off, since Block.load only
// generates -shadowN in the customShadow branch. Read fields in any order.
pub(super) fn read_region(
    world: &World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    headless: bool,
) -> Result<bool, String> {
    use super::patch_fields::string;
    let Some(handle) = world.environment.definitions.get(&reference.object_id()) else {
        return Ok(false);
    };
    let mut definition = handle.borrow_mut();
    let shadows = match &mut *definition {
        EnvironmentBlock::TreeBlock(tree) if name != "large" => Some(&mut tree.variant_shadows),
        EnvironmentBlock::TallBlock(tall) if !matches!(name, "large" | "shadow") => Some(&mut tall.variant_shadows),
        EnvironmentBlock::StaticTree(_) if name != "shadow" => None,
        _ => return Ok(false),
    };
    if matches!(name, "variantRegions" | "variantShadowRegions") {
        let values = match value {
            Jval::Array(values) => values.as_slice(),
            Jval::Null => &[],
            _ => return Err(format!("Expected a TextureRegion array for '{name}'")),
        };
        if !headless {
            let names = values.iter().map(string).collect::<Result<Vec<_>, _>>()?;
            if name == "variantShadowRegions" {
                if let Some(shadows) = shadows {
                    *shadows = (!names.is_empty()).then_some(names);
                }
            }
        }
    } else if !headless {
        string(value)?;
    }
    Ok(true)
}

// Only TreeBlock and TallBlock extend Block directly. StaticTree inherits
// Prop.layer and the StaticWall members through prop_content::field.
pub(super) fn field<'a>(
    definition: &'a mut EnvironmentBlock,
    block: &'a mut Block,
    name: &str,
) -> Option<Field<'a>> {
    let offset = match definition {
        EnvironmentBlock::TreeBlock(tree) => &mut tree.shadow_offset,
        EnvironmentBlock::TallBlock(tall) => match name {
            "layer" => return Some(Field::F32(&mut tall.layer)),
            "shadowLayer" => return Some(Field::F32(&mut tall.shadow_layer)),
            "rotationRand" => return Some(Field::F32(&mut tall.rotation_rand)),
            "shadowAlpha" => return Some(Field::F32(&mut tall.shadow_alpha)),
            _ => &mut tall.shadow_offset,
        },
        _ => return None,
    };
    match name {
        "shadowOffset" => Some(Field::F32(offset)),
        "cacheLayer" => Some(Field::CacheLayer(&mut block.cache_layer)),
        "buildingCacheLayer" => Some(Field::BuildingCacheLayer(&mut block.building_cache_layer)),
        "breakEffect" => Some(Field::EffectName(&mut block.break_effect)),
        "placeEffect" => Some(Field::EffectName(&mut block.place_effect)),
        "destroyEffect" => Some(Field::EffectName(&mut block.destroy_effect)),
        _ => None,
    }
}
