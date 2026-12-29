// Source: core/src/mindustry/world/consumers/ConsumeItemDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumeLiquidsDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumePayloadDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumePayloads.java
// Source: core/src/mindustry/world/consumers/ConsumePayloadFilter.java
//! The owner's selected plan and inventory. Consumer membership, ordering,
//! optionality and multipliers come from the actual consumer being invoked.
use super::{ConsumeItems, Consumer, ConsumerRef, RequirementArray};
use crate::{
    type_::{ItemStack, LiquidStack, PayloadSeq, PayloadStack},
    world::Building,
};

#[derive(Clone, Default)]
pub struct ConsumptionInputs {
    pub items: Option<RequirementArray<ItemStack>>,
    pub liquids: Option<RequirementArray<LiquidStack>>,
    pub payloads: Option<RequirementArray<PayloadStack>>,
    /// Java Building.getPayloads(): a shared handle to the owner's inventory.
    pub payload_inventory: Option<PayloadSeq>,
    /// Unit producers assign rules.unitCost(team) to every consumer.
    pub multiplier: Option<f32>,
}

impl ConsumptionInputs {
    pub(super) fn multiplier(&self, consumer: &ConsumerRef, build: &Building) -> f32 {
        self.multiplier.unwrap_or_else(|| consumer.multiplier(build))
    }
    pub(super) fn item_stacks(&self, consumer: &Consumer) -> Option<RequirementArray<ItemStack>> {
        match consumer {
            Consumer::Items(c) => Some(c.items.clone()),
            Consumer::ItemDynamic(_) => self.items.clone(),
            _ => unreachable!(),
        }
    }
    pub(super) fn liquid_efficiency(
        &self,
        consumer: &ConsumerRef,
        build: &Building,
        delta: f32,
    ) -> f32 {
        let ed = build.edelta(delta);
        if ed <= 0.00000001 {
            return 0.0;
        }
        let Some(liquids) = &self.liquids else {
            return 0.0;
        };
        // ConsumeLiquidsDynamic, unlike ConsumeLiquids, calls the multiplier
        // for every stack and does not multiply edelta by efficiencyScale().
        let mut min = 1.0;
        for index in 0..liquids.len() {
            let (available, amount) = {
                let array = liquids.borrow();
                let stack = array[index].borrow();
                (build.liquids.as_ref().unwrap().get(stack.liquid), stack.amount * ed)
            };
            let multiplier = self.multiplier(consumer, build);
            min = crate::arc::math::Mathf::min(available / (amount * multiplier), min);
        }
        min
    }
    pub(super) fn update_liquids(
        &self,
        consumer: &ConsumerRef,
        build: &mut Building,
        delta: f32,
    ) {
        let multiplier = self.multiplier(consumer, build);
        if let Some(liquids) = &self.liquids {
            let edelta = build.edelta(delta);
            for stack in liquids.borrow().iter() {
                let stack = stack.borrow();
                build
                    .liquids
                    .as_mut()
                    .unwrap()
                    .remove(stack.liquid, stack.amount * edelta * multiplier);
            }
        }
    }
    fn payload_stacks(&self, consumer: &ConsumerRef) -> Option<RequirementArray<PayloadStack>> {
        match &*consumer.borrow() {
            Consumer::Payloads(c) => Some(c.payloads.clone()),
            Consumer::PayloadDynamic(_) => self.payloads.clone(),
            _ => unreachable!(),
        }
    }
    pub(super) fn payload_efficiency(&self, consumer: &ConsumerRef, build: &Building) -> f32 {
        let multiplier = self.multiplier(consumer, build);
        let (Some(payloads), Some(inventory)) =
            (self.payload_stacks(consumer), &self.payload_inventory)
        else {
            return 0.0;
        };
        for stack in payloads.borrow().iter() {
            let stack = stack.borrow();
            if !inventory.contains_amount(
                &stack.item,
                ConsumeItems::required_amount(stack.amount, multiplier),
            ) {
                return 0.0;
            }
        }
        1.0
    }
    pub(super) fn trigger_payloads(&self, consumer: &ConsumerRef, build: &Building) {
        let multiplier = self.multiplier(consumer, build);
        let (Some(payloads), Some(mut inventory)) =
            (self.payload_stacks(consumer), self.payload_inventory.clone())
        else {
            return;
        };
        for stack in payloads.borrow().iter() {
            let stack = stack.borrow();
            inventory.remove(
                stack.item.clone(),
                ConsumeItems::required_amount(stack.amount, multiplier),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        type_::{ItemStack, PayloadStack},
        world::{
            Block,
            blocks::payloads::PayloadContent,
            consumers::{
                ConsumeItemDynamic, ConsumeLiquidsDynamic, ConsumeMultiplier,
                ConsumePayloadDynamic, ConsumePayloads, ConsumerContext, ConsumptionState,
            },
        },
    };

    const CONTENT: ConsumerContext<'static> = ConsumerContext {
        items: &[],
        liquids: &[],
    };

    fn efficiency(build: &mut Building, block: &Block, inputs: &ConsumptionInputs) -> f32 {
        let state = ConsumptionState::base(build);
        let pass =
            build.update_consumption_inputs(block, 1.0, state, CONTENT, inputs.clone(), None);
        assert!(pass.is_none());
        build.efficiency
    }

    #[test]
    fn fixed_payload_consumer_reads_and_consumes_owner_inventory() {
        let required = PayloadContent::Unit(4);
        let mut block = Block::new(0, "payload-owner");
        let consumer = block.add_consumer(crate::world::consumers::Consumer::Payloads(
            ConsumePayloads::new(vec![PayloadStack::one(required.clone())]),
        ));
        consumer.base_mut().multiplier = ConsumeMultiplier::Constant(2.0);
        block.init_consumers(&[], &[]);

        let mut building = Building::new(&block, 0, (0, 0), 0);
        let mut inventory = PayloadSeq::default();
        inventory.add(required.clone(), 2);
        let inputs = ConsumptionInputs {
            payload_inventory: Some(inventory.clone()),
            ..ConsumptionInputs::default()
        };

        assert_eq!(efficiency(&mut building, &block, &inputs), 1.0);
        building.consume_inputs(&block, CONTENT, inputs.clone());
        assert!(!inventory.contains(&required));
        assert_eq!(efficiency(&mut building, &block, &inputs), 0.0);
    }

    #[test]
    fn item_dynamic_uses_owner_plan_for_efficiency_and_trigger() {
        let mut block = Block::new(0, "item-dynamic-owner");
        let consumer = block.add_consumer(crate::world::consumers::Consumer::ItemDynamic(
            ConsumeItemDynamic::default(),
        ));
        consumer.base_mut().multiplier = ConsumeMultiplier::Constant(3.0);
        block.init_consumers(&[], &[]);

        let mut building = Building::new(&block, 0, (1, 0), 0);
        building.items.as_mut().unwrap().add(0, 6);
        let inputs = ConsumptionInputs {
            items: Some(RequirementArray::new(vec![ItemStack::new(0, 2)])),
            ..ConsumptionInputs::default()
        };
        let state = ConsumptionState::base(&building);
        let pass = building.update_consumption_inputs(
            &block,
            1.0,
            state,
            ConsumerContext {
                items: &[],
                liquids: &[],
            },
            inputs.clone(),
            None,
        );
        assert!(pass.is_none());
        assert_eq!(building.efficiency, 1.0);

        building.consume_inputs(
            &block,
            ConsumerContext {
                items: &[],
                liquids: &[],
            },
            inputs,
        );
        assert_eq!(building.items.as_ref().unwrap().get(0), 0);
    }

    #[test]
    fn liquids_dynamic_uses_owner_plan_for_efficiency_and_update() {
        let mut block = Block::new(0, "liquid-dynamic-owner");
        let consumer = block.add_consumer(crate::world::consumers::Consumer::LiquidsDynamic(
            ConsumeLiquidsDynamic::default(),
        ));
        block.init_consumers(&[], &[]);

        let mut building = Building::new(&block, 0, (0, 1), 0);
        building.efficiency = 1.0;
        building.liquids.as_mut().unwrap().add(0, 10.0);
        let inputs = ConsumptionInputs {
            liquids: Some(RequirementArray::new(vec![LiquidStack::new(0, 2.0)])),
            ..ConsumptionInputs::default()
        };
        let state = ConsumptionState::base(&building);
        let content = ConsumerContext {
            items: &[],
            liquids: &[],
        };
        let pass =
            building.update_consumption_inputs(&block, 1.0, state, content, inputs.clone(), None);
        assert!(pass.is_none());
        assert_eq!(building.liquids.as_ref().unwrap().get(0), 8.0);
        consumer.base_mut().update = false;
        block.reinitialize_consumers(&[], &[]);
        let pass = building.update_consumption_inputs(&block, 1.0, state, content, inputs, None);
        assert!(pass.is_none());
        assert_eq!(building.efficiency, 1.0);
        assert_eq!(building.liquids.as_ref().unwrap().get(0), 8.0);
    }

    #[test]
    fn payload_dynamic_uses_owner_plan_for_efficiency_and_trigger() {
        let required = PayloadContent::Unit(11);
        let mut block = Block::new(0, "payload-dynamic-owner");
        block.add_consumer(crate::world::consumers::Consumer::PayloadDynamic(
            ConsumePayloadDynamic::default(),
        ));
        block.init_consumers(&[], &[]);

        let mut building = Building::new(&block, 0, (0, 0), 0);
        let mut inventory = PayloadSeq::default();
        inventory.add(required.clone(), 1);
        let inputs = ConsumptionInputs {
            payloads: Some(RequirementArray::new(vec![PayloadStack::one(
                required.clone(),
            )])),
            payload_inventory: Some(inventory.clone()),
            ..ConsumptionInputs::default()
        };
        assert_eq!(efficiency(&mut building, &block, &inputs), 1.0);
        building.consume_inputs(&block, CONTENT, inputs);
        assert!(!inventory.contains(&required));
    }

    #[test]
    fn payload_filter_uses_fitting_order_and_removes_selected_payload() {
        let first = PayloadContent::Unit(2);
        let second = PayloadContent::Unit(7);
        let mut block = Block::new(0, "payload-filter-owner");
        block.add_consumer(crate::world::consumers::Consumer::PayloadFilter(
            crate::world::consumers::ConsumePayloadFilter::new(vec![first.clone(), second.clone()]),
        ));
        block.init_consumers(&[], &[]);

        let mut building = Building::new(&block, 0, (0, 0), 0);
        let mut inventory = PayloadSeq::default();
        inventory.add(first.clone(), 1);
        inventory.add(second.clone(), 1);
        let inputs = ConsumptionInputs {
            payload_inventory: Some(inventory.clone()),
            ..ConsumptionInputs::default()
        };

        assert_eq!(efficiency(&mut building, &block, &inputs), 1.0);
        building.consume_inputs(&block, CONTENT, inputs);
        assert!(!inventory.contains(&first));
        assert!(inventory.contains(&second));
    }
}
