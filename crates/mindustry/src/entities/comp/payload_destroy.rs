// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: arc-core/src/arc/struct/Seq.java (each)
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitRef},
    type_::UnitEntityKind,
    world::blocks::{defense::block_unit_world, payloads::Payload},
};
use std::io;

/// PayloadComp's generated destroy hook, before UnitComp's added/killable gate.
pub(crate) fn destroy(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    carrier: &UnitRef,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    let unit = access.resolve_ref(world, carrier, detached.as_deref());
    if !matches!(
        unit.entity_kind,
        UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
    ) || !frame.state.rules.unit_payloads_explode
    {
        return Ok(());
    }

    let mut index = 0;
    while index < access.resolve_ref(world, carrier, detached.as_deref()).payloads.len() {
        let child = match &access.resolve_ref(world, carrier, detached.as_deref()).payloads[index] {
            Payload::Build(payload) => Some(payload.build.object_ref()),
            // UnitPayload inherits the empty Payload.destroyed body.
            Payload::Unit(_) => None,
        };
        if let Some(child) = child {
            block_unit_world::resolve_building_mut(
                world,
                access,
                &child,
                detached.as_deref_mut(),
                None,
            )
            .dead = true;
            block_unit_world::on_destroyed(
                world,
                combat,
                access,
                frame,
                &child,
                detached.as_deref_mut(),
                None,
            )?;
            block_unit_world::after_destroyed(
                world,
                combat,
                access,
                frame,
                &child,
                detached.as_deref_mut(),
                None,
            )?;
        }
        index += 1;
    }
    Ok(())
}
