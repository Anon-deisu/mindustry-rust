// Source: core/src/mindustry/world/consumers/ConsumeItemExplode.java
use super::{Consume, Consumer, ConsumerRef, consume_item_filter::get_consumed};
use crate::{
    ContentId,
    arc::math::Mathf,
    type_::Item,
    world::{Block, Building, TILE_SIZE, meta::Stats},
};
use std::io;

/// The context resolves its canonical BuildingRef on every access, including after damage callbacks.
pub trait ConsumeItemExplodeContext {
    fn building(&self) -> &Building;
    fn items(&self) -> &[Item];
    fn delta(&self) -> f32;
    fn block_size(&self) -> i32;
    fn reactor_explosions(&self) -> bool;
    fn next_float(&mut self) -> f32;
    fn damage(&mut self, amount: f32) -> io::Result<()>;
    fn effect(&mut self, name: &str, x: f32, y: f32);
    fn blast_generator(&mut self) -> io::Result<()>;
}

#[derive(Clone, Debug)]
pub struct ConsumeItemExplode {
    pub base: Consume,
    pub damage: f32,
    pub threshold: f32,
    pub base_chance: f32,
    pub explode_effect: String,
}

impl Default for ConsumeItemExplode {
    fn default() -> Self {
        Self::new(0.5)
    }
}

impl ConsumeItemExplode {
    pub fn new(threshold: f32) -> Self {
        Self {
            base: Consume::default(),
            damage: 4.0,
            threshold,
            base_chance: 0.06,
            explode_effect: "generatespark".into(),
        }
    }

    pub fn consumes(&self, item: &Item) -> bool {
        item.explosiveness >= self.threshold
    }

    pub fn get_consumed(&self, building: &Building, items: &[Item]) -> Option<ContentId> {
        get_consumed(building, items, |item| self.consumes(item))
    }

    // These are the source class's intentional non-consuming overrides.
    pub fn apply(&self, _block: &mut Block) {}

    pub fn build(&self, _building: &Building, _table: &mut impl Sized) {}

    pub fn trigger(&self, _building: &mut Building) {}

    pub fn display(&self, _stats: &mut Stats) {}

    pub fn efficiency(&self, _building: &Building) -> f32 {
        1.0
    }

    /// Inherited ConsumeItemFilter.efficiencyMultiplier, not the overridden efficiency method.
    pub fn efficiency_multiplier(&self, building: &Building, items: &[Item]) -> f32 {
        if self.get_consumed(building, items).is_some() {
            1.0
        } else {
            0.0
        }
    }
}

impl ConsumerRef {
    fn read_item_explode<R>(&self, read: impl FnOnce(&ConsumeItemExplode) -> R) -> R {
        let consumer = self.borrow();
        let Consumer::ItemExplode(consumer) = &*consumer else {
            unreachable!("item-explode update receives its original consumer");
        };
        read(consumer)
    }

    /// Called at this consumer's position in BuildingComp.updateConsumption.
    /// Each field read borrows the original consumer only for that expression;
    /// synchronous damage and event callbacks may patch it before later reads.
    pub fn update_item_explode(&self, context: &mut impl ConsumeItemExplodeContext) -> io::Result<()> {
        if let Some(item) = self.consumed_item(context.building(), context.items()) {
            if context.reactor_explosions() {
                let chance = context.delta()
                    * self.read_item_explode(|consumer| consumer.base_chance)
                    * Mathf::clamp(context.items()[item as usize].explosiveness
                        - self.read_item_explode(|consumer| consumer.threshold));
                // Mathf.chance uses nextFloat, unlike Rand.chance's nextDouble.
                if chance as f64 >= 1.0 || (context.next_float() as f64) < chance as f64 {
                    let damage = self.read_item_explode(|consumer| consumer.damage);
                    context.damage(damage)?;

                    // Java resolves the effect receiver before evaluating its
                    // coordinates, and resolves the building again after damage.
                    let effect = self.read_item_explode(|consumer| consumer.explode_effect.clone());
                    let x = context.building().x;
                    let range_x = context.block_size() as f32 * TILE_SIZE / 2.0;
                    let x = x + (-range_x + context.next_float() * (range_x - -range_x));
                    let y = context.building().y;
                    let range_y = context.block_size() as f32 * TILE_SIZE / 2.0;
                    let y = y + (-range_y + context.next_float() * (range_y - -range_y));
                    context.effect(&effect, x, y);
                    context.blast_generator()?;
                }
            }
        }
        Ok(())
    }
}
