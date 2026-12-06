// Source: core/src/mindustry/world/blocks/environment/AirBlock.java
use super::Floor;
use crate::world::Block;

#[derive(Debug)]
pub struct AirBlock {
    pub floor: Floor,
}
impl AirBlock {
    pub fn new(block: &mut Block, registry: &crate::content::ContentRegistry) -> Self {
        let air = block.reference();
        let mut floor = Floor::new(block, &air, registry);
        block.always_replace = true;
        block.has_shadow = false;
        block.use_color = false;
        floor.wall = Some(air);
        block.generate_icons = false;
        floor.needs_surface = false;
        floor.can_shadow = false;
        block.draw_cached = false;
        block.draw_dynamic = false;
        Self { floor }
    }
    pub fn init(&mut self, block: &Block) {
        self.floor.decoration = Some(block.reference());
    }
    pub fn is_hidden(&self) -> bool {
        true
    }
    pub fn variant_region_names(&self) -> [&str; 1] {
        ["clear"]
    }
}
