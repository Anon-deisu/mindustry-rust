// Source: core/src/mindustry/world/blocks/payloads/PayloadUnloader.java
use super::payload_loader::{PayloadLoader, PayloadLoaderState};
use super::{Payload, PayloadDefinition};
use crate::{
    ContentId,
    arc::math::Mathf,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        Block, BlockStore, Building, BuildingRef, Definition,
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
        &self,
        building: &mut Building,
        base: &Block,
        state: &mut PayloadUnloaderState,
        blocks: &BlockStore,
        time: f32,
        delta: f32,
    ) {
        let full =
            |building: &Building| building.items.as_ref().unwrap().total() >= base.item_capacity;
        let Payload::Build(payload) = state.loader.base.payload.as_mut().unwrap() else {
            unreachable!("unloader accepts building payloads only")
        };
        let block = blocks.resolve(&payload.build.block);
        if block.has_items
            && !full(building)
            && building.efficiency > 0.01
            && building.timer(
                self.loader.timer_load,
                self.loader.load_time / building.efficiency,
                time,
            )
        {
            for _ in 0..self.loader.items_loaded {
                if full(building) {
                    break;
                }
                for index in 0..building.items.as_ref().unwrap().length() {
                    let item = index as ContentId;
                    if payload.build.items.as_ref().unwrap().get(item) > 0 {
                        payload.build.items.as_mut().unwrap().remove(item, 1);
                        building.items.as_mut().unwrap().add(item, 1);
                        break;
                    }
                }
            }
        }
        if block.has_liquids
            && payload.build.liquids.as_ref().unwrap().current_amount() >= 0.01
            && (building.liquids.as_ref().unwrap().current()
                == payload.build.liquids.as_ref().unwrap().current()
                || building.liquids.as_ref().unwrap().current_amount() <= 0.2)
        {
            let liquid = payload.build.liquids.as_ref().unwrap().current();
            let remaining =
                base.liquid_capacity - building.liquids.as_ref().unwrap().current_amount();
            let flow = Mathf::min(
                Mathf::min(self.loader.liquids_loaded * building.edelta(delta), remaining),
                payload.build.liquids.as_ref().unwrap().current_amount(),
            );
            building.liquids.as_mut().unwrap().add(liquid, flow);
            payload.build.liquids.as_mut().unwrap().remove(liquid, flow);
        }
        if let Some(power) = block
            .cons_power
            .as_ref()
            .filter(|power| power.power().buffered)
        {
            let status = &mut payload.build.power.as_mut().unwrap().status;
            let total = *status * power.power().capacity;
            let unloaded = Mathf::min(self.max_power_unload * building.edelta(delta), total);
            state.last_output_power = unloaded;
            *status -= unloaded / power.power().capacity;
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
            .current();
        dump_liquid_ref(
            world,
            combat,
            access,
            frame,
            receiver,
            liquid,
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
    pub fn should_export(&self, blocks: &BlockStore) -> bool {
        let Some(Payload::Build(payload)) = &self.loader.base.payload else {
            return false;
        };
        let block = blocks.resolve(&payload.build.block);
        (!block.has_items || payload.build.items.as_ref().unwrap().total() == 0)
            && (!block.has_liquids
                || payload.build.liquids.as_ref().unwrap().current_amount() <= 0.011)
            && (!self.loader.has_battery(blocks)
                || payload.build.power.as_ref().unwrap().status <= 0.0000001)
    }
}
