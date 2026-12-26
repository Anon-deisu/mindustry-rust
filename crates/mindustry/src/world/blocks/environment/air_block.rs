// Source: core/src/mindustry/world/blocks/environment/AirBlock.java
use super::Floor;
use crate::ContentId;

#[derive(Clone, Debug)]
pub struct AirBlock {
    pub floor: Floor,
}
impl AirBlock {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut floor = Floor::new(id, name);
        floor.block.always_replace = true;
        floor.block.has_shadow = false;
        floor.block.use_color = false;
        floor.wall = id;
        floor.block.generate_icons = false;
        floor.needs_surface = false;
        floor.can_shadow = false;
        floor.block.draw_cached = false;
        floor.block.draw_dynamic = false;
        Self { floor }
    }
    pub fn init(&mut self) {
        self.floor.decoration = Some(self.floor.block.id);
    }
    pub fn is_hidden(&self) -> bool {
        true
    }
    pub fn variant_region_names(&self) -> [&str; 1] {
        ["clear"]
    }
}
