use super::FilterContent;
use crate::{
    ContentId,
    content::Blocks,
    core::World,
    ctype::ContentRef,
    world::{BlockKind, BlockStore, blocks::environment::EnvironmentRuntime},
};

/// A borrowed view of the canonical base and environment owners. The world
/// tiles can be mutated independently without copying any definition body.
pub struct FilterContentView<'a> {
    pub blocks: &'a BlockStore,
    pub environment: &'a EnvironmentRuntime,
    pub air: ContentRef,
    pub spawn: ContentRef,
}

impl<'a> FilterContentView<'a> {
    pub fn new(world: &'a World) -> Self {
        Self {
            blocks: &world.blocks,
            environment: &world.environment,
            air: world.block_ref(Blocks::AIR),
            spawn: world.block_ref(Blocks::SPAWN),
        }
    }
}

impl FilterContent for FilterContentView<'_> {
    fn air(&self) -> ContentRef {
        self.air.clone()
    }
    fn spawn(&self) -> ContentRef {
        self.spawn.clone()
    }
    fn current_ref(&self, id: ContentId) -> ContentRef {
        self.blocks.current_ref(id)
    }
    fn block_id(&self, block: &ContentRef) -> ContentId {
        self.blocks.resolve(block).id
    }
    fn is_floor(&self, block: &ContentRef) -> bool {
        self.blocks.resolve(block).is_floor()
    }
    fn is_overlay(&self, block: &ContentRef) -> bool {
        self.blocks.resolve(block).is_overlay()
    }
    fn is_ore(&self, block: &ContentRef) -> bool {
        self.blocks.resolve(block).kind == BlockKind::OreBlock
    }
    fn is_static(&self, block: &ContentRef) -> bool {
        self.blocks.resolve(block).is_static()
    }
    fn synthetic(&self, block: &ContentRef) -> bool {
        self.blocks.resolve(block).synthetic()
    }
    fn solid(&self, block: &ContentRef) -> bool {
        self.blocks.resolve(block).solid
    }
    fn has_surface(&self, floor: &ContentRef) -> bool {
        self.environment
            .floor(floor)
            .unwrap()
            .has_surface(self.blocks.resolve(floor))
    }
    fn needs_surface(&self, overlay: &ContentRef) -> bool {
        self.environment.floor(overlay).unwrap().needs_surface
    }
}
