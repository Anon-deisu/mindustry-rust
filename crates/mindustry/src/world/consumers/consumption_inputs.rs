// Source: ConsumeItemDynamic.java, ConsumeLiquidsDynamic.java
//! Shared original arrays and stack objects of the building's current plan.
use super::{ConsumeMultiplier, RequirementArray};
use crate::{
    type_::{ItemStack, LiquidStack, PayloadSeq, PayloadStack},
    world::Building,
};

#[derive(Clone, Default)]
pub struct ConsumptionInputs {
    pub items: Option<RequirementArray<ItemStack>>,
    pub liquids: Option<RequirementArray<LiquidStack>>,
    /// Payload requirements selected by a building's current plan.
    ///
    /// Java's ConsumePayloads/ConsumePayloadDynamic read `Building.getPayloads()`
    /// at the point of efficiency/trigger evaluation.  Payload inventories are
    /// owned by concrete building state in Rust, so callers pass the same
    /// handle here.  `PayloadSeq` is an Rc-backed handle; cloning it keeps the
    /// inventory identity and lets the trigger phase mutate the owner through
    /// the shared sequence.
    pub payloads: Option<RequirementArray<PayloadStack>>,
    /// Fixed ConsumePayloads objects installed on the canonical Block.
    pub fixed_payloads: Vec<(RequirementArray<PayloadStack>, ConsumeMultiplier)>,
    pub payload_inventory: Option<PayloadSeq>,
    /// Filter-backed payload consumers (PayloadAmmoTurret is the stock owner).
    /// Content order is the consumer's original fitting cache order.
    pub payload_filters: Vec<super::ConsumerRef>,
    pub item_multiplier: Option<ConsumeMultiplier>,
    pub liquid_multiplier: Option<ConsumeMultiplier>,
    pub payload_multiplier: Option<ConsumeMultiplier>,
    /// The original unit-production consumer multiplier, evaluated from live rules.
    pub multiplier: Option<f32>,
}
impl ConsumptionInputs {
    fn effective_multiplier(&self, build: &Building, owner: Option<&ConsumeMultiplier>) -> f32 {
        self.multiplier
            .unwrap_or_else(|| owner.map_or(1.0, |multiplier| multiplier.get(build)))
    }
    pub fn has_consumers(&self) -> bool {
        self.items.is_some()
            || self.liquids.is_some()
            || self.payloads.is_some()
            || !self.fixed_payloads.is_empty()
            || !self.payload_filters.is_empty()
    }
    pub fn efficiency(
        &self,
        build: &Building,
        delta: f32,
        trigger_valid: bool,
        _scale: f32,
    ) -> f32 {
        let mut result: f32 = 1.0;
        if let Some(items) = &self.items {
            let multiplier = self.effective_multiplier(build, self.item_multiplier.as_ref());
            if !trigger_valid
                && !items.borrow().iter().all(|stack| {
                    let stack = stack.borrow();
                    let inventory = build.items.as_ref().unwrap();
                    i32::from(stack.item) < inventory.length() as i32
                        && inventory.has_amount(
                            stack.item,
                            (f64::from(stack.amount as f32 * multiplier) + 0.5).floor() as i32,
                        )
                })
            {
                result = 0.0;
            }
        }
        if let Some(liquids) = &self.liquids {
            let multiplier = self.effective_multiplier(build, self.liquid_multiplier.as_ref());
            // ConsumeLiquidsDynamic uses edelta directly, unlike ConsumeLiquids.
            let ed = build.edelta(delta);
            if ed <= 0.00000001 {
                return 0.0;
            }
            for stack in liquids.borrow().iter() {
                let stack = stack.borrow();
                result = crate::arc::math::Mathf::min(
                    build.liquids.as_ref().unwrap().get(stack.liquid)
                        / (stack.amount * ed * multiplier),
                    result,
                );
            }
        }
        if let Some(payloads) = &self.payloads {
            let inventory = self
                .payload_inventory
                .as_ref()
                .expect("payload requirements require a payload inventory");
            let multiplier = self.effective_multiplier(build, self.payload_multiplier.as_ref());
            for stack in payloads.borrow().iter() {
                let stack = stack.borrow();
                if !inventory.contains_amount(
                    &stack.item,
                    crate::world::consumers::ConsumeItems::required_amount(
                        stack.amount,
                        multiplier,
                    ),
                ) {
                    return 0.0;
                }
            }
        }
        for (payloads, owner_multiplier) in &self.fixed_payloads {
            let inventory = self.payload_inventory.as_ref().unwrap();
            let multiplier = self.effective_multiplier(build, Some(owner_multiplier));
            for stack in payloads.borrow().iter() {
                let stack = stack.borrow();
                if !inventory.contains_amount(
                    &stack.item,
                    crate::world::consumers::ConsumeItems::required_amount(
                        stack.amount,
                        multiplier,
                    ),
                ) {
                    return 0.0;
                }
            }
        }
        for reference in &self.payload_filters {
            let super::Consumer::PayloadFilter(filter) = &*reference.borrow() else {
                unreachable!()
            };
            // Anonymous turret efficiency runs within the original optional/required
            // consumer pass; only its inherited trigger uses the fitting cache.
            if filter.turret_ammo {
                continue;
            }
            let inventory = self.payload_inventory.as_ref().unwrap();
            if !filter
                .fitting
                .iter()
                .any(|content| inventory.contains(content))
            {
                return 0.0;
            }
        }
        result
    }
    /// ConsumeLiquidsDynamic runs at its own position in updateConsumers.
    /// The multiplier may have changed in an earlier damage/event callback.
    pub(super) fn update_liquids(
        &self,
        consumer: &super::ConsumerRef,
        build: &mut Building,
        delta: f32,
    ) {
        if let Some(liquids) = &self.liquids {
            let multiplier = self
                .multiplier
                .unwrap_or_else(|| consumer.multiplier(build));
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
    pub fn trigger(&self, build: &mut Building) {
        if let Some(payloads) = &self.payloads {
            let inventory = self
                .payload_inventory
                .as_ref()
                .expect("payload requirements require a payload inventory");
            let multiplier = self.effective_multiplier(build, self.payload_multiplier.as_ref());
            // UnitAssembler's original consumer order is payload, item,
            // liquid.  PayloadSeq is Rc-backed, so mutating this clone mutates
            // the concrete building's canonical inventory.
            let mut inventory = inventory.clone();
            for stack in payloads.borrow().iter() {
                let stack = stack.borrow();
                inventory.remove(
                    stack.item.clone(),
                    crate::world::consumers::ConsumeItems::required_amount(
                        stack.amount,
                        multiplier,
                    ),
                );
            }
        }
        for (payloads, owner_multiplier) in &self.fixed_payloads {
            let inventory = self.payload_inventory.as_ref().unwrap();
            let mut inventory = inventory.clone();
            let multiplier = self.effective_multiplier(build, Some(owner_multiplier));
            for stack in payloads.borrow().iter() {
                let stack = stack.borrow();
                inventory.remove(
                    stack.item.clone(),
                    crate::world::consumers::ConsumeItems::required_amount(
                        stack.amount,
                        multiplier,
                    ),
                );
            }
        }
        for reference in &self.payload_filters {
            let super::Consumer::PayloadFilter(filter) = &*reference.borrow() else {
                unreachable!()
            };
            let inventory = self.payload_inventory.as_ref().unwrap();
            let mut inventory = inventory.clone();
            if let Some(content) = filter
                .fitting
                .iter()
                .find(|content| inventory.contains(content))
            {
                inventory.remove_one(content.clone());
            }
        }
        if let Some(items) = &self.items {
            let multiplier = self.effective_multiplier(build, self.item_multiplier.as_ref());
            for stack in items.borrow().iter() {
                let stack = stack.borrow();
                build.items.as_mut().unwrap().remove(
                    stack.item,
                    (f64::from(stack.amount as f32 * multiplier) + 0.5).floor() as i32,
                );
            }
        }
    }

    pub fn with_block_consumers(mut self, block: &crate::world::Block) -> Self {
        let has_item_dynamic = block.consumers.iter().any(|consumer| {
            matches!(
                &*consumer.borrow(),
                crate::world::consumers::Consumer::ItemDynamic(_)
            )
        });
        let has_liquids_dynamic = block.consumers.iter().any(|consumer| {
            matches!(
                &*consumer.borrow(),
                crate::world::consumers::Consumer::LiquidsDynamic(_)
            )
        });
        let has_payload_dynamic = block.consumers.iter().any(|consumer| {
            matches!(
                &*consumer.borrow(),
                crate::world::consumers::Consumer::PayloadDynamic(_)
            )
        });
        if !has_item_dynamic {
            self.items = None;
        }
        if !has_liquids_dynamic {
            self.liquids = None;
        }
        if !has_payload_dynamic {
            self.payloads = None;
        }
        for consumer in &block.consumers {
            match &*consumer.borrow() {
                crate::world::consumers::Consumer::ItemDynamic(consumer) => {
                    self.item_multiplier = Some(consumer.base.multiplier.clone());
                }
                crate::world::consumers::Consumer::LiquidsDynamic(consumer) => {
                    self.liquid_multiplier = Some(consumer.base.multiplier.clone());
                }
                crate::world::consumers::Consumer::PayloadDynamic(consumer) => {
                    self.payload_multiplier = Some(consumer.base.multiplier.clone());
                }
                _ => {}
            }
        }
        let Some(_) = self.payload_inventory else {
            return self;
        };
        for consumer in &block.consumers {
            match &*consumer.borrow() {
                crate::world::consumers::Consumer::Payloads(payloads) => {
                    self.fixed_payloads
                        .push((payloads.payloads.clone(), payloads.base.multiplier.clone()));
                }
                crate::world::consumers::Consumer::PayloadFilter(_) => {
                    self.payload_filters.push(consumer.clone());
                }
                _ => {}
            }
        }
        self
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
        }
        .with_block_consumers(&block);

        assert_eq!(inputs.efficiency(&building, 1.0, false, 1.0), 1.0);
        inputs.trigger(&mut building);
        assert!(!inventory.contains(&required));
        assert_eq!(inputs.efficiency(&building, 1.0, false, 1.0), 0.0);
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
        let inputs = inputs.with_block_consumers(&block);
        assert_eq!(inputs.efficiency(&building, 1.0, false, 1.0), 1.0);
        inputs.trigger(&mut building);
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
        }
        .with_block_consumers(&block);

        assert_eq!(inputs.efficiency(&building, 1.0, false, 1.0), 1.0);
        inputs.trigger(&mut building);
        assert!(!inventory.contains(&first));
        assert!(inventory.contains(&second));
    }
}
