// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/defense/{Door,AutoDoor,Wall}.java
use super::patch_fields::string;
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass,
        blocks::defense::{auto_door::AutoDoor, door::Door, runtime::DefenseBlock},
    },
};

pub(super) fn construct(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::Door => ("Door", DefenseBlock::Door(Door::new(&mut block))),
        BlockClass::AutoDoor => ("AutoDoor", DefenseBlock::AutoDoor(AutoDoor::new(&mut block))),
        _ => unreachable!(),
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.defense.register(&reference, definition);
    reference
}

pub(super) fn is_door(world: &World, reference: &ContentRef) -> bool {
    world.defense.blocks.get(&reference.object_id()).is_some_and(|definition| {
        matches!(&*definition.borrow(), DefenseBlock::Door(_) | DefenseBlock::AutoDoor(_))
    })
}

// Block.load and @Load replace the declared sprites. Both door draw paths
// resolve the closed and "-open" regions on the live atlas.
pub(super) fn read_region(name: &str, value: &Jval, headless: bool) -> Result<bool, String> {
    match name {
        "openRegion" | "region" | "customShadowRegion" | "teamRegion" => {
            if !headless {
                string(value)?;
            }
        }
        "autotileRegions" | "teamRegions" | "variantRegions" | "variantShadowRegions" => {
            let values = match value {
                Jval::Array(values) => values,
                Jval::Null => return Ok(true),
                _ => return Err(format!("Expected a TextureRegion array for '{name}'")),
            };
            if !headless {
                for region in values {
                    string(region)?;
                }
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(definition) = world.defense.blocks.get(&reference.object_id()) else {
        return false;
    };
    let mut definition = definition.borrow_mut();
    let wall = match &mut *definition {
        DefenseBlock::Door(door) => &mut door.wall,
        DefenseBlock::AutoDoor(door) => &mut door.wall,
        _ => return false,
    };
    let block = world.blocks.resolve_mut(reference);
    wall.init(block);
    block.initialize_content(&world.items, &world.liquids, false);
    true
}
