// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/power/ThermalGenerator.java
use super::runtime::LogisticsState;
use crate::{TilePosition, core::World, world::Building};

impl World {
    pub fn logistics_dropped(&mut self, position: TilePosition) {
        let block = self.build_at(position).unwrap().block.clone();
        if matches!(
            self.logistics.definition(&block).as_deref(),
            Some(super::runtime::LogisticsBlock::StackConveyor(_))
        ) {
            let id = self.build_at(position).unwrap().id;
            let LogisticsState::StackConveyor(state) =
                self.logistics.states.get_mut(&position).unwrap()
            else {
                unreachable!("StackConveyor owns StackConveyorBuild");
            };
            state.dropped(&self.buildings[&id]);
        }
        if matches!(
            self.logistics.definition(&block).as_deref(),
            Some(
                super::runtime::LogisticsBlock::PowerNode(_)
                    | super::runtime::LogisticsBlock::LongPowerNode(_)
                    | super::runtime::LogisticsBlock::PowerSource(_)
            )
        ) {
            self.build_at_mut(position)
                .unwrap()
                .power
                .as_mut()
                .unwrap()
                .links
                .clear();
            let receiver = self.build_at(position).unwrap().object_ref();
            for other in crate::world::blocks::power::PowerWorld::power_connections(self, &receiver)
            {
                self.merge_power_graphs_ref(&other, &receiver);
            }
        }
    }
    pub fn can_pickup_logistics(&self, position: TilePosition) -> bool {
        self.can_pickup_logistics_state(
            self.build_at(position).unwrap(),
            self.logistics.states.get(&position),
        )
    }
    pub(crate) fn can_pickup_logistics_state(
        &self,
        building: &Building,
        state: Option<&LogisticsState>,
    ) -> bool {
        match state {
            Some(LogisticsState::Storage { linked_core }) => linked_core.is_none(),
            _ => self.resolve_block(&building.block).allowed_in_payloads,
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
        if let Some(LogisticsState::BeamNode(state)) = self.logistics.states.get_mut(&position) {
            // BeamNodeBuild.pickedUp clears the original arrays, but leaves
            // lastChange unchanged. Normal removal follows this same state.
            state.links.fill(None);
            state.dests.fill(None);
        }
        self.logistics.states.remove(&position)
    }
    /// Run after the old tile has been removed and before storing the payload.
    pub fn finish_logistics_pickup(
        &mut self,
        building: &mut Building,
        state: &mut Option<LogisticsState>,
    ) {
        if let Some(power) = &mut building.power {
            let graph = crate::world::blocks::power::PowerGraph::new();
            power.graph = graph.id();
            self.logistics.graphs.insert(graph.id(), graph);
            power.links.clear();
            if self
                .resolve_block(&building.block)
                .cons_power
                .as_ref()
                .is_some_and(|consume| !consume.power().buffered)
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
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        if let Some(state) = state {
            let reference = self.build_at(position).unwrap().object_ref();
            self.logistics
                .states
                .insert_for(&reference, position, state);
        }
        if matches!(
            self.logistics.states.get(&position),
            Some(LogisticsState::PowerNode | LogisticsState::LongPowerNode(_))
        ) {
            self.build_at_mut(position)
                .unwrap()
                .power
                .as_mut()
                .unwrap()
                .links
                .clear();
        }
        self.logistics_proximity_changed(position, access, frame);
    }
}
