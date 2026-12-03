// Source: core/src/mindustry/world/blocks/production/Separator.java
use super::{BuildingLease, ProductionContext, lerp_delta, read_f32};
use crate::{
    ContentId, TilePosition,
    arc::math::Mathf,
    type_::ItemStack,
    world::{Block, Building},
};
use std::io::{Read, Write};

#[derive(Clone)]
pub struct Separator {
    pub drawer: crate::world::draw::Drawer,
    pub block: Block,
    pub results: Vec<ItemStack>,
    pub consumed_items: Vec<ItemStack>,
    pub craft_time: f32,
}
impl Separator {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.update = true;
        block.solid = true;
        block.has_items = true;
        block.has_liquids = true;
        block.sync = true;
        Self {
            drawer: crate::world::draw::Drawer::default(),
            block,
            results: Vec::new(),
            consumed_items: Vec::new(),
            craft_time: 0.0,
        }
    }
    pub fn consumes_item(&self, item: ContentId) -> bool {
        self.consumed_items.iter().any(|stack| stack.item == item)
    }
    pub fn output_percentages(&self) -> Vec<(ContentId, i32)> {
        let sum: i32 = self.results.iter().map(|stack| stack.amount).sum();
        self.results
            .iter()
            .map(|stack| {
                (
                    stack.item,
                    (stack.amount as f32 / sum as f32 * 100.0) as i32,
                )
            })
            .collect()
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
    pub fn should_consume(&self, block: &Separator) -> bool {
        let items = self.base.items.as_ref().unwrap();
        let mut total = items.total();
        for stack in &block.consumed_items {
            total -= items.get(stack.item);
        }
        total < block.block.item_capacity && self.base.enabled
    }
    pub fn can_dump(&self, block: &Separator, item: ContentId) -> bool {
        !block.consumes_item(item)
    }
    pub fn should_ambient_sound(&self) -> bool {
        self.base.efficiency > 0.0
    }
    pub fn update_tile(
        &mut self,
        block: &Separator,
        delta: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        self.total_progress += self.warmup * self.base.delta(delta);
        if self.base.efficiency > 0.0 {
            self.progress += self.base.get_progress_increase(block.craft_time, delta);
            self.warmup = lerp_delta(self.warmup, 1.0, 0.02, delta);
        } else {
            self.warmup = lerp_delta(self.warmup, 0.0, 0.02, delta);
        }
        if self.progress >= 1.0 {
            self.progress %= 1.0;
            let sum: i32 = block.results.iter().map(|stack| stack.amount).sum();
            let random = Mathf::random_seed_i32(self.seed as i64, 0, sum - 1);
            self.seed = self.seed.wrapping_add(1);
            let mut count = 0;
            let mut item = None;
            for stack in &block.results {
                if random >= count && random < count + stack.amount {
                    item = Some(stack.item);
                    break;
                }
                count += stack.amount;
            }
            context.consume(&mut self.base);
            if let Some(item) = item {
                if self.base.items.as_ref().unwrap().get(item) < block.block.item_capacity {
                    context.offload(&mut self.base, item)?;
                }
            }
        }
        if context.dump_timer(
            &self.base,
            block.block.dump_time as f32 / self.base.time_scale,
        ) {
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
