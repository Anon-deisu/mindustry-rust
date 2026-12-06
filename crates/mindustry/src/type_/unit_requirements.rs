// Source: core/src/mindustry/type/UnitType.java (production and research requirements).
use super::{ItemSeq, ItemStack, PayloadStack, UnitType};
use crate::{
    ContentId,
    ctype::{ContentKey, ContentRef, ContentType, ContentValue},
    world::consumers::RequirementArray,
};
use std::cell::Ref;

/// Recipe values read from the original definitions in source block order.
pub enum UnitProductionRecipe {
    Reconstructor {
        previous: ContentRef,
        requirements: RequirementArray<ItemStack>,
        time: f32,
    },
    Factory {
        requirements: RequirementArray<ItemStack>,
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
    fn block_requirements(&self, block: &ContentRef) -> &[ItemStack];
    fn item_count(&self) -> usize;
    fn item_cost(&self, item: ContentId) -> f32;
    fn production_recipe(&self, unit: &ContentRef) -> Option<UnitProductionRecipe>;
    fn reconstructor_dependencies(&self, unit: &ContentRef) -> Vec<ContentRef>;
}

pub struct UnitRequirements {
    pub items: Vec<ItemStack>,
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
                // Recipe transport retains the original consumer array. This
                // existing material-calculation result owns the computed values.
                items: requirements.borrow().iter().map(|stack| *stack.borrow()).collect(),
                previous: Some(previous),
                time,
            }),
            UnitProductionRecipe::Factory { requirements, time } => Some(UnitRequirements {
                // This public material-calculation API still returns owned values;
                // recipe transport and the real consumer retain the original array.
                items: requirements.borrow().iter().map(|stack| *stack.borrow()).collect(),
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
                                requirement.item,
                                requirement.amount.wrapping_mul(amount),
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
                                requirement.item,
                                requirement.amount.wrapping_mul(amount),
                            );
                        }
                    }
                }
                Some(UnitRequirements {
                    items: items.to_array(),
                    previous: None,
                    time,
                })
            }
        }
    }
    pub fn get_total_requirements(
        &self,
        source: &dyn UnitRequirementSource,
    ) -> Ref<'_, [ItemStack]> {
        if self.total_requirements.borrow().is_none() {
            let result = self.get_requirements(source);
            // Source establishes the empty array before traversing previous reconstructor units.
            self.total_requirements.replace(Some(Vec::new()));
            if let Some(result) = result {
                let mut total = ItemSeq::new(source.item_count());
                total.add_stacks(&result.items);
                if let Some(previous) = result.previous {
                    total.add_stacks(&source.unit_type(&previous).get_total_requirements(source));
                }
                self.total_requirements.replace(Some(total.to_array()));
            }
            for stack in self.total_requirements.borrow().as_ref().unwrap() {
                self.build_time.set(
                    self.build_time.get() + source.item_cost(stack.item) * stack.amount as f32,
                );
            }
        }
        Ref::map(self.total_requirements.borrow(), |requirements| {
            requirements.as_deref().unwrap()
        })
    }
    pub fn get_build_time(&self, source: &dyn UnitRequirementSource) -> f32 {
        drop(self.get_total_requirements(source));
        self.build_time.get()
    }
    pub fn get_first_requirements(
        &self,
        source: &dyn UnitRequirementSource,
    ) -> Ref<'_, Option<Vec<ItemStack>>> {
        if self.first_requirements.borrow().is_none() {
            self.first_requirements.replace(
                self.get_requirements(source)
                    .map(|requirements| requirements.items),
            );
        }
        self.first_requirements.borrow()
    }
    pub fn research_requirements(
        &self,
        source: &dyn UnitRequirementSource,
    ) -> Ref<'_, [ItemStack]> {
        if self.cached_requirements.borrow().is_none() {
            if let Some(requirements) = self.get_requirements(source) {
                self.cached_requirements.replace(Some(
                    requirements
                        .items
                        .into_iter()
                        .map(|stack| {
                            ItemStack::new(
                                stack.item,
                                crate::ui::format::round_amount(
                                    (stack.amount as f32 * self.research_cost_multiplier) as i32,
                                ),
                            )
                        })
                        .filter(|stack| stack.amount > 0)
                        .collect(),
                ));
            }
        }
        // No production recipe invokes UnlockableContent.researchRequirements, whose source result is empty.
        Ref::map(self.cached_requirements.borrow(), |requirements| {
            requirements.as_deref().unwrap_or(&[])
        })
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
                .map(|stack| ContentValue::Other(ContentKey {
                    content_type: ContentType::Item,
                    id: stack.item,
                })),
        );
        result
    }
}
