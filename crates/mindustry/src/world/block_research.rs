// Source: core/src/mindustry/world/Block.java
use super::{Block, consumers::Consumer};
use crate::arc::math::Mathf;

impl Block {
    pub fn research_requirements(&self) -> crate::type_::ItemStackArrayRef {
        if !self.research_cost.is_null() { return self.research_cost.clone(); }
        if self.research_cost_multiplier <= 0.0 { return crate::type_::ItemStackArrayRef::empty(); }
        crate::type_::ItemStackArrayRef::from_stacks(self.requirements.iter().map(|stack| {
            let item_multiplier = self.research_cost_multipliers.get(stack.borrow().item.as_ref().unwrap()).copied().unwrap_or(1.0);
            let quantity = Mathf::round_step(60.0 * self.research_cost_multiplier
                + (stack.amount() as f32).powf(1.11) * 20.0 * self.research_cost_multiplier * item_multiplier, 10.0) as i32;
            crate::type_::ItemStackRef::from_item(stack.borrow().item.as_ref().unwrap().clone(), crate::ui::format::round_amount(quantity))
        }).collect())
    }
    pub fn get_dependencies(&self, mut consumer: impl FnMut(crate::ctype::ContentRef)) {
        for stack in &self.requirements { consumer(stack.borrow().item.as_ref().unwrap().clone()); }
        for consume in &self.consume_builder {
            let array = {
                let consume = consume.borrow();
                if consume.base().optional { continue; }
                match &*consume {
                    Consumer::Items(items) => Some(items.items.clone()),
                    _ => None,
                }
            };
            if let Some(array) = array {
                // The content callback may replace an array member. Enhanced-for
                // captures the original array and reads each current element.
                let count = array.len();
                for index in 0..count {
                    let item = array.get(index).unwrap().borrow().item.as_ref().unwrap().clone();
                    consumer(item);
                }
            }
        }
    }
}
