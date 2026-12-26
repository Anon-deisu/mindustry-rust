// Source: core/src/mindustry/world/Block.java
use super::{Block, consumers::Consumer};
use crate::{arc::math::Mathf, ctype::{ContentKey, ContentType}, type_::ItemStack};

impl Block {
    pub fn research_requirements(&self) -> Vec<ItemStack> {
        if let Some(cost) = &self.research_cost { return cost.clone(); }
        if self.research_cost_multiplier <= 0.0 { return Vec::new(); }
        self.requirements.iter().map(|stack| {
            let item_multiplier = self.research_cost_multipliers.get(&stack.item).copied().unwrap_or(1.0);
            let quantity = Mathf::round_step(60.0 * self.research_cost_multiplier
                + (stack.amount as f32).powf(1.11) * 20.0 * self.research_cost_multiplier * item_multiplier, 10.0) as i32;
            ItemStack::new(stack.item, crate::ui::format::round_amount(quantity))
        }).collect()
    }
    pub fn get_dependencies(&self, mut consumer: impl FnMut(ContentKey)) {
        for stack in &self.requirements { consumer(ContentKey { content_type: ContentType::Item, id: stack.item }); }
        for consume in &self.consumers {
            if consume.base().optional { continue; }
            if let Consumer::Items(items) = consume {
                for stack in &items.items { consumer(ContentKey { content_type: ContentType::Item, id: stack.item }); }
            }
        }
    }
}
