// Source: core/src/mindustry/entities/comp/BuildingComp.java (writeSync/readSync)
// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java (readSync)
// Source: core/src/mindustry/core/NetClient.java (blockSnapshot's local version)
//! Building snapshots reuse writeAll/readAll, without a wire revision or chunk
//! prefix. The caller owns the snapshot's position/block-ID header and framing.
use super::{
    building_save::{building_revision, capture_building, read_building_all},
    entity_save::EntityWriter,
    map_io::MapEntityContext,
    save_version::ContentHeader,
};
use crate::{EntityId, content::ContentRegistry, core::World, world::Building};
use std::io::{self, Read, Write};

/// BuildingComp.writeSync delegates to writeAll. StoredBuilding.data is those
/// exact base/subclass bytes; StoredBuilding.revision is deliberately not sent.
pub fn write_building_sync(
    writer: &EntityWriter<'_>,
    building: &Building,
    output: &mut dyn Write,
) -> io::Result<()> {
    let saved = capture_building(writer, building)?;
    output.write_all(&saved.data)
}

/// Applies one snapshot to the existing canonical building. NetClient validates
/// its tile and block ID before calling readSync with that building's version.
/// Content mapping and nested payload readers are the same ones used by readAll.
pub fn read_building_sync(
    input: &mut dyn Read,
    world: &mut World,
    registry: &ContentRegistry,
    header: &ContentHeader,
    id: EntityId,
    entities: &mut MapEntityContext<'_>,
) -> io::Result<()> {
    let building = &world.buildings[&id];
    let reference = building.object_ref();
    let revision = building_revision(world, building)?;
    // Only Turret and its subclasses override readSync. PointDefenseTurret and
    // TractorBeamTurret have separate runtime families and keep readAll's values.
    let old_turret = if world.defense.turrets.blocks.contains_key(&building.block.object_id()) {
        let turret = &world.defense.turrets.states[&id];
        Some((turret.rotation, turret.reload_counter))
    } else {
        None
    };

    read_building_all(
        input, world, registry, header, id, revision, false, entities,
    )?;

    // Source restores these two floating-point turret fields only after readAll
    // returns successfully. Building.rotation is the base integer rotation and
    // is not restored; neither are ammo, health, modules or other synced fields.
    if let Some((rotation, reload_counter)) = old_turret {
        // Nested unit afterRead may synchronously move or remove this original
        // building. readSync restores fields on that same receiver, not its ID.
        crate::world::building_ref::with_building_ref(
            world,
            &mut *entities.units,
            &reference,
            |target, world, _units| {
                let turret = match target {
                    crate::world::building_ref::BuildingRefTarget::Live(id) => {
                        world.defense.turrets.states.get_mut(&id).unwrap()
                    }
                    crate::world::building_ref::BuildingRefTarget::Payload(payload) => {
                        payload.defense.as_mut().unwrap().turret.as_mut().unwrap()
                    }
                };
                turret.rotation = rotation;
                turret.reload_counter = reload_counter;
            },
        );
    }
    Ok(())
}
