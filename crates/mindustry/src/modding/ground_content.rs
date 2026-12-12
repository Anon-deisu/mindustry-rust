// Source: core/src/mindustry/mod/{ClassMap,ContentParser}.java
// Source: core/src/mindustry/world/blocks/environment/{AirBlock,EmptyFloor,Cliff,SpawnBlock,RemoveOre,RemoveWall}.java
use super::patch_fields::{Field, array, string};
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry},
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::environment::{AirBlock, Cliff, EmptyFloor, EnvironmentBlock, RemoveOre, RemoveWall, SpawnBlock},
    },
};

pub(super) fn construct(
    world: &mut World, class: BlockClass, id: ContentId, name: &str, registry: &ContentRegistry,
) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::AirBlock => {
            let mut air = AirBlock::new(&mut block, registry);
            // Floor initializes decoration to Blocks.air. AirBlock.init sets it to this.
            air.floor.decoration = Some(registry.block_builtin_reference(Blocks::AIR));
            ("AirBlock", EnvironmentBlock::Air(air))
        }
        BlockClass::Cliff => ("Cliff", EnvironmentBlock::Cliff(Cliff::new(&mut block))),
        BlockClass::RemoveWall => ("RemoveWall", EnvironmentBlock::RemoveWall(RemoveWall::new(&mut block))),
        BlockClass::EmptyFloor => {
            let air = registry.block_builtin_reference(Blocks::AIR);
            ("EmptyFloor", EnvironmentBlock::EmptyFloor(EmptyFloor::new(&mut block, &air, registry)))
        }
        BlockClass::SpawnBlock => {
            let air = registry.block_builtin_reference(Blocks::AIR);
            ("SpawnBlock", EnvironmentBlock::SpawnBlock(SpawnBlock::new(&mut block, &air, registry)))
        }
        BlockClass::RemoveOre => {
            let air = registry.block_builtin_reference(Blocks::AIR);
            ("RemoveOre", EnvironmentBlock::RemoveOre(RemoveOre::new(&mut block, &air, registry)))
        }
        _ => unreachable!(),
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.environment.definitions.insert(
        reference.object_id(), Definition::new(reference.clone(), definition),
    );
    reference
}

// EmptyFloor, SpawnBlock and RemoveOre go through the shared Floor.init path.
pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(owner) = world.environment.definitions.get(&reference.object_id()) else { return false };
    match &mut *owner.borrow_mut() {
        EnvironmentBlock::Air(air) => air.init(world.blocks.resolve(reference)),
        EnvironmentBlock::Cliff(_) | EnvironmentBlock::RemoveWall(_) => {
            world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
        }
        _ => return false,
    }
    true
}

pub(super) fn field<'a>(
    definition: &'a mut EnvironmentBlock, block: &'a mut Block, name: &str,
) -> Option<Field<'a>> {
    match definition {
        EnvironmentBlock::Cliff(cliff) if name == "size" => return Some(Field::F32(&mut cliff.size)),
        EnvironmentBlock::Cliff(_) | EnvironmentBlock::RemoveWall(_) => {}
        _ => return None,
    }
    Some(match name {
        "cacheLayer" => Field::CacheLayer(&mut block.cache_layer),
        "buildingCacheLayer" => Field::BuildingCacheLayer(&mut block.building_cache_layer),
        "breakEffect" => Field::EffectName(&mut block.break_effect),
        "placeEffect" => Field::EffectName(&mut block.place_effect),
        "destroyEffect" => Field::EffectName(&mut block.destroy_effect),
        _ => return None,
    })
}

pub(super) fn read_field(
    world: &World, reference: &ContentRef, name: &str, value: &Jval,
    registry: &ContentRegistry, headless: bool,
) -> Result<bool, String> {
    let Some(owner) = world.environment.definitions.get(&reference.object_id()) else { return Ok(false) };
    let mut definition = owner.borrow_mut();
    match (&mut *definition, name) {
        // Arc Json.getFields visits the subclass last. The float shadows Block.size.
        (EnvironmentBlock::Cliff(cliff), "size") => Field::F32(&mut cliff.size).assign(value, registry)?,
        (EnvironmentBlock::Cliff(cliff), "cliffs") => {
            if !matches!(value, Jval::Null) {
                let entries = array(value)?;
                if !headless {
                    for entry in entries {
                        let name = string(entry)?;
                        if name.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
                            cliff.declared_regions.push(name);
                        }
                    }
                }
            }
        }
        (EnvironmentBlock::Air(air), "variantRegions") => {
            air.variants = match value {
                Jval::Null => None,
                _ => {
                    let entries = array(value)?;
                    if headless { None } else {
                        Some(entries.iter().map(string).collect::<Result<_, _>>()?)
                    }
                }
            };
        }
        _ => return Ok(false),
    }
    Ok(true)
}
