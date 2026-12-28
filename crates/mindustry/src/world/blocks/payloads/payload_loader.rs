// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
use super::{
    Payload, PayloadBlock, PayloadBlockState, PayloadDefinition, PayloadRuntimeError, PayloadState,
    update::{payload_state, resolve_payload_build, with_payload_state, with_payload_state_base},
};
use crate::{
    ContentId,
    arc::math::Mathf,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitWorld},
    world::{
        Block, BlockStore, Building, BuildingRef, Definition,
        blocks::{
            distribution::{
                runtime::LogisticsBlock,
                transfer_refs::{accept_item_ref, handle_item_ref},
            },
            liquid::transfer_refs::accept_liquid_ref,
        },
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
    /// Keep the loader and its payload in their original slots through each
    /// handleItem call: listeners may inspect or change either building.
    pub fn load_contents(
        definition: &Definition<PayloadDefinition>,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
        mut detached: Option<&mut Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let time = world.time;
        let arrived = with_payload_state_base(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |base, building, state| {
                loader_mut(state).base.move_in_payload(
                    building,
                    base,
                    &loader_config(definition).payload,
                    delta,
                    true,
                )
            },
        );
        if !arrived {
            return Ok(());
        }

        let payload = carried_build(payload_state(world, units, receiver, detached.as_deref()));
        let load_items = world.resolve_block(&payload.block).has_items
            && with_payload_state(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |building, _| {
                    let config = loader_config(definition);
                    building.items.as_ref().unwrap().total() > 0
                        && building.efficiency > 0.01
                        && building.timer(
                            config.timer_load,
                            config.load_time / building.efficiency,
                            time,
                        )
                },
            );
        let mut access = UnitCombatAccess::new(units);
        if load_items {
            let mut accepted_any = false;
            let mut index = 0;
            while index < loader_config(definition).items_loaded {
                let building =
                    resolve_payload_build(world, access.world, receiver, detached.as_deref());
                let items = building.items.as_ref().unwrap();
                if items.total() == 0 {
                    break;
                }
                let payload = carried_build(payload_state(
                    world,
                    access.world,
                    receiver,
                    detached.as_deref(),
                ));
                let target = payload.object_ref();
                for item in 0..items.length() {
                    let item = item as ContentId;
                    if items.get(item) <= 0 {
                        continue;
                    }
                    if accept_item_ref(
                        world,
                        &access,
                        frame,
                        &target,
                        &target,
                        item,
                        detached.as_deref(),
                        None,
                    ) {
                        handle_item_ref(
                            world,
                            combat,
                            &mut access,
                            frame,
                            &target,
                            &target,
                            item,
                            detached.as_deref_mut(),
                            None,
                        )
                        .map_err(|error| PayloadRuntimeError::Event {
                            block: definition.content_ref().id(),
                            error: error.to_string(),
                        })?;
                        with_payload_state(
                            world,
                            access.world,
                            receiver,
                            detached.as_deref_mut(),
                            |building, _| building.items.as_mut().unwrap().remove(item, 1),
                        );
                        accepted_any = true;
                        break;
                    }
                    let block = world.resolve_block(&payload.block);
                    if block.separate_item_capacity || block.consumes_item(item) {
                        with_payload_state(
                            world,
                            access.world,
                            receiver,
                            detached.as_deref_mut(),
                            |_, state| loader_mut(state).exporting = true,
                        );
                        break;
                    }
                }
                index += 1;
            }
            if !accepted_any {
                with_payload_state(
                    world,
                    access.world,
                    receiver,
                    detached.as_deref_mut(),
                    |_, state| loader_mut(state).exporting = true,
                );
            }
        }

        // Liquid transfer calls acceptLiquid but writes the module directly,
        // never handleLiquid (in particular, never the turretCool trigger).
        let building = resolve_payload_build(world, access.world, receiver, detached.as_deref());
        let payload = carried_build(payload_state(
            world,
            access.world,
            receiver,
            detached.as_deref(),
        ));
        let block = world.resolve_block(&payload.block);
        let battery_capacity = block.cons_power.as_ref().and_then(|consumer| {
            let power = consumer.power();
            power.buffered.then_some(power.capacity)
        });
        let liquid_input = if block.has_liquids
            && building.liquids.as_ref().unwrap().current_amount() >= 0.001
        {
            let liquids = building.liquids.as_ref().unwrap();
            let target = payload.object_ref();
            let liquid = liquids.current();
            let flow = Mathf::min(
                Mathf::min(
                    loader_config(definition).liquids_loaded * building.edelta(delta),
                    block.liquid_capacity - payload.liquids.as_ref().unwrap().get(liquid),
                ),
                liquids.current_amount(),
            );
            let void = matches!(
                world.logistics.definition(&payload.block).as_deref(),
                Some(LogisticsBlock::LiquidVoid(_))
            );
            let accepted = accept_liquid_ref(
                world,
                &mut access,
                &target,
                &target,
                liquid,
                detached.as_deref_mut(),
                None,
            );
            Some((liquid, flow, void, accepted))
        } else {
            None
        };
        with_payload_state(world, access.world, receiver, detached, |building, state| {
            let loader = loader_mut(state);
            let Payload::Build(payload) = loader.base.payload.as_mut().unwrap() else {
                unreachable!()
            };
            if let Some((liquid, flow, void, accepted)) = liquid_input {
                if accepted {
                    if !void {
                        payload.build.liquids.as_mut().unwrap().add(liquid, flow);
                    }
                    building.liquids.as_mut().unwrap().remove(liquid, flow);
                } else {
                    loader.exporting = true;
                }
            }
            if let Some(capacity) = battery_capacity {
                let config = loader_config(definition);
                let power_input = building.power.as_ref().unwrap().status
                    * (config.base_power_use + config.max_power_consumption);
                let available = Mathf::max(power_input - config.base_power_use, 0.0);
                let status = &mut payload.build.power.as_mut().unwrap().status;
                *status += available / capacity * building.edelta(delta);
                if *status >= 1.0 {
                    loader.exporting = true;
                    *status = status.clamp(0.0, 1.0);
                }
            }
        });
        Ok(())
    }
}

fn loader_mut(state: &mut PayloadState) -> &mut PayloadLoaderState {
    let PayloadState::Loader(loader) = state else {
        unreachable!()
    };
    loader
}

fn carried_build(state: &PayloadState) -> &Building {
    let Payload::Build(payload) = state.payload().unwrap() else {
        unreachable!()
    };
    &payload.build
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
