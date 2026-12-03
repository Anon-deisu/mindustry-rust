// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
use super::{Payload, PayloadBlock, PayloadBlockState, PayloadRuntimeError};
use crate::{
    core::World,
    world::{
        consumers::{ConsumePower, Consumer},
        Block, Building, ItemContext,
    },
    ContentId,
};

#[derive(Clone, Debug)]
pub struct PayloadLoader {
    pub payload: PayloadBlock,
    pub timer_load: usize,
    pub load_time: f32,
    pub items_loaded: i32,
    pub liquids_loaded: f32,
    pub max_block_size: i32,
    pub max_power_consumption: f32,
    pub load_power_dynamic: bool,
    pub base_power_use: f32,
}
impl PayloadLoader {
    pub fn new(mut payload: PayloadBlock) -> Self {
        let block = &mut payload.block;
        let timer_load = block.timers as usize;
        block.timers += 1;
        block.has_items = true;
        block.has_liquids = true;
        block.has_power = true;
        block.item_capacity = 100;
        block.liquid_capacity = 100.0;
        block.update = true;
        block.outputs_payload = true;
        block.size = 3;
        block.rotate = true;
        block.can_overdrive = false;
        Self {
            payload,
            timer_load,
            load_time: 2.0,
            items_loaded: 8,
            liquids_loaded: 40.0,
            max_block_size: 3,
            max_power_consumption: 40.0,
            load_power_dynamic: true,
            base_power_use: 0.0,
        }
    }
    /// Dynamic requestedPower is dispatched through power_usage; inherited
    /// usage/capacity remain zero, as in ConsumePowerDynamic.
    pub fn init(&mut self) {
        if self.load_power_dynamic {
            let block = &mut self.payload.block;
            self.base_power_use = block
                .cons_power
                .as_ref()
                .map_or(0.0, |consumer| consumer.usage);
            let power = ConsumePower::new(0.0, 0.0, false);
            block.add_consumer(Consumer::Power(power));
        }
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
    pub fn power_usage(&self, state: &PayloadLoaderState, blocks: &[Block]) -> f32 {
        if state.should_consume() {
            if state.has_battery(blocks) && !state.exporting {
                self.max_power_consumption + self.base_power_use
            } else {
                self.base_power_use
            }
        } else {
            0.0
        }
    }
    pub fn accept_payload(
        &self,
        state: &PayloadLoaderState,
        payload: &Payload,
        blocks: &[Block],
    ) -> bool {
        if !state.base.accept_payload() || !payload.fits(self.max_block_size as f32, blocks) {
            return false;
        }
        let Payload::Build(build) = payload else {
            return false;
        };
        let block = &blocks[build.build.block as usize];
        (block.has_items
            && block.unloadable
            && block.item_capacity >= 10
            && block.size <= self.max_block_size)
            || (block.has_liquids && block.liquid_capacity >= 10.0)
            || block
                .cons_power
                .as_ref()
                .is_some_and(|power| power.buffered)
    }
    pub fn accept_item(&self, building: &Building, source_is_unloader: bool) -> bool {
        building.items.as_ref().unwrap().total() < self.payload.block.item_capacity
            && !source_is_unloader
    }
    pub fn accept_liquid(
        &self,
        building: &Building,
        liquid: ContentId,
        source_is_unloader: bool,
    ) -> bool {
        let module = building.liquids.as_ref().unwrap();
        (module.current() == liquid || module.current_amount() < 0.2) && !source_is_unloader
    }
    /// Invoked only after moveInPayload reaches the block center. The payload's
    /// actual subclass handles items; liquid loading writes its module directly
    /// after acceptLiquid, exactly like PayloadLoaderBuild.
    pub fn load_contents(
        &self,
        world: &mut World,
        building: &mut Building,
        state: &mut PayloadLoaderState,
        delta: f32,
        item_context: ItemContext<'_>,
    ) -> Result<(), PayloadRuntimeError> {
        let Payload::Build(payload) = state.base.payload.as_mut().unwrap() else {
            unreachable!("loader accepts building payloads only")
        };
        let block_id = payload.build.block;
        if world.block(block_id).has_items && building.items.as_ref().unwrap().total() > 0 {
            let mut accepted_any = true;
            if building.efficiency > 0.01
                && building.timer(
                    self.timer_load,
                    self.load_time / building.efficiency,
                    world.time,
                )
            {
                accepted_any = false;
                for _ in 0..self.items_loaded {
                    if building.items.as_ref().unwrap().total() == 0 {
                        break;
                    }
                    for index in 0..building.items.as_ref().unwrap().length() {
                        let item = index as ContentId;
                        if building.items.as_ref().unwrap().get(item) > 0 {
                            if payload.accept_item(world, item, item_context)? {
                                payload.handle_item(world, item, item_context)?;
                                building.items.as_mut().unwrap().remove(item, 1);
                                accepted_any = true;
                                break;
                            } else if world.block(block_id).separate_item_capacity
                                || world.block(block_id).consumes_item(item)
                            {
                                state.exporting = true;
                                break;
                            }
                        }
                    }
                }
            }
            if !accepted_any {
                state.exporting = true;
            }
        }
        if world.block(block_id).has_liquids
            && building.liquids.as_ref().unwrap().current_amount() >= 0.001
        {
            let liquid = building.liquids.as_ref().unwrap().current();
            let total = building.liquids.as_ref().unwrap().current_amount();
            let flow = (self.liquids_loaded * building.edelta(delta))
                .min(
                    world.block(block_id).liquid_capacity
                        - payload.build.liquids.as_ref().unwrap().get(liquid),
                )
                .min(total);
            if payload.accept_liquid(world, liquid)? {
                if world.block(block_id).subclass.as_deref() != Some("LiquidVoid") {
                    payload.build.liquids.as_mut().unwrap().add(liquid, flow);
                }
                building.liquids.as_mut().unwrap().remove(liquid, flow);
            } else {
                state.exporting = true;
            }
        }
        if let Some(consumer) = world
            .block(block_id)
            .cons_power
            .as_ref()
            .filter(|power| power.buffered)
        {
            let power_input = building.power.as_ref().unwrap().status
                * (self.base_power_use + self.max_power_consumption);
            let available_input = (power_input - self.base_power_use).max(0.0);
            let status = &mut payload.build.power.as_mut().unwrap().status;
            *status += available_input / consumer.capacity * building.edelta(delta);
            if *status >= 1.0 {
                state.exporting = true;
                *status = status.clamp(0.0, 1.0);
            }
        }
        Ok(())
    }
}
#[derive(Default)]
pub struct PayloadLoaderState {
    pub base: PayloadBlockState,
    pub exporting: bool,
}
impl PayloadLoaderState {
    pub fn handle_payload(
        &mut self,
        building: &Building,
        block: &PayloadLoader,
        source_position: (f32, f32),
        payload: Payload,
    ) {
        self.base
            .handle_payload(building, &block.payload, source_position, payload);
        self.exporting = false;
    }
    pub fn has_battery(&self, blocks: &[Block]) -> bool {
        match &self.base.payload {
            Some(Payload::Build(payload)) => blocks[payload.build.block as usize]
                .cons_power
                .as_ref()
                .is_some_and(|power| power.buffered),
            _ => false,
        }
    }
    pub fn should_consume(&self) -> bool {
        self.base.payload.is_some()
    }
    pub fn fraction(&self, blocks: &[Block]) -> f32 {
        let Some(Payload::Build(payload)) = &self.base.payload else {
            return 0.0;
        };
        let block = &blocks[payload.build.block as usize];
        if let Some(items) = &payload.build.items {
            items.total() as f32 / block.item_capacity as f32
        } else if let Some(liquids) = &payload.build.liquids {
            liquids.current_amount() / block.liquid_capacity
        } else if self.has_battery(blocks) {
            payload.build.power.as_ref().unwrap().status
        } else {
            0.0
        }
    }
    pub fn should_export(&self, building: &Building, blocks: &[Block]) -> bool {
        let Some(Payload::Build(payload)) = &self.base.payload else {
            return false;
        };
        let block = &blocks[payload.build.block as usize];
        self.exporting
            || (block.has_liquids
                && building.liquids.as_ref().unwrap().current_amount() >= 0.1
                && payload.build.liquids.as_ref().unwrap().current_amount()
                    >= block.liquid_capacity - 0.001)
            || (block.has_items
                && building.items.as_ref().unwrap().total() > 0
                && block.separate_item_capacity
                && (0..building.items.as_ref().unwrap().length()).any(|item| {
                    payload.build.items.as_ref().unwrap().get(item as ContentId)
                        >= block.item_capacity
                        && building.items.as_ref().unwrap().get(item as ContentId) > 0
                }))
            || (self.has_battery(blocks)
                && payload.build.power.as_ref().unwrap().status >= 0.999999999)
    }
}
