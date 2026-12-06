// Source: core/src/mindustry/world/blocks/environment/OreBlock.java
use super::OverlayFloor;
use crate::{type_::ItemRef, arc::graphics::Color, world::BlockKind};
use crate::{ctype::ContentRef, world::Block};

#[derive(Debug)]
pub struct OreBlock {
    pub overlay: OverlayFloor,
}
impl OreBlock {
    pub fn new(
        block: &mut Block,
        air: &ContentRef,
        item: ItemRef,
        localized_name: impl Into<String>,
        color: Color,
        registry: &crate::content::ContentRegistry,
    ) -> Self {
        let overlay = OverlayFloor::new(block, air, registry);
        block.kind = BlockKind::OreBlock;
        block.item_drop = Some(item);
        block.variants = 3;
        block.use_color = true;
        block.localized_name = localized_name.into();
        block.map_color = color;
        Self { overlay }
    }
    pub fn setup(
        &mut self,
        block: &mut Block,
        item: ItemRef,
        localized_name: &str,
        color: Color,
        wall_ore_suffix: &str,
    ) {
        block.localized_name = if self.overlay.floor.wall_ore {
            format!("{localized_name} {wall_ore_suffix}")
        } else {
            localized_name.into()
        };
        block.item_drop = Some(item);
        block.map_color = color;
    }
}
