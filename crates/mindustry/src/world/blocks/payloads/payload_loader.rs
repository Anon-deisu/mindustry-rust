// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
use super::{Payload, PayloadBlock, PayloadBlockState, PayloadDefinition, PayloadRuntimeError};
use crate::{
    ContentId,
    core::World,
    world::{
        Block, BlockStore, Building, Definition, ItemContext,
        consumers::{ConsumePowerDynamic, Consumer},
    },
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
    /// Whether `init` actually installed the ConsumePowerDynamic consumer.
    ///
    /// `loadPowerDynamic` is an init-time switch in Java.  Keeping the
    /// installed consumer state separate prevents a later field mutation (or
    /// a consumer removal patch) from silently changing requested power.
    pub dynamic_power_active: bool,
}
impl PayloadLoader {
    pub fn new(block: &mut Block) -> Self {
        let payload = PayloadBlock::new(block);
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
            dynamic_power_active: false,
        }
    }
    /// Dynamic requestedPower is dispatched through power_usage; inherited
    /// usage/capacity remain zero, as in ConsumePowerDynamic.
    pub fn init(&mut self, block: &mut Block) {
        if self.load_power_dynamic {
            self.base_power_use = block
                .cons_power
                .as_ref()
                .map_or(0.0, |consumer| consumer.power().usage);
            block.add_consumer(Consumer::PowerDynamic(ConsumePowerDynamic::new(
                self.base_power_use,
            )));
            self.dynamic_power_active = true;
        }
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
    pub fn power_usage(&self, state: &PayloadLoaderState, blocks: &BlockStore) -> f32 {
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
        blocks: &BlockStore,
    ) -> bool {
        if !state.base.accept_payload() || !payload.fits(self.max_block_size as f32, blocks) {
            return false;
        }
        let Payload::Build(build) = payload else {
            return false;
        };
        let block = blocks.resolve(&build.build.block);
        (block.has_items
            && block.unloadable
            && block.item_capacity >= 10
            && block.size <= self.max_block_size)
            || (block.has_liquids && block.liquid_capacity >= 10.0)
            || block
                .cons_power
                .as_ref()
                .is_some_and(|power| power.power().buffered)
    }
    pub fn accept_item(&self, base: &Block, building: &Building, source_is_unloader: bool) -> bool {
        building.items.as_ref().unwrap().total() < base.item_capacity && !source_is_unloader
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
        definition: &Definition<PayloadDefinition>,
        world: &mut World,
        building: &mut Building,
        state: &mut PayloadLoaderState,
        delta: f32,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<(), PayloadRuntimeError> {
        let Payload::Build(payload) = state.base.payload.as_mut().unwrap() else {
            unreachable!("loader accepts building payloads only")
        };
        let block_ref = payload.build.block.clone();
        if world.resolve_block(&block_ref).has_items && building.items.as_ref().unwrap().total() > 0
        {
            let mut accepted_any = true;
            if building.efficiency > 0.01
                && building.timer(
                    loader_config(definition).timer_load,
                    loader_config(definition).load_time / building.efficiency,
                    world.time,
                )
            {
                accepted_any = false;
                let mut index = 0;
                while index < loader_config(definition).items_loaded {
                    if building.items.as_ref().unwrap().total() == 0 {
                        break;
                    }
                    for index in 0..building.items.as_ref().unwrap().length() {
                        let item = index as ContentId;
                        if building.items.as_ref().unwrap().get(item) > 0 {
                            if payload.accept_item(
                                world,
                                item,
                                ItemContext {
                                    rules: &frame.state.rules,
                                },
                            )? {
                                payload.handle_item(world, item, frame)?;
                                building.items.as_mut().unwrap().remove(item, 1);
                                accepted_any = true;
                                break;
                            } else if world.resolve_block(&block_ref).separate_item_capacity
                                || world.resolve_block(&block_ref).consumes_item(item)
                            {
                                state.exporting = true;
                                break;
                            }
                        }
                    }
                    index += 1;
                }
            }
            if !accepted_any {
                state.exporting = true;
            }
        }
        if world.resolve_block(&block_ref).has_liquids
            && building.liquids.as_ref().unwrap().current_amount() >= 0.001
        {
            let liquid = building.liquids.as_ref().unwrap().current();
            let total = building.liquids.as_ref().unwrap().current_amount();
            let flow = (loader_config(definition).liquids_loaded * building.edelta(delta))
                .min(
                    world.resolve_block(&block_ref).liquid_capacity
                        - payload.build.liquids.as_ref().unwrap().get(liquid),
                )
                .min(total);
            if payload.accept_liquid(world, liquid)? {
                if world.resolve_block(&block_ref).subclass.as_deref() != Some("LiquidVoid") {
                    payload.build.liquids.as_mut().unwrap().add(liquid, flow);
                }
                building.liquids.as_mut().unwrap().remove(liquid, flow);
            } else {
                state.exporting = true;
            }
        }
        if let Some(consumer) = world
            .resolve_block(&block_ref)
            .cons_power
            .as_ref()
            .filter(|power| power.power().buffered)
        {
            let power_input = building.power.as_ref().unwrap().status
                * (loader_config(definition).base_power_use
                    + loader_config(definition).max_power_consumption);
            let available_input = (power_input - loader_config(definition).base_power_use).max(0.0);
            let status = &mut payload.build.power.as_mut().unwrap().status;
            *status += available_input / consumer.power().capacity * building.edelta(delta);
            if *status >= 1.0 {
                state.exporting = true;
                *status = status.clamp(0.0, 1.0);
            }
        }
        Ok(())
    }
}
fn loader_config(definition: &Definition<PayloadDefinition>) -> std::cell::Ref<'_, PayloadLoader> {
    std::cell::Ref::map(definition.borrow(), |definition| {
        let PayloadDefinition::Loader(config) = definition else {
            unreachable!("loader operation uses its original definition")
        };
        config
    })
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
        base: &Block,
        block: &PayloadLoader,
        source_position: (f32, f32),
        payload: Payload,
    ) {
        self.base
            .handle_payload(building, base, &block.payload, source_position, payload);
        self.exporting = false;
    }
    pub fn has_battery(&self, blocks: &BlockStore) -> bool {
        match &self.base.payload {
            Some(Payload::Build(payload)) => blocks
                .resolve(&payload.build.block)
                .cons_power
                .as_ref()
                .is_some_and(|power| power.power().buffered),
            _ => false,
        }
    }
    pub fn should_consume(&self) -> bool {
        self.base.payload.is_some()
    }
    pub fn fraction(&self, blocks: &BlockStore) -> f32 {
        let Some(Payload::Build(payload)) = &self.base.payload else {
            return 0.0;
        };
        let block = blocks.resolve(&payload.build.block);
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
    pub fn should_export(&self, building: &Building, blocks: &BlockStore) -> bool {
        let Some(Payload::Build(payload)) = &self.base.payload else {
            return false;
        };
        let block = blocks.resolve(&payload.build.block);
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
