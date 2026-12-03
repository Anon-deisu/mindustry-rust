// Source: core/src/mindustry/maps/filters/RandomItemFilter.java
use crate::{ContentId, core::World, type_::ItemStack};

#[derive(Clone, Debug)]
pub struct RandomItemFilter { pub drops: Vec<ItemStack>, pub chance: f32 }
impl Default for RandomItemFilter { fn default() -> Self { Self { drops: Vec::new(), chance: 0.3 } } }

impl RandomItemFilter {
    pub fn is_post(&self) -> bool { true }
    pub fn apply(&self, world: &mut World, is_storage: impl Fn(ContentId) -> bool, is_core: impl Fn(ContentId) -> bool) {
        // Deliberately iterate every linked tile like Java, not just centers.
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if is_storage(tile.block) && !is_core(tile.block) {
                let building_id = tile.build_id().expect("Storage tile has no building");
                let capacity = world.blocks[tile.block as usize].item_capacity;
                for stack in &self.drops {
                    if self.chance >= 1.0 || world.rng.next_float() < self.chance {
                        let amount = world.rng.random_int_max(stack.amount).min(capacity);
                        world.buildings.get_mut(&building_id).unwrap().items.as_mut().expect("Storage building has no item module").add(stack.item, amount);
                    }
                }
            }
        }
    }
}
