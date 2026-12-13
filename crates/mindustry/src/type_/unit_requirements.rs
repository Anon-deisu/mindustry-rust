// Source: core/src/mindustry/type/UnitType.java (production and research requirements).
use super::{ItemSeq, ItemStackRef, ItemStackArrayRef, PayloadStack, UnitType};
use crate::{
    ContentId,
    ctype::{ContentRef, ContentValue},
    world::consumers::RequirementArray,
};

/// Recipe values read from the original definitions in source block order.
pub enum UnitProductionRecipe {
    Reconstructor {
        previous: ContentRef,
        requirements: ItemStackArrayRef,
        time: f32,
    },
    Factory {
        requirements: ItemStackArrayRef,
        time: f32,
    },
    Assembler {
        requirements: RequirementArray<PayloadStack>,
        time: f32,
    },
}

/// The factory owner supplies exact subtype/recipe selection; content remains in its canonical stores.
pub trait UnitRequirementSource {
    fn unit_type(&self, unit: &ContentRef) -> &UnitType;
    fn block_requirements(&self, block: &ContentRef) -> &ItemStackArrayRef;
    fn item_count(&self) -> usize;
    fn item_reference(&self, item: ContentId) -> ContentRef;
    fn item_id(&self, item: &ContentRef) -> ContentId;
    fn item_cost(&self, item: &ContentRef) -> f32;
    fn production_recipe(&self, unit: &ContentRef) -> Option<UnitProductionRecipe>;
    fn reconstructor_dependencies(&self, unit: &ContentRef) -> Vec<ContentRef>;
}

pub struct UnitRequirements {
    pub items: ItemStackArrayRef,
    pub previous: Option<ContentRef>,
    pub time: f32,
}

impl UnitType {
    pub fn get_requirements(&self, source: &dyn UnitRequirementSource) -> Option<UnitRequirements> {
        match source.production_recipe(&self.unlockable.content.reference())? {
            UnitProductionRecipe::Reconstructor {
                previous,
                requirements,
                time,
            } => Some(UnitRequirements {
                // Java returns the consumer's original ItemStack[]; no element copy.
                items: requirements.clone(),
                previous: Some(previous),
                time,
            }),
            UnitProductionRecipe::Factory { requirements, time } => Some(UnitRequirements {
                // The original factory recipe and caller share this array.
                items: requirements.clone(),
                previous: None,
                time,
            }),
            UnitProductionRecipe::Assembler { requirements, time } => {
                let mut items = ItemSeq::new(source.item_count());
                let mut index = 0;
                while index < requirements.len() {
                    let stack_ref = requirements.borrow()[index].clone();
                    index += 1;
                    let (content, amount) = {
                        let stack = stack_ref.borrow();
                        (stack.item.clone(), stack.amount)
                    };
                    // Release array/stack borrows before the recursive source calls.
                    // UnitType.getRequirements only expands Block and UnitType
                    // payload entries. Other UnlockableContent contributes no
                    // material entries, matching the source's two instanceof arms.
                    if let crate::world::blocks::payloads::PayloadContent::Block(reference) =
                        &content
                    {
                        for requirement in source.block_requirements(reference) {
                            items.add(
                                source.item_id(requirement.borrow().item.as_ref().unwrap()),
                                requirement.amount().wrapping_mul(amount),
                            );
                        }
                    } else if let crate::world::blocks::payloads::PayloadContent::Unit(id) =
                        &content
                    {
                        for requirement in source
                            .unit_type(id)
                            .get_total_requirements(source)
                            .iter()
                        {
                            items.add(
                                source.item_id(requirement.borrow().item.as_ref().unwrap()),
                                requirement.amount().wrapping_mul(amount),
                            );
                        }
                    }
                }
                Some(UnitRequirements {
                    items: items.to_array(|id| source.item_reference(id)),
                    previous: None,
                    time,
                })
            }
        }
    }
    pub fn get_total_requirements(&self, source: &dyn UnitRequirementSource) -> ItemStackArrayRef {
        if self.total_requirements.borrow().is_null() {
            let result = self.get_requirements(source);
            self.total_requirements.replace(ItemStackArrayRef::empty());
            if let Some(result) = result {
                let mut total = ItemSeq::new(source.item_count());
                for stack in &result.items { total.add(source.item_id(stack.borrow().item.as_ref().unwrap()), stack.amount()); }
                if let Some(previous) = result.previous {
                    for stack in &source.unit_type(&previous).get_total_requirements(source) {
                        total.add(source.item_id(stack.borrow().item.as_ref().unwrap()), stack.amount());
                    }
                }
                self.total_requirements.replace(total.to_array(|id| source.item_reference(id)));
            }
            for stack in &*self.total_requirements.borrow() {
                self.build_time.set(self.build_time.get() + source.item_cost(stack.borrow().item.as_ref().unwrap()) * stack.amount() as f32);
            }
        }
        self.total_requirements.borrow().clone()
    }
    pub fn get_build_time(&self, source: &dyn UnitRequirementSource) -> f32 {
        self.get_total_requirements(source);
        self.build_time.get()
    }
    pub fn get_first_requirements(&self, source: &dyn UnitRequirementSource) -> ItemStackArrayRef {
        if self.first_requirements.borrow().is_null() {
            if let Some(requirements) = self.get_requirements(source) {
                self.first_requirements.replace(requirements.items);
            }
        }
        self.first_requirements.borrow().clone()
    }
    pub fn research_requirements(
        &self,
        source: &dyn UnitRequirementSource,
    ) -> ItemStackArrayRef {
        if self.cached_requirements.borrow().is_null() {
            if let Some(requirements) = self.get_requirements(source) {
                self.cached_requirements.replace(ItemStackArrayRef::from_stacks(
                    requirements.items.iter().map(|stack| {
                        ItemStackRef::from_item(stack.borrow().item.as_ref().unwrap().clone(), crate::ui::format::round_amount(
                            (stack.amount() as f32 * self.research_cost_multiplier) as i32,
                        ))
                    }).filter(|stack| stack.amount() > 0).collect(),
                ));
            }
        }
        // Source super.researchRequirements returns the one ItemStack.empty array.
        let requirements = self.cached_requirements.borrow();
        if requirements.is_null() { ItemStackArrayRef::empty() } else { requirements.clone() }
    }
    pub fn get_dependencies(&self, source: &dyn UnitRequirementSource) -> Vec<ContentValue> {
        let mut result = source
            .reconstructor_dependencies(&self.unlockable.content.reference())
            .into_iter()
            .map(ContentValue::Block)
            .collect::<Vec<_>>();
        result.extend(
            self.research_requirements(source)
                .iter()
                .map(|stack| ContentValue::Item(stack.borrow().item.as_ref().unwrap().clone())),
        );
        result
    }
}
