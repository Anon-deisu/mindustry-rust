// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/environment/{Prop,StaticProp,StaticWall}.java
// Source: core/src/mindustry/world/blocks/environment/{SeaBush,Seaweed,WobbleProp}.java
use super::patch_fields::{Field, string};
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    graphics::building_cache_layer::BuildingCacheLayer,
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::environment::{
            ColoredWall, EnvironmentBlock, Prop, SeaBush, Seaweed, StaticProp, StaticWall, TiledWall, WobbleProp,
        },
    },
};

pub(super) fn construct(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::Prop => ("Prop", EnvironmentBlock::Prop(Prop::new(&mut block))),
        BlockClass::SeaBush => ("SeaBush", EnvironmentBlock::SeaBush(SeaBush::new(&mut block))),
        BlockClass::Seaweed => ("Seaweed", EnvironmentBlock::Seaweed(Seaweed::new(&mut block))),
        BlockClass::WobbleProp => (
            "WobbleProp", EnvironmentBlock::WobbleProp(WobbleProp::new(&mut block)),
        ),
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
            | EnvironmentBlock::StaticProp(_) | EnvironmentBlock::StaticWall(_)
            | EnvironmentBlock::SeaBush(_) | EnvironmentBlock::Seaweed(_) | EnvironmentBlock::WobbleProp(_))
    })
}

// The declaration parser reads TextureRegion values before Block.load
// assigns the main/numbered sprites and ContentRegions fills SeaBush's two
// @Load fields. The draw paths resolve those final names on the live atlas.
pub(super) fn read_plant_region(
    world: &World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    headless: bool,
) -> Result<bool, String> {
    let Some(owner) = world.environment.definitions.get(&reference.object_id()) else {
        return Ok(false);
    };
    match &*owner.borrow() {
        EnvironmentBlock::SeaBush(_) => {}
        EnvironmentBlock::Seaweed(_) | EnvironmentBlock::WobbleProp(_)
            if matches!(name, "region" | "variantRegions") => {}
        _ => return Ok(false),
    }
    if name == "variantRegions" {
        match value {
            Jval::Array(regions) => {
                if !headless {
                    for region in regions {
                        string(region)?;
                    }
                }
            }
            Jval::Null => {}
            _ => return Err("Expected a TextureRegion array for 'variantRegions'".into()),
        }
    } else if !headless {
        string(value)?;
    }
    Ok(true)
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
        EnvironmentBlock::SeaBush(bush) => match name {
            "lobesMin" => return Some(Field::I32(&mut bush.lobes_min)),
            "lobesMax" => return Some(Field::I32(&mut bush.lobes_max)),
            "botAngle" => return Some(Field::F32(&mut bush.bot_angle)),
            "origin" => return Some(Field::F32(&mut bush.origin)),
            "sclMin" => return Some(Field::F32(&mut bush.scl_min)),
            "sclMax" => return Some(Field::F32(&mut bush.scl_max)),
            "magMin" => return Some(Field::F32(&mut bush.mag_min)),
            "magMax" => return Some(Field::F32(&mut bush.mag_max)),
            "timeRange" => return Some(Field::F32(&mut bush.time_range)),
            "spread" => return Some(Field::F32(&mut bush.spread)),
            _ => &mut bush.prop,
        },
        EnvironmentBlock::Seaweed(weed) => &mut weed.prop,
        EnvironmentBlock::WobbleProp(wobble) => match name {
            "wscl" => return Some(Field::F32(&mut wobble.wscl)),
            "wmag" => return Some(Field::F32(&mut wobble.wmag)),
            "wtscl" => return Some(Field::F32(&mut wobble.wtscl)),
            "wmag2" => return Some(Field::F32(&mut wobble.wmag2)),
            _ => &mut wobble.prop,
        },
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
