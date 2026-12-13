// Source: core/src/mindustry/world/blocks/sandbox/ItemVoid.java
use crate::{
    ctype::ContentRef,
    world::{
        Block, Building,
        meta::{BlockGroup, env},
        modules::ItemModule,
    },
};

#[derive(Clone, Debug, Default)]
pub struct ItemVoid;

impl ItemVoid {
    pub fn apply(&self, block: &mut Block) {
        block.group = BlockGroup::Transportation;
        block.update = true;
        block.solid = true;
        block.accepts_items = true;
        block.env_enabled = env::ANY;
    }
}

#[derive(Clone, Debug)]
pub struct ItemVoidBuild {
    /// Separate unsaved module, as ItemVoidBuild.flowItems in Java. It must not
    /// add an ItemModule to Building's historical save layout.
    pub flow_items: ItemModule,
}

impl ItemVoidBuild {
    pub fn new(item_count: usize) -> Self {
        Self {
            flow_items: ItemModule::new(item_count),
        }
    }

    pub fn accept_item(&self, building: &Building) -> bool {
        building.enabled
    }

    pub fn handle_item(&mut self, item: &ContentRef) {
        self.flow_items.handle_flow(item, 1);
    }
}
