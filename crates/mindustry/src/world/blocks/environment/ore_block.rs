// Source: core/src/mindustry/world/blocks/environment/OreBlock.java
use super::OverlayFloor;
use crate::{ContentId, arc::graphics::Color, world::BlockKind};

#[derive(Clone, Debug)]
pub struct OreBlock {
    pub overlay: OverlayFloor,
    pub localized_name: String,
    pub map_color: Color,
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
        Self {
            overlay,
            localized_name: localized_name.into(),
            map_color: color,
        }
    }
    pub fn setup(
        &mut self,
        item: ContentId,
        localized_name: &str,
        color: Color,
        wall_ore_suffix: &str,
    ) {
        self.localized_name = if self.overlay.floor.wall_ore {
            format!("{localized_name} {wall_ore_suffix}")
        } else {
            localized_name.into()
        };
        self.overlay.floor.block.item_drop = Some(item);
        self.map_color = color;
    }
}
