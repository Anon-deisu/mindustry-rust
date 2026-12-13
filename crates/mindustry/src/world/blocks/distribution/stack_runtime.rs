// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
use super::{
    ItemWorld,
    runtime::{LogisticsBlock, LogisticsState},
};
use crate::{ContentId, TeamId, TilePosition, core::World};

impl World {
    pub fn can_unload_items(&self, position: TilePosition) -> bool {
        let building = self.build_at(position).unwrap();
        let block = self.block(building.block);
        match self.logistics.states.get(&position) {
            Some(LogisticsState::Core(_)) => {
                block.unloadable && self.logistics.allow_core_unloaders
            }
            Some(LogisticsState::Storage {
                linked_core: Some(core),
            }) => self.can_unload_items(*core),
            _ => block.unloadable,
        }
    }
    pub fn maximum_accepted(&self, position: TilePosition, item: ContentId) -> i32 {
        let building = self.build_at(position).unwrap();
        match self.logistics.states.get(&position) {
            Some(LogisticsState::Core(state)) => {
                state.maximum_accepted(self.logistics.core_incinerates)
            }
            Some(LogisticsState::Storage {
                linked_core: Some(core),
            }) => self.maximum_accepted(*core, item),
            _ => self.block(building.block).item_capacity,
        }
    }
    pub fn accept_stack(
        &self,
        position: TilePosition,
        item: ContentId,
        amount: i32,
        source_team: Option<TeamId>,
    ) -> i32 {
        let building = self.build_at(position).unwrap();
        if let Some(accepted) = self.defense.accept_stack(building, item, amount) {
            return accepted;
        }
        match self.logistics.states.get(&position) {
            Some(LogisticsState::Conveyor(state)) => state.accept_stack(amount),
            Some(
                LogisticsState::Router(_)
                | LogisticsState::Junction(_)
                | LogisticsState::DuctJunction(_),
            ) => 0,
            _ => {
                if self.block(building.block).has_items
                    && source_team.is_none_or(|team| team == building.team)
                    && ItemWorld::accept_item(self, position, position, item)
                {
                    (self.maximum_accepted(position, item)
                        - building.items.as_ref().unwrap().get(item))
                    .min(amount)
                } else {
                    0
                }
            }
        }
    }
    pub fn handle_stack(
        &mut self,
        position: TilePosition,
        item: ContentId,
        amount: i32,
        _source_team: Option<TeamId>,
    ) {
        let building = self.build_at(position).unwrap();
        let id = building.id;
        let block_id = building.block;
        if self.defense.accept_stack(building, item, amount).is_some() {
            for _ in 0..amount {
                self.defense.handle_item(
                    &self.buildings[&id],
                    item,
                    item == crate::content::Items::PYRATITE,
                );
            }
            return;
        }
        match self.logistics.states.get(&position).cloned() {
            Some(LogisticsState::Duct(mut state)) => {
                state.handle_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::Duct(state));
            }
            Some(LogisticsState::DuctRouter(mut state)) => {
                state.handle_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::DuctRouter(state));
            }
            Some(LogisticsState::StackRouter(mut state)) => {
                state.router.handle_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::StackRouter(state));
            }
            Some(LogisticsState::OverflowDuct(mut state)) => {
                state.handle_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::OverflowDuct(state));
            }
            Some(LogisticsState::Conveyor(mut state)) => {
                state.handle_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::Conveyor(state));
                self.build_at_mut(position).unwrap().no_sleep();
            }
            Some(LogisticsState::Core(state)) => {
                let LogisticsBlock::Core(config) = &self.logistics.definitions[&block_id] else {
                    unreachable!()
                };
                let incinerate =
                    config.incinerate_non_buildable && !self.items[item as usize].buildable;
                let real = state.stack_amount(
                    self.build_at(position)
                        .unwrap()
                        .items
                        .as_ref()
                        .unwrap()
                        .get(item),
                    amount,
                    incinerate,
                );
                self.build_at_mut(position)
                    .unwrap()
                    .handle_stack(item, real);
            }
            _ => self
                .build_at_mut(position)
                .unwrap()
                .handle_stack(item, amount),
        }
    }
    pub fn remove_stack(&mut self, position: TilePosition, item: ContentId, amount: i32) -> i32 {
        let building = self.build_at(position).unwrap();
        if self.defense.accept_stack(building, item, amount).is_some() {
            return 0;
        }
        match self.logistics.states.get(&position).cloned() {
            Some(LogisticsState::Duct(mut state)) => {
                let removed = state.remove_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::Duct(state));
                removed
            }
            Some(LogisticsState::DuctRouter(mut state)) => {
                let removed = state.remove_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::DuctRouter(state));
                removed
            }
            Some(LogisticsState::StackRouter(mut state)) => {
                let removed = state.router.remove_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::StackRouter(state));
                removed
            }
            Some(LogisticsState::DuctJunction(mut state)) => {
                let removed = state.remove_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::DuctJunction(state));
                removed
            }
            Some(LogisticsState::OverflowDuct(mut state)) => {
                let removed = state.remove_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::OverflowDuct(state));
                removed
            }
            Some(LogisticsState::Conveyor(mut state)) => {
                let removed = state.remove_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::Conveyor(state));
                self.build_at_mut(position).unwrap().no_sleep();
                removed
            }
            Some(LogisticsState::Router(mut state)) => {
                let removed = state.remove_stack(self, position, item, amount);
                self.logistics
                    .states
                    .insert(position, LogisticsState::Router(state));
                self.build_at_mut(position).unwrap().no_sleep();
                removed
            }
            _ => self
                .build_at_mut(position)
                .unwrap()
                .remove_stack(item, amount),
        }
    }
}
