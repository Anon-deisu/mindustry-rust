// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: arc-core/src/arc/struct/Seq.java (each)
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitRef},
    type_::UnitEntityKind,
    world::blocks::defense::block_unit_world,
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
    ) || !frame.state.rules.borrow().unit_payloads_explode
    {
        return Ok(());
    }

    let payloads = unit.payloads.clone();
    for payload in payloads.iter() {
        // Captured Seq and wrapper identities survive mutations of Unit.payloads.
        // UnitPayload inherits the empty Payload.destroyed body.
        let child = payload.building_ref();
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
            let child = payload.building_ref().unwrap();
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
    }
    Ok(())
}
