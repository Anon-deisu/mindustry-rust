// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/world/blocks/storage/StorageBlock.java
use super::stack_refs;
use crate::{
    ContentId, TeamId, TilePosition,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
};
use std::io;

// Resolve the tile receiver at the call boundary, then retain object identity
// throughout virtual dispatch. Callers that already hold a BuildingRef (or a
// detached carrier) use stack_refs directly so that no tile is resolved again.
impl World {
    pub fn logistics_item_taken(
        &mut self,
        position: TilePosition,
        item: ContentId,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let receiver = self.build_at(position).unwrap().object_ref();
        stack_refs::item_taken_ref(self, access, frame, &receiver, item, None, None);
    }
    pub fn can_unload_items(
        &self,
        position: TilePosition,
        access: &UnitCombatAccess<'_>,
        frame: &UnitFrameContext<'_, '_>,
    ) -> bool {
        let receiver = self.build_at(position).unwrap().object_ref();
        stack_refs::can_unload_ref(self, access, frame, &receiver, None, None)
    }
    pub fn maximum_accepted(
        &self,
        position: TilePosition,
        item: ContentId,
        access: &UnitCombatAccess<'_>,
        frame: &UnitFrameContext<'_, '_>,
    ) -> i32 {
        let receiver = self.build_at(position).unwrap().object_ref();
        stack_refs::maximum_accepted_ref(self, access, frame, &receiver, item, None, None)
    }
    pub fn accept_stack(
        &self,
        position: TilePosition,
        item: ContentId,
        amount: i32,
        source_team: Option<TeamId>,
        access: &UnitCombatAccess<'_>,
        frame: &UnitFrameContext<'_, '_>,
    ) -> i32 {
        let receiver = self.build_at(position).unwrap().object_ref();
        stack_refs::accept_stack_ref(
            self,
            access,
            frame,
            &receiver,
            item,
            amount,
            source_team,
            None,
            None,
        )
    }
    pub fn handle_stack(
        &mut self,
        position: TilePosition,
        item: ContentId,
        amount: i32,
        source_team: Option<TeamId>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let receiver = self.build_at(position).unwrap().object_ref();
        stack_refs::handle_stack_ref(
            self,
            combat,
            access,
            frame,
            &receiver,
            item,
            amount,
            source_team,
            None,
            None,
        )
    }
    pub fn remove_stack(
        &mut self,
        position: TilePosition,
        item: ContentId,
        amount: i32,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> i32 {
        let receiver = self.build_at(position).unwrap().object_ref();
        stack_refs::remove_stack_ref(self, access, frame, &receiver, item, amount, None, None)
    }
    pub fn stack_conveyor_effect(&mut self, position: TilePosition, name: &str) {
        let build = self.build_at(position).unwrap();
        let (x, y) = (build.x, build.y);
        self.logistics
            .power_events
            .push(crate::world::blocks::power::PowerEvent::Effect {
                position,
                name: name.to_owned(),
                x,
                y,
            });
    }
}
