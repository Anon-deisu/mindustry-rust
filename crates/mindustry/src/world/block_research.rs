// Source: core/src/mindustry/world/Block.java
use super::{Block, consumers::Consumer};
use crate::arc::math::Mathf;

impl Block {
    pub fn research_requirements(&self) -> crate::type_::ItemStackArrayRef {
        if !self.research_cost.is_null() { return self.research_cost.clone(); }
        if self.research_cost_multiplier <= 0.0 { return crate::type_::ItemStackArrayRef::empty(); }
        crate::type_::ItemStackArrayRef::from_stacks(self.requirements.iter().map(|stack| {
            let stack = stack.borrow();
            let item = stack.item.as_ref().unwrap();
            let item_multiplier = self.research_cost_multipliers.get(item).copied().unwrap_or(1.0);
            let cost = 60.0 * self.research_cost_multiplier
                + Mathf::pow(stack.amount as f32, 1.11) * 20.0 * self.research_cost_multiplier * item_multiplier;
            // Arc Mathf.round(float, int) truncates before multiplying by the integer step.
            let quantity = ((cost / 10.0) as i32).wrapping_mul(10);
            crate::type_::ItemStackRef::from_item(item.clone(), crate::ui::format::round_amount(quantity))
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
