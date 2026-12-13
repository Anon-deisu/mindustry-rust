// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
use super::{Payload, PayloadRef, PayloadBlock, PayloadBlockState, PayloadDefinition, PayloadState};
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitWorld},
    ctype::ContentRef,
    world::{
        Block, Building, BuildingRef, Definition,
        consumers::{ConsumePower, Consumer},
    },
};
use std::io;
use super::update::{payload_state, with_payload_state};
use crate::world::blocks::{
    defense::block_unit_world::{resolve_building, resolve_building_mut},
    distribution::{
        runtime::LogisticsBlock,
        transfer_refs::{accept_item_ref, handle_item_ref},
    },
    liquid::transfer_refs::accept_liquid_ref,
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
    // loadPowerDynamic controls init only. A later field patch does not
    // replace the installed consumer or change its displayedPowerUsage.
    pub(crate) dynamic_power_active: bool,
    pub(crate) displayed_power_usage: f32,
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
            displayed_power_usage: 0.0,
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
            let power = ConsumePower::new(0.0, 0.0, false);
            block.add_consumer(Consumer::Power(power));
            self.dynamic_power_active = true;
            self.displayed_power_usage = self.base_power_use;
        }
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
    pub fn power_usage(&self, state: &PayloadLoaderState, has_battery: bool) -> f32 {
        if state.should_consume() {
            if has_battery && !state.exporting {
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
        payload: &PayloadRef,
        world: &World,
        units: &UnitWorld,
        detached: Option<&Unit>,
    ) -> bool {
        if !state.base.accept_payload() || !payload.fits_with_detached(self.max_block_size as f32, world, units, detached, None) {
            return false;
        }
        let Some(reference) = build_reference(payload) else { return false; };
        let building = world.resolve_building_ref_with_detached(units, &reference, &[], detached.as_slice(), &[]);
        let block = world.resolve_block(&building.block);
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
        liquid: &ContentRef,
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
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
        mut detached: Option<&mut Unit>,
    ) -> io::Result<()> {
        let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
        if world.resolve_block(&resolve_building(world, access, &payload, detached.as_deref(), None).block).has_items
            && resolve_building(world, access, receiver, detached.as_deref(), None).items.as_ref().unwrap().total() > 0
        {
            let mut accepted_any = true;
            let efficiency = resolve_building(world, access, receiver, detached.as_deref(), None).efficiency;
            let time = world.time;
            if efficiency > 0.01 && resolve_building_mut(world, access, receiver, detached.as_deref_mut(), None).timer(
                loader_config(definition).timer_load,
                loader_config(definition).load_time / efficiency,
                time,
            ) {
                accepted_any = false;
                let mut index = 0;
                while index < loader_config(definition).items_loaded {
                    if resolve_building(world, access, receiver, detached.as_deref(), None).items.as_ref().unwrap().total() == 0 {
                        break;
                    }
                    let mut item_index = 0;
                    while item_index < resolve_building(world, access, receiver, detached.as_deref(), None).items.as_ref().unwrap().length() {
                        let item = world.items.current_ref(item_index as ContentId);
                        if resolve_building(world, access, receiver, detached.as_deref(), None).items.as_ref().unwrap().get(&item) > 0 {
                            let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
                            if accept_item_ref(world, access, frame, &payload, &payload, &item, detached.as_deref(), None) {
                                let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
                                handle_item_ref(world, combat, access, frame, &payload, &payload, &item, detached.as_deref_mut(), None)?;
                                resolve_building_mut(world, access, receiver, detached.as_deref_mut(), None).items.as_mut().unwrap().remove(&item, 1);
                                accepted_any = true;
                                break;
                            } else {
                                let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
                                let block = world.resolve_block(&resolve_building(world, access, &payload, detached.as_deref(), None).block);
                                if block.separate_item_capacity || block.consumes_item(&item) {
                                    set_exporting(world, access.world, receiver, detached.as_deref_mut());
                                    break;
                                }
                            }
                        }
                        item_index += 1;
                    }
                    index += 1;
                }
            }
            if !accepted_any {
                set_exporting(world, access.world, receiver, detached.as_deref_mut());
            }
        }
        let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
        if world.resolve_block(&resolve_building(world, access, &payload, detached.as_deref(), None).block).has_liquids
            && resolve_building(world, access, receiver, detached.as_deref(), None).liquids.as_ref().unwrap().current_amount() >= 0.001
        {
            let building = resolve_building(world, access, receiver, detached.as_deref(), None);
            let liquid = building.liquids.as_ref().unwrap().current().clone();
            let total = building.liquids.as_ref().unwrap().current_amount();
            let carried = resolve_building(world, access, &payload, detached.as_deref(), None);
            let flow = (loader_config(definition).liquids_loaded * building.edelta(delta))
                .min(world.resolve_block(&carried.block).liquid_capacity - carried.liquids.as_ref().unwrap().get(&liquid))
                .min(total);
            if accept_liquid_ref(world, access, &payload, &payload, &liquid, detached.as_deref_mut(), None) {
                let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
                let block = &resolve_building(world, access, &payload, detached.as_deref(), None).block;
                if !matches!(world.logistics.definition(block).as_deref(), Some(LogisticsBlock::LiquidVoid(_))) {
                    resolve_building_mut(world, access, &payload, detached.as_deref_mut(), None).liquids.as_mut().unwrap().add(&liquid, flow);
                }
                resolve_building_mut(world, access, receiver, detached.as_deref_mut(), None).liquids.as_mut().unwrap().remove(&liquid, flow);
            } else {
                set_exporting(world, access.world, receiver, detached.as_deref_mut());
            }
        }
        let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
        let capacity = world.resolve_block(&resolve_building(world, access, &payload, detached.as_deref(), None).block)
            .cons_power.as_ref().filter(|power| power.power().buffered).map(|power| power.power().capacity);
        if let Some(capacity) = capacity {
            let building = resolve_building(world, access, receiver, detached.as_deref(), None);
            let power_input = building.power.as_ref().unwrap().status
                * (loader_config(definition).base_power_use + loader_config(definition).max_power_consumption);
            let available_input = (power_input - loader_config(definition).base_power_use).max(0.0);
            let amount = available_input / capacity * building.edelta(delta);
            let status = &mut resolve_building_mut(world, access, &payload, detached.as_deref_mut(), None).power.as_mut().unwrap().status;
            *status += amount;
            if *status >= 1.0 {
                set_exporting(world, access.world, receiver, detached.as_deref_mut());
                let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
                let status = &mut resolve_building_mut(world, access, &payload, detached.as_deref_mut(), None).power.as_mut().unwrap().status;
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
    pub fn handle_payload_fields(
        &mut self,
        building: &Building,
        base: &Block,
        block: &PayloadLoader,
        source_position: (f32, f32),
        payload: PayloadRef,
        payload_position: (f32, f32),
        payload_rotation: f32,
        unit_hit_size: Option<f32>,
    ) {
        self.base.handle_payload_fields(
            building, base, &block.payload, source_position, payload,
            payload_position, payload_rotation, unit_hit_size,
        );
    }
    pub fn has_battery(&self, world: &World, units: &UnitWorld, detached: Option<&Unit>) -> bool {
        self.base.payload.as_ref().and_then(build_reference).is_some_and(|reference| {
            let building = world.resolve_building_ref_with_detached(units, &reference, &[], detached.as_slice(), &[]);
            world.resolve_block(&building.block).cons_power.as_ref().is_some_and(|power| power.power().buffered)
        })
    }
    pub fn should_consume(&self) -> bool {
        self.base.payload.is_some()
    }
    pub fn fraction(&self, world: &World, units: &UnitWorld, detached: Option<&Unit>) -> f32 {
        let Some(reference) = self.base.payload.as_ref().and_then(build_reference) else { return 0.0; };
        let building = world.resolve_building_ref_with_detached(units, &reference, &[], detached.as_slice(), &[]);
        let block = world.resolve_block(&building.block);
        if let Some(items) = &building.items {
            items.total() as f32 / block.item_capacity as f32
        } else if let Some(liquids) = &building.liquids {
            liquids.current_amount() / block.liquid_capacity
        } else if self.has_battery(world, units, detached) {
            building.power.as_ref().unwrap().status
        } else { 0.0 }
    }
    pub fn should_export(&self, building: &Building, world: &World, units: &UnitWorld, detached: Option<&Unit>) -> bool {
        let Some(reference) = self.base.payload.as_ref().and_then(build_reference) else { return false; };
        let payload = world.resolve_building_ref_with_detached(units, &reference, &[building], detached.as_slice(), &[]);
        let block = world.resolve_block(&payload.block);
        self.exporting
            || (block.has_liquids
                && building.liquids.as_ref().unwrap().current_amount() >= 0.1
                && payload.liquids.as_ref().unwrap().current_amount() >= block.liquid_capacity - 0.001)
            || (block.has_items
                && building.items.as_ref().unwrap().total() > 0
                && block.separate_item_capacity
                && (0..building.items.as_ref().unwrap().length()).any(|item| {
                    payload.items.as_ref().unwrap().get_id(item as ContentId) >= block.item_capacity
                        && building.items.as_ref().unwrap().get_id(item as ContentId) > 0
                }))
            || (self.has_battery(world, units, detached)
                && payload.power.as_ref().unwrap().status >= 0.999999999)
    }
}

pub(super) fn build_reference(payload: &PayloadRef) -> Option<BuildingRef> {
    match &*payload.borrow() {
        Payload::Build(payload) => Some(payload.build.clone()),
        Payload::Unit(_) => None,
    }
}

pub(super) fn current_build_reference(
    world: &World,
    units: &UnitWorld,
    receiver: &BuildingRef,
    detached: Option<&Unit>,
) -> BuildingRef {
    build_reference(payload_state(world, units, receiver, detached).payload().unwrap()).unwrap()
}

fn set_exporting(world: &mut World, units: &mut UnitWorld, receiver: &BuildingRef, detached: Option<&mut Unit>) {
    with_payload_state(world, units, receiver, detached, |_, state| {
        let PayloadState::Loader(state) = state else { unreachable!("loader operation uses its original state") };
        state.exporting = true;
    });
}
