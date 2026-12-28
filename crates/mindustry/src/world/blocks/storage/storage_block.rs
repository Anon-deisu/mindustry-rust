// Source: core/src/mindustry/world/blocks/storage/StorageBlock.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java (allowDeposit)

use crate::{
    core::World,
    game::Rules,
    world::{
        Block, Building,
        blocks::distribution::runtime::LogisticsState,
        meta::{BlockFlag, BlockGroup},
        modules::ItemModule,
    },
};

impl World {
    pub fn allow_deposit(&self, building: &Building, rules: &Rules) -> bool {
        !rules.only_deposit_core
            || self.resolve_block(&building.block).always_allow_deposit
            || matches!(
                self.logistics.states.get_ref(&building.reference),
                Some(LogisticsState::Storage {
                    linked_core: Some(_)
                })
            )
    }
}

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
        item_capacity: i32,
        previous: impl IntoIterator<Item = (ItemModule, bool)>,
    ) {
        for (previous, linked_storage) in previous {
            if !items.ptr_eq(&previous) && !linked_storage {
                items.add_module(&previous);
            }
        }
        for id in 0..items.length() {
            items.set(id as i16, items.get(id as i16).min(item_capacity));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{content::Blocks, core::ContentLoader};

    #[test]
    fn core_only_deposits_follow_the_link_of_each_storage_building() {
        let mut world = ContentLoader::new().create_base_content().unwrap().world;
        let counts = (world.item_count, world.liquid_count);
        let core = Building::new(world.block(Blocks::CORE_SHARD), 1, counts, 0);
        let vault = Building::new(world.block(Blocks::VAULT), 1, counts, 0);
        let mut rules = Rules::default();
        world.logistics.states.insert_for(
            &vault.reference,
            vault.tile,
            LogisticsState::Storage { linked_core: None },
        );
        assert!(world.allow_deposit(&vault, &rules));
        rules.only_deposit_core = true;
        assert!(world.allow_deposit(&core, &rules));
        assert!(!world.allow_deposit(&vault, &rules));
        world.logistics.states.insert_for(
            &vault.reference,
            vault.tile,
            LogisticsState::Storage {
                linked_core: Some(core.reference),
            },
        );
        assert!(world.allow_deposit(&vault, &rules));
        let replacement = Building::new(world.block(Blocks::VAULT), 1, counts, 0);
        assert!(!world.allow_deposit(&replacement, &rules));
    }
}
