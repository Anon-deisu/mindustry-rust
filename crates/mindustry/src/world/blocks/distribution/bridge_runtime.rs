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
        match self.definition(&building.block).as_deref() {
            Some(LogisticsBlock::LaunchPad(config)) => {
                let LogisticsState::LaunchPad(state) =
                    self.states.get_ref(&building.reference).unwrap()
                else {
                    unreachable!("LaunchPad owns LaunchPadBuild");
                };
                state.should_consume(config)
            }
            Some(LogisticsBlock::ItemBridge(_) | LogisticsBlock::LiquidBridge(_)) => {
                let (LogisticsState::ItemBridge(state) | LogisticsState::LiquidBridge(state)) =
                    self.states.get_ref(&building.reference).unwrap()
                else {
                    unreachable!("ItemBridge definition owns ItemBridgeBuild");
                };
                state.had_valid_link && building.enabled
            }
            Some(LogisticsBlock::BufferedItemBridge(_)) => {
                let LogisticsState::BufferedItemBridge(state) =
                    self.states.get_ref(&building.reference).unwrap()
                else {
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
}
