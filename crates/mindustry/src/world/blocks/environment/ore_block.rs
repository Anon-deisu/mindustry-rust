// Source: core/src/mindustry/world/blocks/environment/OreBlock.java
use super::OverlayFloor;
use crate::{ContentId, arc::graphics::Color, world::BlockKind};

#[derive(Clone, Debug)]
pub struct OreBlock {
    pub overlay: OverlayFloor,
}
impl OreBlock {
    pub fn new(
        id: ContentId,
        name: impl Into<String>,
        item: ContentId,
        localized_name: impl Into<String>,
        color: Color,
    ) -> Self {
        let mut overlay = OverlayFloor::new(id, name);
        overlay.floor.block.kind = BlockKind::OreBlock;
        overlay.floor.block.item_drop = Some(item);
        overlay.floor.block.variants = 3;
        overlay.floor.block.use_color = true;
        overlay.floor.block.localized_name = localized_name.into();
        overlay.floor.block.map_color = color;
        Self {
            overlay,
        }
    }
    pub fn setup(
        &mut self,
        item: ContentId,
        localized_name: &str,
        color: Color,
        wall_ore_suffix: &str,
    ) {
        self.overlay.floor.block.localized_name = if self.overlay.floor.wall_ore {
            format!("{localized_name} {wall_ore_suffix}")
        } else {
            localized_name.into()
        };
        self.overlay.floor.block.item_drop = Some(item);
        self.overlay.floor.block.map_color = color;
    }
}
