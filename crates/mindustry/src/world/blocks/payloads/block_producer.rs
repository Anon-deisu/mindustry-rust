// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
use super::PayloadBlock;
use crate::{
    ContentId,
    game::Rules,
    type_::ItemStack,
    world::{Block, Building},
};
#[derive(Clone, Debug)]
pub struct BlockProducer {
    pub payload: PayloadBlock,
    pub build_speed: f32,
}
impl BlockProducer {
    pub fn new(mut payload: PayloadBlock) -> Self {
        let block = &mut payload.block;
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
        Self {
            payload,
            build_speed: 0.4,
        }
    }
    pub fn requirements(recipe: Option<&Block>, rules: &Rules) -> Vec<ItemStack> {
        recipe.map_or_else(Vec::new, |block| {
            block
                .requirements
                .iter()
                .map(|stack| {
                    ItemStack::new(
                        stack.item,
                        (stack.amount as f32 * rules.build_cost_multiplier).ceil() as i32,
                    )
                })
                .collect()
        })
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
    pub recipe: Option<ContentId>,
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
