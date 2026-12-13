// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/environment/{CharacterOverlay,RuneOverlay}.java
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry},
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::environment::{CharacterOverlay, EnvironmentBlock, RuneOverlay},
    },
};

pub(super) fn construct(
    world: &mut World, class: BlockClass, id: ContentId, name: &str, registry: &ContentRegistry,
) -> ContentRef {
    let mut base = Block::new(id, name);
    let air = registry.block_builtin_reference(Blocks::AIR);
    let (subclass, definition) = match class {
        BlockClass::CharacterOverlay => (
            "CharacterOverlay",
            EnvironmentBlock::CharacterOverlay(CharacterOverlay::new(&mut base, &air, registry)),
        ),
        BlockClass::RuneOverlay => (
            "RuneOverlay",
            EnvironmentBlock::RuneOverlay(RuneOverlay::new(&mut base, &air, registry)),
        ),
        _ => unreachable!(),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.environment.definitions.insert(
        reference.object_id(), Definition::new(reference.clone(), definition),
    );
    reference
}

// @Load replaces the declared TextureRegion[] with indexed atlas lookups.
// Only the ContentParser sprite diagnostics survive until the atlas is available.
pub(super) fn read_regions(
    world: &World, reference: &ContentRef, value: &Jval, headless: bool,
) -> Result<bool, String> {
    let Some(owner) = world.environment.definitions.get(&reference.object_id()) else {
        return Ok(false);
    };
    let mut definition = owner.borrow_mut();
    let Some(declared) = definition.declared_letter_regions() else { return Ok(false) };
    if !matches!(value, Jval::Null) {
        let entries = super::patch_fields::array(value)?;
        if !headless {
            for entry in entries {
                let name = super::patch_fields::string(entry)?;
                if name.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
                    declared.push(name);
                }
            }
        }
    }
    Ok(true)
}
