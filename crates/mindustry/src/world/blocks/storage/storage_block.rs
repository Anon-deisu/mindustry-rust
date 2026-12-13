// Source: core/src/mindustry/world/blocks/storage/StorageBlock.java

use crate::world::{
    Block,
    meta::{BlockFlag, BlockGroup},
    modules::ItemModule,
};

#[derive(Debug, Clone, Copy)]
pub struct StorageBlock {
    pub core_merge: bool,
}
impl Default for StorageBlock {
    fn default() -> Self {
        Self { core_merge: true }
    }
}

impl StorageBlock {
    pub fn apply(&self, block: &mut Block) {
        block.has_items = true;
        block.solid = true;
        block.update = false;
        block.sync = true;
        block.destructible = true;
        block.separate_item_capacity = true;
        block.group = BlockGroup::Transportation;
        block.flags = vec![BlockFlag::Storage];
        block.allow_resupply = true;
        block.env_enabled = -1;
        block.draw_cached = true;
        block.draw_dynamic = false;
    }

    pub fn explosion_item_cap(item_capacity: i32, linked: bool) -> i32 {
        if linked {
            (item_capacity / 60).min(6)
        } else {
            item_capacity
        }
    }

    pub fn overwrite_items(
        items: &mut ItemModule,
        item_store: &crate::type_::ItemStore,
        item_capacity: i32,
        previous: impl IntoIterator<Item = (ItemModule, bool)>,
    ) {
        for (previous, linked_storage) in previous {
            if !items.ptr_eq(&previous) && !linked_storage {
                items.add_module(&previous);
            }
        }
        items.each(item_store, |item, amount| {
            items.share().set(&item, amount.min(item_capacity));
        });
    }
}
