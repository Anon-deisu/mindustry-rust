// Source: tools/src/mindustry/tools/Generators.java (ore-icons)
// Source: core/src/mindustry/world/blocks/environment/OreBlock.java (createIcons)
// Source: core/src/mindustry/world/blocks/environment/ShallowLiquid.java (createIcons)
use crate::renderer::mod_atlas::{ContentIconPacker, IconPage};
use mindustry::{
    arc::graphics::Color,
    core::World,
    graphics::unit_icons::{RgbaImage, blend},
    world::{Block, TILE_SIZE, blocks::environment::ShallowLiquid},
};
use std::error::Error;

pub(crate) fn create_shallow_icons(
    world: &World,
    block: &Block,
    shallow: &ShallowLiquid,
    packer: &mut impl ContentIconPacker,
) -> Result<(), Box<dyn Error>> {
    let Some((liquid, variants)) = shallow.icon_sources(world) else { return Ok(()) };
    let overlay = packer.pixels(&packer.region(&liquid).name)?;
    for (index, name) in variants.into_iter().enumerate() {
        let mut image = packer.pixels(&packer.region(&name).name)?;
        shallow.blend_icon(&overlay, &mut image);
        packer.add(IconPage::Environment, format!("{}{}", block.name, index + 1), image)?;
    }
    Ok(())
}

/// The vanilla tools blend a shifted shadow against the original pixels
/// and then composite the original sprite on top. Mod OreBlock.createIcons
/// instead replaces only transparent pixels and must not run this pass.
pub(crate) fn ore_variant(base: &RgbaImage) -> Result<RgbaImage, std::num::TryFromIntError> {
    let mut image = base.clone();
    let offset = u32::try_from(base.width as i32 / TILE_SIZE as i32 - 1)?;
    let shadow = Color::new(0.0, 0.0, 0.0, 0.3).rgba().to_be_bytes();
    for x in 0..base.width {
        for y in offset..base.height {
            if base.get_raw(x, y - offset)[3] != 0 {
                image.set_raw(x, y, blend(shadow, base.get_raw(x, y)));
            }
        }
    }
    image.draw(base, 0, 0, true);
    Ok(image)
}

/// OreBlock overrides createIcons, without calling Floor.createIcons. Both the
/// mod MultiPacker and the editor image saver use their original pixel sources.
pub(crate) fn create_ore_icons(
    block: &Block,
    packer: &mut impl ContentIconPacker,
) -> Result<(), Box<dyn Error>> {
    let shadow_color = Color::new(0.0, 0.0, 0.0, 0.3).rgba().to_be_bytes();
    for variant in 1..=block.variants {
        let name = format!("{}{variant}", block.name);
        let source = if packer.has_region(&name) {
            packer.pixels(&name)?
        } else {
            // The original naming convention used the dropped item's name.
            let item = block.item_drop.as_ref()
                .ok_or_else(|| format!("{} must have an item drop!", block.name))?;
            packer.pixels(&format!("{}{variant}", item.declared_name()))?
        };
        let mut image = source.clone();
        let offset = u32::try_from(source.width as i32 / TILE_SIZE as i32 - 1)?;
        for x in 0..source.width {
            for y in offset..source.height {
                if source.get_raw(x, y)[3] == 0 && source.get_raw(x, y - offset)[3] != 0 {
                    image.set_raw(x, y, shadow_color);
                }
            }
        }
        if variant == 1 {
            packer.add(IconPage::Environment, name, image.clone())?;
            packer.add(IconPage::Main, format!("block-{}-full", block.name), image)?;
        } else {
            packer.add(IconPage::Environment, name, image)?;
        }
    }
    Ok(())
}
