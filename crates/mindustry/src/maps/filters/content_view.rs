use std::collections::BTreeMap;
use crate::{ContentId, world::{Block, BlockKind, blocks::environment::Floor}};
use super::FilterContent;

/// Borrowed view of the actual world content tables, allowing disjoint mutable
/// access to World.tiles while a generation filter reads block definitions.
pub struct FilterContentView<'a> {
    pub blocks: &'a [Block],
    pub floors: &'a BTreeMap<ContentId, Floor>,
    pub air: ContentId,
    pub spawn: ContentId,
}

impl FilterContent for FilterContentView<'_> {
    fn air(&self) -> ContentId { self.air }
    fn spawn(&self) -> ContentId { self.spawn }
    fn is_floor(&self, block: ContentId) -> bool { self.blocks[block as usize].is_floor() }
    fn is_overlay(&self, block: ContentId) -> bool { self.blocks[block as usize].is_overlay() }
    fn is_ore(&self, block: ContentId) -> bool { self.blocks[block as usize].kind == BlockKind::OreBlock }
    fn is_static(&self, block: ContentId) -> bool { self.blocks[block as usize].is_static() }
    fn synthetic(&self, block: ContentId) -> bool { self.blocks[block as usize].synthetic() }
    fn solid(&self, block: ContentId) -> bool { self.blocks[block as usize].solid }
    fn has_surface(&self, floor: ContentId) -> bool { self.floors[&floor].has_surface() }
    fn needs_surface(&self, overlay: ContentId) -> bool { self.floors[&overlay].needs_surface }
}
