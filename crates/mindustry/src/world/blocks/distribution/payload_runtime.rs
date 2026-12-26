// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/power/ThermalGenerator.java
use super::runtime::LogisticsState;
use crate::{TilePosition, core::World, world::Building};

impl World {
    pub fn can_pickup_logistics(&self, position: TilePosition) -> bool {
        let b = self.build_at(position).unwrap();
        match self.logistics.states.get(&position) {
            Some(LogisticsState::Storage { linked_core }) => linked_core.is_none(),
            _ => self.block(b.block).allowed_in_payloads,
        }
    }
    /// Called before removal; only subclass state moves. The subsequent normal
    /// world removal still detaches its canonical building from power topology.
    pub fn take_logistics_payload_state(
        &mut self,
        position: TilePosition,
    ) -> Option<LogisticsState> {
        if let Some(state) = super::item_bridge::ItemBridge::state_mut(self, position) {
            state.picked_up();
        }
        self.logistics.states.remove(&position)
    }
    /// Run after the old tile has been removed and before storing the payload.
    pub fn finish_logistics_pickup(
        &self,
        building: &mut Building,
        state: &mut Option<LogisticsState>,
    ) {
        if let Some(power) = &mut building.power {
            let graph = crate::world::blocks::power::PowerGraph::new();
            power.graph = graph.id();
            power.init = false;
            power.links.clear();
            if self
                .block(building.block)
                .cons_power
                .as_ref()
                .is_some_and(|consume| !consume.buffered)
            {
                power.status = 0.0;
            }
        }
        if let Some(LogisticsState::ThermalGenerator(generator)) = state {
            generator.after_picked_up();
        }
    }
    /// Creation and canonical Building insertion happen before this hook.
    pub fn restore_logistics_payload_state(
        &mut self,
        position: TilePosition,
        state: Option<LogisticsState>,
    ) {
        if let Some(state) = state {
            self.logistics.states.insert(position, state);
        }
        if matches!(
            self.logistics.states.get(&position),
            Some(LogisticsState::PowerNode)
        ) {
            self.build_at_mut(position)
                .unwrap()
                .power
                .as_mut()
                .unwrap()
                .links
                .clear();
        }
        self.logistics_proximity_changed(position);
    }
}
