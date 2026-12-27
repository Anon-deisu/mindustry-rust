// Source: ConsumeItemDynamic.java, ConsumeLiquidsDynamic.java
//! Shared original arrays and stack objects of the building's current plan.
use super::RequirementArray;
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
    pub payload_inventory: Option<PayloadSeq>,
    /// The original unit-production consumer multiplier, evaluated from live rules.
    pub multiplier: Option<f32>,
}
impl ConsumptionInputs {
    pub fn has_consumers(&self) -> bool {
        self.items.is_some() || self.liquids.is_some() || self.payloads.is_some()
    }
    pub fn efficiency(
        &self,
        build: &Building,
        delta: f32,
        trigger_valid: bool,
        _scale: f32,
    ) -> f32 {
        let multiplier = self.multiplier.unwrap_or(1.0);
        let mut result: f32 = 1.0;
        if let Some(items) = &self.items {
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
            let multiplier = self.multiplier.unwrap_or(1.0);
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
        result
    }
    pub fn update(&self, build: &mut Building, delta: f32) {
        if let Some(liquids) = &self.liquids {
            let edelta = build.edelta(delta);
            let multiplier = self.multiplier.unwrap_or(1.0);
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
            let multiplier = self.multiplier.unwrap_or(1.0);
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
        if let Some(items) = &self.items {
            let multiplier = self.multiplier.unwrap_or(1.0);
            for stack in items.borrow().iter() {
                let stack = stack.borrow();
                build.items.as_mut().unwrap().remove(
                    stack.item,
                    (f64::from(stack.amount as f32 * multiplier) + 0.5).floor() as i32,
                );
            }
        }
    }
}
