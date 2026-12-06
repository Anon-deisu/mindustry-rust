// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
use super::PayloadBlock;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use crate::{
    ContentId,
    ctype::ContentRef,
    game::Rules,
    type_::ItemStack,
    world::{Block, Building, consumers::{RequirementArray, empty_item_requirements}},
};
#[derive(Clone, Debug)]
pub struct BlockProducer {
    pub payload: PayloadBlock,
    pub build_speed: f32,
    // The constructor's original ObjectMap<Block, ItemStack[]> belongs to this
    // BlockProducer definition, not to each produced-building instance.
    requirements_cache: Rc<RefCell<HashMap<ContentRef, RequirementArray<ItemStack>>>>,
}
impl BlockProducer {
    pub fn new(block: &mut Block) -> Self {
        let payload = PayloadBlock::new(block);
        block.size = 3;
        block.update = true;
        block.outputs_payload = true;
        block.has_items = true;
        block.accepts_items = true;
        block.solid = true;
        block.has_power = true;
        block.accepts_unit_payloads = false;
        block.rotate = true;
        block.region_rotated1 = 1;
        block.add_consumer(crate::world::consumers::Consumer::ItemDynamic(
            crate::world::consumers::ConsumeItemDynamic::building(),
        ));
        Self {
            payload,
            build_speed: 0.4,
            requirements_cache: Rc::new(RefCell::new(HashMap::new())),
        }
    }
    pub fn requirements(&self, recipe: Option<&Block>, rules: &Rules) -> RequirementArray<ItemStack> {
        let Some(block) = recipe else { return empty_item_requirements(); };
        let array = {
            let mut cache = self.requirements_cache.borrow_mut();
            let array = cache.entry(block.reference()).or_insert_with(|| {
                RequirementArray::new(block.requirements.clone())
            });
            if array.len() != block.requirements.len() {
                *array = RequirementArray::new(block.requirements.clone());
            }
            array.clone()
        };
        // ItemStack.copy is intentional only on cache creation/length change.
        // Later calls mutate the same stack objects retained by ReqImage closures.
        for (target, source) in array.borrow().iter().zip(&block.requirements) {
            let mut target = target.borrow_mut();
            target.item = source.item;
            target.amount = crate::arc::math::Mathf::ceil(source.amount as f32 * rules.build_cost_multiplier);
        }
        array
    }
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        for reference in self.requirements_cache.borrow().keys() {
            visitor(reference);
        }
    }
    pub(crate) fn requirements_cache_allocation_id(&self) -> usize {
        Rc::as_ptr(&self.requirements_cache) as usize
    }
    pub(crate) fn requirements_cache_reference_count(&self) -> usize {
        Rc::strong_count(&self.requirements_cache)
    }
    pub(crate) fn requirements_cache(&self) -> std::cell::Ref<'_, HashMap<ContentRef, RequirementArray<ItemStack>>> {
        self.requirements_cache.borrow()
    }
    pub fn get_maximum_accepted(recipe: Option<&Block>, item: ContentId) -> i32 {
        recipe
            .and_then(|block| block.requirements.iter().find(|stack| stack.item == item))
            .map_or(0, |stack| stack.amount * 2)
    }
    pub fn accept_item(recipe: Option<&Block>, building: &Building, item: ContentId) -> bool {
        building.items.as_ref().unwrap().get(item) < Self::get_maximum_accepted(recipe, item)
    }
}
pub struct BlockProducerState {
    pub payload: super::PayloadBlockState,
    pub progress: f32,
    pub time: f32,
    pub heat: f32,
    pub recipe: Option<ContentRef>,
}
impl Default for BlockProducerState {
    fn default() -> Self {
        Self {
            payload: super::PayloadBlockState::default(),
            progress: 0.0,
            time: 0.0,
            heat: 0.0,
            recipe: None,
        }
    }
}
impl BlockProducerState {
    pub fn fraction(&self, recipe: Option<&Block>) -> f32 {
        recipe.map_or(0.0, |block| self.progress / block.build_time)
    }
    pub fn should_consume(&self, building: &Building, recipe: Option<&Block>) -> bool {
        building.enabled && recipe.is_some() && self.payload.payload.is_none()
    }
}
