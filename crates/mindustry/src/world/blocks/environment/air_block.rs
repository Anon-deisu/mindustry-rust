// Source: core/src/mindustry/world/blocks/environment/AirBlock.java
use super::Floor;
use crate::world::Block;

#[derive(Debug)]
pub struct AirBlock {
    pub floor: Floor,
    pub(crate) variants: Option<Vec<String>>,
}
impl AirBlock {
    pub fn new(block: &mut Block, registry: &crate::content::ContentRegistry) -> Self {
        let air = block.reference();
        let mut floor = Floor::new(block, &air, registry);
        block.kind = crate::world::BlockKind::AirFloor;
        block.always_replace = true;
        block.has_shadow = false;
        block.use_color = false;
        floor.wall = Some(air);
        block.generate_icons = false;
        floor.needs_surface = false;
        floor.can_shadow = false;
        block.draw_cached = false;
        block.draw_dynamic = false;
        Self { floor, variants: None }
    }
    pub fn init(&mut self, block: &Block) {
        self.floor.decoration = Some(block.reference());
    }
    pub fn is_hidden(&self) -> bool {
        true
    }
    pub fn variant_region(&self, tile: &crate::world::Tile) -> &str {
        match &self.variants {
            Some(names) => &names[self.floor.variant(tile.x as i32, tile.y as i32, names.len() as i32) as usize],
            None => "clear",
        }
    }
}
