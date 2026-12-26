// Source: core/src/mindustry/world/blocks/payloads/PayloadUnloader.java
use super::payload_loader::{PayloadLoader, PayloadLoaderState};
use super::{Payload, PayloadBlock};
use crate::{
    core::World,
    world::{
        blocks::{distribution::ItemWorld, liquid::LiquidWorld},
        Block, Building,
    },
    ContentId, EntityId,
};

#[derive(Clone, Debug)]
pub struct PayloadUnloader {
    pub loader: PayloadLoader,
    pub offload_speed: i32,
    pub max_power_unload: f32,
}
impl PayloadUnloader {
    pub fn new(payload: PayloadBlock) -> Self {
        let mut loader = PayloadLoader::new(payload);
        let block = &mut loader.payload.block;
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
        state: &mut PayloadUnloaderState,
        blocks: &[Block],
        time: f32,
        delta: f32,
    ) {
        let full = |building: &Building| {
            building.items.as_ref().unwrap().total() >= self.loader.payload.block.item_capacity
        };
        let Payload::Build(payload) = state.loader.base.payload.as_mut().unwrap() else {
            unreachable!("unloader accepts building payloads only")
        };
        let block = &blocks[payload.build.block as usize];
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
            let remaining = self.loader.payload.block.liquid_capacity
                - building.liquids.as_ref().unwrap().current_amount();
            let flow = (self.loader.liquids_loaded * building.edelta(delta))
                .min(remaining)
                .min(payload.build.liquids.as_ref().unwrap().current_amount());
            building.liquids.as_mut().unwrap().add(liquid, flow);
            payload.build.liquids.as_mut().unwrap().remove(liquid, flow);
        }
        if let Some(power) = block.cons_power.as_ref().filter(|power| power.buffered) {
            let status = &mut payload.build.power.as_mut().unwrap().status;
            let total = *status * power.capacity;
            let unloaded = (self.max_power_unload * building.edelta(delta)).min(total);
            state.last_output_power = unloaded;
            *status -= unloaded / power.capacity;
        }
    }
    pub fn dump_contents(&self, world: &mut World, id: EntityId, delta: f32) {
        let base = &world.buildings[&id];
        let position = base.tile;
        let liquid = base.liquids.as_ref().unwrap().current();
        LiquidWorld::dump_liquid(world, position, liquid);
        for _ in 0..self.offload_speed {
            let building = world.buildings.get_mut(&id).unwrap();
            building.dump_accum += building.delta(delta);
            while world.buildings[&id].dump_accum >= 1.0 {
                dump_item(world, id);
                world.buildings.get_mut(&id).unwrap().dump_accum -= 1.0;
            }
        }
    }
}
#[derive(Default)]
pub struct PayloadUnloaderState {
    pub loader: PayloadLoaderState,
    pub last_output_power: f32,
}
impl PayloadUnloaderState {
    pub fn full(&self, building: &Building, block: &PayloadUnloader) -> bool {
        building.items.as_ref().unwrap().total() >= block.loader.payload.block.item_capacity
    }
    pub fn should_export(&self, blocks: &[Block]) -> bool {
        let Some(Payload::Build(payload)) = &self.loader.base.payload else {
            return false;
        };
        let block = &blocks[payload.build.block as usize];
        (!block.has_items || payload.build.items.as_ref().unwrap().total() == 0)
            && (!block.has_liquids
                || payload.build.liquids.as_ref().unwrap().current_amount() <= 0.011)
            && (!self.loader.has_battery(blocks)
                || payload.build.power.as_ref().unwrap().status <= 0.0000001)
    }
}
fn dump_item(world: &mut World, id: EntityId) -> bool {
    let building = &world.buildings[&id];
    if building.items.as_ref().unwrap().total() == 0 || building.proximity.is_empty() {
        return false;
    }
    let position = building.tile;
    let proximity = building.proximity.clone();
    let dump = building.cdump as usize;
    for index in 0..proximity.len() {
        let other = proximity[(index + dump) % proximity.len()];
        for item in 0..world.item_count {
            let item = item as ContentId;
            if world.buildings[&id].items.as_ref().unwrap().get(item) > 0
                && ItemWorld::accept_item(world, other, position, item)
            {
                ItemWorld::handle_item(world, other, position, item);
                let building = world.buildings.get_mut(&id).unwrap();
                building.items.as_mut().unwrap().remove(item, 1);
                if !building.proximity.is_empty() {
                    building.cdump = (building.cdump + 1) % building.proximity.len() as i32;
                }
                return true;
            }
        }
        let building = world.buildings.get_mut(&id).unwrap();
        if !building.proximity.is_empty() {
            building.cdump = (building.cdump + 1) % building.proximity.len() as i32;
        }
    }
    false
}
