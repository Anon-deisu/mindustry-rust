// Source: core/src/mindustry/world/consumers/ConsumePayloads.java
use super::{Consume, RequirementArray, consume_payload_dynamic};
use crate::{
    type_::{PayloadSeq, PayloadStack},
    world::meta::{Stat, StatValue, Stats},
};

#[derive(Debug)]
pub struct ConsumePayloads {
    pub base: Consume,
    pub payloads: RequirementArray<PayloadStack>,
}

impl ConsumePayloads {
    pub fn new(payloads: RequirementArray<PayloadStack>) -> Self {
        Self { base: Consume::default(), payloads }
    }

    pub fn efficiency_with_multiplier(&self, inventory: &PayloadSeq, multiplier: f32) -> f32 {
        consume_payload_dynamic::efficiency_requirements(&self.payloads, || Some(inventory.clone()), multiplier)
    }

    pub fn trigger_with_multiplier(&self, inventory: &mut PayloadSeq, multiplier: f32) {
        consume_payload_dynamic::trigger_requirements(&self.payloads, || Some(inventory.clone()), multiplier);
    }

    pub fn display(&self, stats: &mut Stats) {
        let mut index = 0;
        while index < self.payloads.len() {
            let stack = self.payloads.borrow()[index].clone();
            // Each Java lambda captures this stack object, not the Seq or an
            // array index. Booster does not change ConsumePayloads' stat key.
            stats.add(Stat::INPUT, StatValue::PayloadStack { stack });
            index += 1;
        }
    }
}
