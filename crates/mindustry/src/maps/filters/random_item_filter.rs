// Source: core/src/mindustry/maps/filters/RandomItemFilter.java
use crate::{
    arc::math::Mathf, core::World, ctype::ContentRef, entities::UnitWorld, type_::ItemStack,
};

#[derive(Clone, Debug)]
pub struct RandomItemFilter {
    pub drops: Vec<ItemStack>,
    pub chance: f32,
}
impl Default for RandomItemFilter {
    fn default() -> Self {
        Self {
            drops: Vec::new(),
            chance: 0.3,
        }
    }
}

impl RandomItemFilter {
    pub fn is_post(&self) -> bool {
        true
    }
    pub fn apply(
        &self,
        world: &mut World,
        units: &mut UnitWorld,
        is_storage: impl Fn(&ContentRef) -> bool,
        is_core: impl Fn(&ContentRef) -> bool,
    ) {
        // Deliberately iterate every linked tile like Java, not just centers.
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if is_storage(&tile.block) && !is_core(&tile.block) {
                let block = tile.block.clone();
                let building = tile.build.as_ref().unwrap().clone();
                for stack in &self.drops {
                    if Mathf::chance(&mut world.rng, self.chance as f64) {
                        let random = world.rng.random_int_max(stack.amount);
                        let capacity = world.resolve_block(&block).item_capacity;
                        let amount = random.min(capacity);
                        world
                            .resolve_building_ref_mut(units, &building, None)
                            .items
                            .as_mut()
                            .unwrap()
                            .add(stack.item, amount);
                    }
                }
            }
        }
    }
}
