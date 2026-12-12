// Source: core/src/mindustry/mod/ContentParser.java (DrawBlock class parser)
// Source: core/src/mindustry/world/blocks/power/{Battery,PowerGenerator}.java
use super::{crafter_content::read_drawer, declared_assets::DeclaredReadAssets};
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::blocks::distribution::runtime::LogisticsBlock,
};

/// Declaration-only DrawBlock assignment. The standard typed reader owns all
/// other fields, including the inherited generator effects and sounds.
pub(super) fn assign_drawer(
    world: &World,
    reference: &ContentRef,
    value: &Jval,
    registry: &ContentRegistry,
    _assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let Some(definition) = world.logistics.definitions.get(&reference.object_id()) else {
        return Ok(false);
    };
    if !matches!(&*definition.borrow(), LogisticsBlock::Battery(_) | LogisticsBlock::SolarGenerator(_)) {
        return Ok(false);
    }
    let drawer = read_drawer(
        value, registry, !world.resolve_block(reference).content.is_patch_content(), warnings,
    )?;
    match &mut *definition.borrow_mut() {
        LogisticsBlock::Battery(config) => config.drawer = Some(drawer),
        LogisticsBlock::SolarGenerator(config) => config.generator.drawer = drawer,
        _ => unreachable!(),
    }
    Ok(true)
}
