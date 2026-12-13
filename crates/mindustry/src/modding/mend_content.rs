// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/defense/{MendProjector,RegenProjector}.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass,
        blocks::defense::{MendProjector, regen_projector::RegenProjector, runtime::DefenseBlock},
    },
};

pub(super) fn construct(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::MendProjector => {
            ("MendProjector", DefenseBlock::Mend(MendProjector::new(&mut block)))
        }
        BlockClass::RegenProjector => {
            ("RegenProjector", DefenseBlock::Regen(RegenProjector::new(&mut block)))
        }
        _ => unreachable!(),
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.defense.register(&reference, definition);
    reference
}

// Mod overrides of built-in anonymous subclasses retain their original definition.
pub(super) fn is_projector(world: &World, reference: &ContentRef) -> bool {
    world.defense.blocks.get(&reference.object_id()).is_some_and(|definition| {
        matches!(&*definition.borrow(), DefenseBlock::Mend(_) | DefenseBlock::Regen(_))
    })
}

pub(super) fn read_field(
    world: &World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    headless: bool,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let Some(definition) = world.defense.blocks.get(&reference.object_id()) else {
        return Ok(false);
    };
    match (&mut *definition.borrow_mut(), name) {
        (DefenseBlock::Mend(config), "topRegion") => {
            // Block.load replaces the declared region via @Load("@-top").
            if !headless {
                let sprite = super::patch_fields::string(value)?;
                if sprite.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
                    config.declared_top_regions.push(sprite);
                }
            }
        }
        (DefenseBlock::Regen(config), "drawer") => {
            config.drawer = super::crafter_content::read_drawer(
                value, registry, !world.resolve_block(reference).content.is_patch_content(), warnings,
            )?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}
