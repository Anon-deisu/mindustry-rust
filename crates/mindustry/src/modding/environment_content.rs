// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/environment/{ColoredFloor,ColoredWall,TiledWall}.java
use super::patch_fields::Field;
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry},
    core::World,
    ctype::ContentRef,
    world::{
        Block, BlockClass, Definition,
        blocks::environment::{ColoredFloor, ColoredWall, EnvironmentBlock, TiledWall},
    },
};

pub(super) fn construct(
    world: &mut World, class: BlockClass, id: ContentId, name: &str, registry: &ContentRegistry,
) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::ColoredFloor => {
            let air = registry.block_builtin_reference(Blocks::AIR);
            let floor = ColoredFloor::new(&mut block, &air, registry);
            ("ColoredFloor", EnvironmentBlock::ColoredFloor(floor))
        }
        BlockClass::ColoredWall => ("ColoredWall", EnvironmentBlock::ColoredWall(ColoredWall::new(&mut block))),
        BlockClass::TiledWall => ("TiledWall", EnvironmentBlock::TiledWall(TiledWall::new(&mut block))),
        _ => unreachable!(),
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.environment.definitions.insert(
        reference.object_id(), Definition::new(reference.clone(), definition),
    );
    reference
}

// Subclass members precede the inherited Floor / StaticWall field readers.
pub(super) fn field<'a>(definition: &'a mut EnvironmentBlock, name: &str) -> Option<Field<'a>> {
    Some(match (definition, name) {
        (EnvironmentBlock::ColoredFloor(floor), "defaultColor") => Field::Color(&mut floor.default_color),
        (EnvironmentBlock::ColoredFloor(floor), "defaultColorRgba") => Field::I32(&mut floor.default_color_rgba),
        (EnvironmentBlock::ColoredWall(wall), "defaultColor") => Field::Color(&mut wall.default_color),
        (EnvironmentBlock::ColoredWall(wall), "defaultColorRgba") => Field::I32(&mut wall.default_color_rgba),
        (EnvironmentBlock::TiledWall(wall), "maxSize") => Field::I32(&mut wall.max_size),
        _ => return None,
    })
}

pub(super) fn initialize_wall(world: &mut World, reference: &ContentRef) -> bool {
    let Some(owner) = world.environment.definitions.get(&reference.object_id()) else { return false };
    let mut definition = owner.borrow_mut();
    let colored = match &mut *definition {
        EnvironmentBlock::ColoredWall(wall) => Some(wall),
        EnvironmentBlock::TiledWall(_) => None,
        _ => return false,
    };
    let block = world.blocks.resolve_mut(reference);
    block.initialize_content(&world.items, &world.liquids, false);
    if let Some(wall) = colored {
        wall.init(block);
    }
    true
}
