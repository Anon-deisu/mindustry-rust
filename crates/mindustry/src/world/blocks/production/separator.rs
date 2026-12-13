// Source: core/src/mindustry/world/blocks/production/Separator.java
use super::{BuildingLease, ProductionBlock, ProductionContext, lerp_delta, read_f32};
use crate::{
    TilePosition,
    arc::math::Mathf,
    type_::ItemStackArrayRef,
    world::{Block, Building, Definition},
};
use std::io::{Read, Write};

pub struct Separator {
    pub drawer: crate::world::draw::Drawer,
    pub results: ItemStackArrayRef,
    pub consumed_items: Option<crate::world::consumers::ConsumerRef>,
    pub craft_time: f32,
}
impl Separator {
    pub fn new(block: &mut Block) -> Self {
        block.update = true;
        block.solid = true;
        block.has_items = true;
        block.has_liquids = true;
        block.sync = true;
        Self {
            drawer: crate::world::draw::Drawer::default(),
            results: ItemStackArrayRef::empty(),
            consumed_items: None,
            craft_time: 0.0,
        }
    }
    /// Separator.init retains its original ConsumeItems object. The consumer's
    /// public items field can later point at a different original array.
    pub fn input_stacks(&self) -> Option<ItemStackArrayRef> {
        self.consumed_items.as_ref().map(|consumer| {
            let consumer = consumer.borrow();
            let crate::world::consumers::Consumer::Items(consumer) = &*consumer else { unreachable!() };
            consumer.items.clone()
        })
    }
    pub fn output_percentages(&self) -> Vec<(crate::ctype::ContentRef, i32)> {
        let sum = self.result_weight();
        self.results
            .iter()
            .map(|stack| {
                (
                    stack.borrow().item.as_ref().unwrap().clone(),
                    (stack.amount() as f32 / sum as f32 * 100.0) as i32,
                )
            })
            .collect()
    }
    fn result_weight(&self) -> i32 {
        self.results.iter().fold(0_i32, |sum, stack| sum.wrapping_add(stack.amount()))
    }
}

pub struct SeparatorBuild {
    pub base: BuildingLease,
    pub progress: f32,
    pub total_progress: f32,
    pub warmup: f32,
    pub seed: i32,
}
impl SeparatorBuild {
    pub fn new(base: Building, tile_position: TilePosition) -> Self {
        Self {
            base: BuildingLease::new(base),
            progress: 0.0,
            total_progress: 0.0,
            warmup: 0.0,
            seed: Mathf::random_seed_i32(tile_position as i64, 0, i32::MAX - 1),
        }
    }
    pub fn should_consume(&self, block: &Separator, definition: &Block) -> bool {
        Self::should_consume_base(&self.base, block, definition)
    }
    pub(super) fn should_consume_base(base: &Building, block: &Separator, definition: &Block) -> bool {
        let items = base.items.as_ref().unwrap();
        let mut total = items.total();
        if let Some(consumed) = block.input_stacks() {
            for stack in consumed.iter() {
                total = total.wrapping_sub(items.get(stack.borrow().item.as_ref().unwrap()));
            }
        }
        total < definition.item_capacity && base.enabled
    }
    pub fn can_dump(&self, block: &Block, item: &crate::ctype::ContentRef) -> bool {
        !block.consumes_item(item)
    }
    pub fn should_ambient_sound(&self) -> bool {
        self.base.efficiency > 0.0
    }
    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        self.total_progress += self.warmup * self.base.delta(delta);
        if self.base.efficiency > 0.0 {
            let craft_time = {
                let config = definition.borrow();
                let ProductionBlock::Separator(block) = &*config else { unreachable!() };
                block.craft_time
            };
            self.progress += self.base.get_progress_increase(craft_time, delta);
            self.warmup = lerp_delta(self.warmup, 1.0, 0.02, delta);
        } else {
            self.warmup = lerp_delta(self.warmup, 0.0, 0.02, delta);
        }
        if self.progress >= 1.0 {
            self.progress %= 1.0;
            let item = {
                let config = definition.borrow();
                let ProductionBlock::Separator(block) = &*config else { unreachable!() };
                let sum = block.result_weight();
                let random = Mathf::random_seed_i32(self.seed as i64, 0, sum.wrapping_sub(1));
                self.seed = self.seed.wrapping_add(1);
                let mut count = 0_i32;
                let mut item = None;
                for stack in &block.results {
                    let next = count.wrapping_add(stack.amount());
                    if random >= count && random < next {
                        item = stack.borrow().item.clone();
                        break;
                    }
                    count = next;
                }
                item
            };
            context.consume(&mut self.base);
            if let Some(item) = item {
                let capacity = context.block(definition.content_ref()).item_capacity;
                if self.base.items.as_ref().unwrap().get(&item) < capacity {
                    context.offload(&mut self.base, &item)?;
                }
            }
        }
        let interval = context.block(definition.content_ref()).dump_time as f32 / self.base.time_scale;
        if context.dump_timer_building(&mut self.base, interval) {
            context.dump(&mut self.base, None)?;
        }
        Ok(())
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&self.progress.to_be_bytes())?;
        write.write_all(&self.warmup.to_be_bytes())?;
        write.write_all(&self.seed.to_be_bytes())
    }
    pub fn read_state(&mut self, read: &mut impl Read, revision: u8) -> std::io::Result<()> {
        self.progress = read_f32(read)?;
        self.warmup = read_f32(read)?;
        if revision == 1 {
            let mut bytes = [0; 4];
            read.read_exact(&mut bytes)?;
            self.seed = i32::from_be_bytes(bytes);
        }
        Ok(())
    }
}
