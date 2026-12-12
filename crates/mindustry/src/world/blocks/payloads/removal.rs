// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java:onRemoved
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java:onRemoved
use super::{PayloadState, payload_lifecycle};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{Building, BuildingRef},
};
use std::io;

pub fn on_removed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    // Retain the same wrapper before invoking dump, not a state borrow. Both
    // Java overrides keep their payload/item field, including a successful dump.
    let payload = payload_lifecycle::state(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .and_then(|state| {
        let carried = match state {
            PayloadState::Conveyor(_) | PayloadState::Router(_) => false,
            PayloadState::Block(base) | PayloadState::Void(base) => base.carried,
            PayloadState::UnitBlock(state) => state.payload.carried,
            PayloadState::Producer(state) => state.payload.carried,
            PayloadState::Loader(state) => state.base.carried,
            PayloadState::Unloader(state) => state.loader.base.carried,
            PayloadState::Units(state) => state.base().carried,
            PayloadState::Extra(state) => state.base().carried,
        };
        if carried {
            None
        } else {
            state.payload().cloned()
        }
    });
    if let Some(payload) = payload {
        // onRemoved deliberately ignores dump's success result and does not
        // clear the original holder's field.
        payload.dump(world, combat, access, frame, detached_unit, detached_building)?;
    }
    Ok(())
}
