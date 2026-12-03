// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
use super::{
    item_bridge::ItemBridge,
    runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState},
};
use crate::world::blocks::liquid::LiquidWorld;
use crate::{ContentId, TilePosition, core::World, world::Building};
impl LogisticsRuntime {
    pub fn should_consume(&self, building: &Building) -> bool {
        match self.definitions.get(&building.block) {
            Some(LogisticsBlock::LaunchPad(config)) => {
                let LogisticsState::LaunchPad(state) = &self.states[&building.tile] else {
                    unreachable!("LaunchPad owns LaunchPadBuild");
                };
                state.should_consume(config)
            }
            Some(LogisticsBlock::ItemBridge(_) | LogisticsBlock::LiquidBridge(_)) => {
                let (LogisticsState::ItemBridge(state) | LogisticsState::LiquidBridge(state)) =
                    &self.states[&building.tile]
                else {
                    unreachable!("ItemBridge definition owns ItemBridgeBuild");
                };
                state.had_valid_link && building.enabled
            }
            Some(LogisticsBlock::BufferedItemBridge(_)) => {
                let LogisticsState::BufferedItemBridge(state) = &self.states[&building.tile] else {
                    unreachable!("BufferedItemBridge definition owns BufferedItemBridgeBuild");
                };
                state.bridge.had_valid_link && building.enabled
            }
            _ => building.should_consume(),
        }
    }
}
impl World {
    pub fn configure_item_bridge(&mut self, position: TilePosition, link: TilePosition) -> bool {
        let Some(state) = ItemBridge::state_mut(self, position) else {
            return false;
        };
        state.link = link;
        true
    }
    pub fn configure_item_bridge_offset(
        &mut self,
        position: TilePosition,
        offset: [i32; 2],
    ) -> bool {
        let b = self.build_at(position).unwrap();
        let link = ((b.tile_x() + offset[0]) as i16 as i32) << 16
            | (b.tile_y() + offset[1]) as i16 as u16 as i32;
        self.configure_item_bridge(position, link)
    }
    pub fn item_bridge_offset(&self, position: TilePosition) -> Option<[i32; 2]> {
        let state = ItemBridge::state(self, position)?;
        let b = self.build_at(position).unwrap();
        Some([
            (state.link >> 16) as i16 as i32 - b.tile_x(),
            state.link as i16 as i32 - b.tile_y(),
        ])
    }
    pub fn dump_liquid_scaled(&mut self, position: TilePosition, liquid: ContentId, scaling: f32) {
        let b = self.build_at(position).unwrap();
        if b.liquids.as_ref().unwrap().get(liquid) <= 0.0001 {
            return;
        }
        let proximity = b.proximity.clone();
        let dump = b.cdump as usize;
        for i in 0..proximity.len() {
            let b = self.build_at_mut(position).unwrap();
            b.cdump = (b.cdump + 1) % proximity.len() as i32;
            let other = crate::world::blocks::liquid::LiquidWorldView::liquid_destination(
                self,
                proximity[(i + dump) % proximity.len()],
                position,
                liquid,
            );
            let next = self.build_at(other).unwrap();
            let block = self.block(next.block);
            if !block.has_liquids || next.liquids.is_none() {
                continue;
            }
            if let (Some(config), Some(state)) = (
                ItemBridge::definition(self, position),
                ItemBridge::state(self, position),
            ) {
                if !state.check_dump(config, self, position, other) {
                    continue;
                }
            }
            let next = self.build_at(other).unwrap();
            let fraction_other =
                next.liquids.as_ref().unwrap().get(liquid) / self.block(next.block).liquid_capacity;
            let b = self.build_at(position).unwrap();
            let capacity = self.block(b.block).liquid_capacity;
            let fraction = b.liquids.as_ref().unwrap().get(liquid) / capacity;
            if fraction_other < fraction {
                self.transfer_liquid(
                    position,
                    other,
                    liquid,
                    (fraction - fraction_other) * capacity / scaling,
                );
            }
        }
    }
}
