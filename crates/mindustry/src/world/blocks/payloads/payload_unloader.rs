// Source: core/src/mindustry/world/blocks/payloads/PayloadUnloader.java
use super::payload_loader::{PayloadLoader, PayloadLoaderState};
use super::{PayloadDefinition, PayloadState};
use super::payload_loader::{build_reference, current_build_reference};
use super::update::with_payload_state;
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitWorld},
    world::{
        Block, Building, BuildingRef, Definition,
        blocks::{
            defense::block_unit_world::resolve_building,
            distribution::transfer_refs::dump_accumulate_ref,
            liquid::transfer_refs::dump_liquid_ref,
        },
    },
};
use std::io;

#[derive(Clone, Debug)]
pub struct PayloadUnloader {
    pub loader: PayloadLoader,
    pub offload_speed: i32,
    pub max_power_unload: f32,
}
impl PayloadUnloader {
    pub fn new(block: &mut Block) -> Self {
        let mut loader = PayloadLoader::new(block);
        block.outputs_power = true;
        block.consumes_power = true;
        block.outputs_liquid = true;
        loader.load_power_dynamic = false;
        block.can_overdrive = false;
        Self {
            loader,
            offload_speed: 4,
            max_power_unload: 80.0,
        }
    }
    pub fn outputs_items(&self) -> bool {
        true
    }
    pub fn rotated_output(&self, _x: i32, _y: i32) -> bool {
        false
    }
    pub fn accept_item(&self) -> bool {
        false
    }
    pub fn accept_liquid(&self) -> bool {
        false
    }
    /// Called after the carried building update and moveInPayload. Raw module
    /// removal is the source behavior; no acceptItem/handleItem call is made.
    pub fn unload_contents(
        definition: &Definition<PayloadDefinition>,
        world: &mut World,
        units: &mut UnitWorld,
        receiver: &BuildingRef,
        delta: f32,
        mut detached: Option<&mut Unit>,
    ) {
        let mut access = UnitCombatAccess::new(units);
        let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
        let building = resolve_building(world, &access, receiver, detached.as_deref(), None);
        let full = building.items.as_ref().unwrap().total() >= world.resolve_block(&building.block).item_capacity;
        let efficiency = building.efficiency;
        let has_items = world.resolve_block(&resolve_building(world, &access, &payload, detached.as_deref(), None).block).has_items;
        let time = world.time;
        if has_items && !full && efficiency > 0.01
            && crate::world::blocks::defense::block_unit_world::resolve_building_mut(world, &mut access, receiver, detached.as_deref_mut(), None).timer(
                unloader_config(definition).loader.timer_load,
                unloader_config(definition).loader.load_time / efficiency,
                time,
            )
        {
            let mut index = 0;
            while index < unloader_config(definition).loader.items_loaded {
                let building = resolve_building(world, &access, receiver, detached.as_deref(), None);
                if building.items.as_ref().unwrap().total() >= world.resolve_block(&building.block).item_capacity { break; }
                let length = building.items.as_ref().unwrap().length();
                for index in 0..length {
                    let item = world.items.current_ref(index as ContentId);
                    let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
                    if resolve_building(world, &access, &payload, detached.as_deref(), None).items.as_ref().unwrap().get(&item) > 0 {
                        crate::world::blocks::defense::block_unit_world::resolve_building_mut(world, &mut access, &payload, detached.as_deref_mut(), None).items.as_mut().unwrap().remove(&item, 1);
                        crate::world::blocks::defense::block_unit_world::resolve_building_mut(world, &mut access, receiver, detached.as_deref_mut(), None).items.as_mut().unwrap().add(&item, 1);
                        break;
                    }
                }
                index += 1;
            }
        }
        let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
        let carried = resolve_building(world, &access, &payload, detached.as_deref(), None);
        let building = resolve_building(world, &access, receiver, detached.as_deref(), None);
        if world.resolve_block(&carried.block).has_liquids
            && carried.liquids.as_ref().unwrap().current_amount() >= 0.01
            && (building.liquids.as_ref().unwrap().current() == carried.liquids.as_ref().unwrap().current()
                || building.liquids.as_ref().unwrap().current_amount() <= 0.2)
        {
            let liquid = carried.liquids.as_ref().unwrap().current().clone();
            let remaining = world.resolve_block(&building.block).liquid_capacity - building.liquids.as_ref().unwrap().current_amount();
            let flow = (unloader_config(definition).loader.liquids_loaded * building.edelta(delta))
                .min(remaining).min(carried.liquids.as_ref().unwrap().current_amount());
            crate::world::blocks::defense::block_unit_world::resolve_building_mut(world, &mut access, receiver, detached.as_deref_mut(), None).liquids.as_mut().unwrap().add(&liquid, flow);
            crate::world::blocks::defense::block_unit_world::resolve_building_mut(world, &mut access, &payload, detached.as_deref_mut(), None).liquids.as_mut().unwrap().remove(&liquid, flow);
        }
        let payload = current_build_reference(world, access.world, receiver, detached.as_deref());
        let carried = resolve_building(world, &access, &payload, detached.as_deref(), None);
        let capacity = world.resolve_block(&carried.block).cons_power.as_ref()
            .filter(|power| power.power().buffered).map(|power| power.power().capacity);
        if let Some(capacity) = capacity {
            let total = carried.power.as_ref().unwrap().status * capacity;
            let building = resolve_building(world, &access, receiver, detached.as_deref(), None);
            let unloaded = (unloader_config(definition).max_power_unload * building.edelta(delta)).min(total);
            with_payload_state(world, access.world, receiver, detached.as_deref_mut(), |_, state| {
                let PayloadState::Unloader(state) = state else { unreachable!("unloader operation uses its original state") };
                state.last_output_power = unloaded;
            });
            crate::world::blocks::defense::block_unit_world::resolve_building_mut(world, &mut access, &payload, detached.as_deref_mut(), None).power.as_mut().unwrap().status -= unloaded / capacity;
        }
    }
    /// Executes the original dump tail on the retained allocation, including
    /// live, carried and retired receivers. Transfer callbacks resolve that
    /// same reference again before continuing the source operation.
    pub fn dump_contents(
        definition: &Definition<PayloadDefinition>,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
        mut detached: Option<&mut Unit>,
    ) -> io::Result<()> {
        let liquid = resolve_building(world, access, receiver, detached.as_deref(), None)
            .liquids
            .as_ref()
            .unwrap()
            .current().clone();
        dump_liquid_ref(
            world,
            combat,
            access,
            frame,
            receiver,
            &liquid,
            2.0,
            -1,
            detached.as_deref_mut(),
            None,
        )?;
        let mut index = 0;
        while index < {
            let guard = definition.borrow();
            let PayloadDefinition::Unloader(config) = &*guard else {
                unreachable!("unloader operation uses its original definition")
            };
            config.offload_speed
        } {
            dump_accumulate_ref(
                world,
                combat,
                access,
                frame,
                receiver,
                None,
                delta,
                detached.as_deref_mut(),
                None,
            )?;
            index += 1;
        }
        Ok(())
    }
}
#[derive(Default)]
pub struct PayloadUnloaderState {
    pub loader: PayloadLoaderState,
    pub last_output_power: f32,
}
impl PayloadUnloaderState {
    pub fn full(&self, building: &Building, base: &Block) -> bool {
        building.items.as_ref().unwrap().total() >= base.item_capacity
    }
    pub fn should_export(&self, world: &World, units: &UnitWorld, detached: Option<&Unit>) -> bool {
        let Some(reference) = self.loader.base.payload.as_ref().and_then(build_reference) else { return false; };
        let payload = world.resolve_building_ref_with_detached(units, &reference, &[], detached.as_slice(), &[]);
        let block = world.resolve_block(&payload.block);
        (!block.has_items || payload.items.as_ref().unwrap().total() == 0)
            && (!block.has_liquids || payload.liquids.as_ref().unwrap().current_amount() <= 0.011)
            && (!self.loader.has_battery(world, units, detached) || payload.power.as_ref().unwrap().status <= 0.0000001)
    }
}

fn unloader_config(definition: &Definition<PayloadDefinition>) -> std::cell::Ref<'_, PayloadUnloader> {
    std::cell::Ref::map(definition.borrow(), |definition| {
        let PayloadDefinition::Unloader(config) = definition else { unreachable!("unloader operation uses its original definition") };
        config
    })
}
