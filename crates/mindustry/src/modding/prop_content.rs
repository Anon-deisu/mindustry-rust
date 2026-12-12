// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/environment/{Prop,StaticProp,StaticWall}.java
use super::patch_fields::Field;
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    graphics::building_cache_layer::BuildingCacheLayer,
    world::{
        Block, BlockClass, Definition,
        blocks::environment::{ColoredWall, EnvironmentBlock, Prop, StaticProp, StaticWall, TiledWall},
    },
};

pub(super) fn construct(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::Prop => ("Prop", EnvironmentBlock::Prop(Prop::new(&mut block))),
        BlockClass::StaticProp => (
            "StaticProp", EnvironmentBlock::StaticProp(StaticProp::new(&mut block)),
        ),
        BlockClass::StaticWall => (
            "StaticWall", EnvironmentBlock::StaticWall(StaticWall::new(&mut block)),
        ),
        _ => unreachable!("prop declaration class"),
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.environment.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), definition),
    );
    reference
}

// No-type mod overrides can target anonymous builtins. Dispatch on the
// original definition, independent of the mutable Block.subclass field.
pub(super) fn is_prop(world: &World, reference: &ContentRef) -> bool {
    world.environment.definitions.get(&reference.object_id()).is_some_and(|definition| {
        matches!(&*definition.borrow(), EnvironmentBlock::Prop(_)
            | EnvironmentBlock::StaticProp(_) | EnvironmentBlock::StaticWall(_))
    })
}

// Declarations and reversible DataPatcher edits borrow the same objects
// consumed by EnvironmentRuntime.draw and the two block cache passes.
pub(super) fn field<'a>(
    definition: &'a mut EnvironmentBlock,
    block: &'a mut Block,
    name: &str,
) -> Option<Field<'a>> {
    let prop = match definition {
        EnvironmentBlock::Prop(prop) => prop,
        EnvironmentBlock::StaticProp(value) => &mut value.prop,
        EnvironmentBlock::StaticWall(wall)
        | EnvironmentBlock::ColoredWall(ColoredWall { wall, .. })
        | EnvironmentBlock::TiledWall(TiledWall { wall, .. })
        | EnvironmentBlock::StaticTree(crate::world::blocks::environment::StaticTree { wall }) => match name {
            "autotile" => return Some(Field::Bool(&mut wall.autotile)),
            "autotileMidVariants" => return Some(Field::I32(&mut wall.autotile_mid_variants)),
            _ => &mut wall.prop,
        },
        _ => return None,
    };
    match name {
        "layer" => Some(Field::F32(&mut prop.layer)),
        "breakEffect" => Some(Field::EffectName(&mut block.break_effect)),
        "placeEffect" => Some(Field::EffectName(&mut block.place_effect)),
        "destroyEffect" => Some(Field::EffectName(&mut block.destroy_effect)),
        "cacheLayer" => Some(Field::CacheLayer(&mut block.cache_layer)),
        "buildingCacheLayer" => Some(Field::BuildingCacheLayer(&mut block.building_cache_layer)),
        _ => None,
    }
}

// BuildingCacheLayer is an enum, not one of CacheLayer's static fields.
pub(super) fn building_cache_layer(name: &str) -> Result<BuildingCacheLayer, String> {
    match name {
        "under" => Ok(BuildingCacheLayer::Under),
        "normal" => Ok(BuildingCacheLayer::Normal),
        _ => Err(format!("Unknown BuildingCacheLayer: '{name}'")),
    }
}
