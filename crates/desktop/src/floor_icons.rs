// Source: core/src/mindustry/world/blocks/environment/OreBlock.java (createIcons)
use crate::renderer::mod_atlas::{ContentIconPacker, IconPage};
use mindustry::{
    arc::graphics::Color,
    world::{Block, TILE_SIZE},
};
use std::error::Error;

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
