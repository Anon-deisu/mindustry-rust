// Source: core/src/mindustry/world/consumers/ConsumePayloadDynamic.java
use super::{Consume, ConsumeItems, ConsumptionInputs, RequirementArray};
use crate::{
    ctype::ContentRef,
    type_::{PayloadSeq, PayloadStack},
    world::{Building, meta::Stats},
};
use std::{fmt::Debug, rc::Rc};

/// The callback is an object shared by the original ConsumerRef and its UI.
/// Its retained content references are part of the content-object graph.
pub trait PayloadRequirements: Debug {
    fn get(&self, build: &Building, inputs: &ConsumptionInputs<'_>) -> RequirementArray<PayloadStack>;
    fn visit_content_refs(&self, visitor: &mut dyn FnMut(&ContentRef));
    fn visit_consumer_refs(&self, visitor: &mut dyn FnMut(&super::ConsumerRef));
}

/// UnitAssembler's callback reads the current plan through the concrete
/// building context at each invocation, rather than retaining a plan array.
#[derive(Debug)]
pub struct BuildingPayloadRequirements;

impl PayloadRequirements for BuildingPayloadRequirements {
    fn get(&self, build: &Building, inputs: &ConsumptionInputs<'_>) -> RequirementArray<PayloadStack> {
        inputs.payloads(build)
    }

    fn visit_content_refs(&self, _visitor: &mut dyn FnMut(&ContentRef)) {
        // This stateless callback retains neither a definition nor a plan.
    }
    fn visit_consumer_refs(&self, _visitor: &mut dyn FnMut(&super::ConsumerRef)) {}

}

#[derive(Debug)]
pub struct ConsumePayloadDynamic {
    pub base: Consume,
    pub payloads: Rc<dyn PayloadRequirements>,
}

impl ConsumePayloadDynamic {
    pub fn new(payloads: Rc<dyn PayloadRequirements>) -> Self {
        Self { base: Consume::default(), payloads }
    }

    pub fn building() -> Self {
        Self::new(Rc::new(BuildingPayloadRequirements))
    }

    /// The block supplies these stats, as in ConsumePayloadDynamic.display.
    pub fn display(&self, _stats: &mut Stats) {}
}

/// The caller evaluates multiplier, then invokes the original payload callback,
/// then enters this loop. Neither the array nor its stack objects are copied.
pub fn efficiency_requirements(
    payloads: &RequirementArray<PayloadStack>,
    mut inventory: impl FnMut() -> Option<PayloadSeq>,
    multiplier: f32,
) -> f32 {
    let mut index = 0;
    while index < payloads.len() {
        let reference = payloads.borrow()[index].clone();
        // getPayloads() is the contains receiver, evaluated before either
        // stack field. An empty requirement sequence never reads inventory.
        let inventory = inventory().unwrap();
        let stack = reference.borrow();
        if !inventory.contains_amount(
            &stack.item,
            ConsumeItems::required_amount(stack.amount, multiplier),
        ) {
            return 0.0;
        }
        index += 1;
    }
    1.0
}

pub fn trigger_requirements(
    payloads: &RequirementArray<PayloadStack>,
    mut inventory: impl FnMut() -> Option<PayloadSeq>,
    multiplier: f32,
) {
    let mut index = 0;
    while index < payloads.len() {
        let reference = payloads.borrow()[index].clone();
        let mut inventory = inventory().unwrap();
        let (content, amount) = {
            let stack = reference.borrow();
            (stack.item.clone(), ConsumeItems::required_amount(stack.amount, multiplier))
        };
        inventory.remove(content, amount);
        index += 1;
    }
}
