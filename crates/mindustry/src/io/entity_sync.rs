// Source: annotations/src/main/java/mindustry/annotations/entity/EntityIO.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: annotations/src/main/resources/revisions/alpha/5.json
// Source: annotations/src/main/resources/revisions/block/9.json
// Source: annotations/src/main/resources/revisions/flare/9.json
// Source: annotations/src/main/resources/revisions/mace/9.json
// Source: annotations/src/main/resources/revisions/mega/7.json
// Source: annotations/src/main/resources/revisions/mono/8.json
// Source: annotations/src/main/resources/revisions/nova/7.json
// Source: annotations/src/main/resources/revisions/poly/7.json
// Source: annotations/src/main/resources/revisions/pulsar/5.json
// Source: annotations/src/main/resources/revisions/risso/9.json
// Source: annotations/src/main/resources/revisions/spiroct/8.json
// Source: annotations/src/main/resources/revisions/quad/8.json
// Source: annotations/src/main/resources/revisions/corvus/9.json
// Source: annotations/src/main/resources/revisions/oct/7.json
// Source: annotations/src/main/resources/revisions/arkyid/5.json
// Source: annotations/src/main/resources/revisions/beta/5.json
// Source: annotations/src/main/resources/revisions/gamma/5.json
// Source: annotations/src/main/resources/revisions/quasar/5.json
// Source: annotations/src/main/resources/revisions/toxopid/5.json
// Source: annotations/src/main/resources/revisions/manifold/3.json
// Source: annotations/src/main/resources/revisions/missile/3.json
// Source: annotations/src/main/resources/revisions/stell/2.json
// Source: annotations/src/main/resources/revisions/elude/2.json
// Source: annotations/src/main/resources/revisions/latum/2.json
// Source: annotations/src/main/resources/revisions/dummy/0.json
// Source: core/src/mindustry/io/TypeIO.java
// Source: core/src/mindustry/entities/comp/PosComp.java
// Source: core/src/mindustry/entities/comp/RotComp.java
// Source: core/src/mindustry/entities/comp/MechComp.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/PlayerComp.java
// Source: core/src/mindustry/entities/comp/EntityComp.java (isLocal)
// Source: core/src/mindustry/entities/units/AIController.java
//! Generated Unit network fields, independent of the historical save layouts.
//! In particular, @NoSerialize aimX/aimY are present, there is no revision short,
//! and builder plans use TypeIO's network writer rather than the save queue.

use super::{
    data::{Reads, Writes},
    entity_save::{
        self, EntityWriteScope, EntityWriteUnits, EntityWriter, UnitRead, with_entity_reader,
    },
    entity_schema::Field,
    save_version::ContentHeader,
};
use crate::{
    EntityId,
    ai::types::ControllerState,
    arc::math::Mathf,
    content::ContentRegistry,
    core::{Logic, World, runtime_context::RuntimeServices},
    entities::{Unit, UnitCombatAccess, UnitRef, UnitWorld, unit_creation::UnitCreateContext},
};
use std::io::{self, Read, Write};

// The union of the six current generated Unit layouts in Java field-name order.
// No Unit component has @NoSync fields. The historical save Field table is not
// used: its omission of @NoSerialize fields is wrong for EntityIO.writeSync.
const FIELDS: [Field; 27] = [
    Field::Abilities,
    Field::AimX,
    Field::AimY,
    Field::BaseRotation,
    Field::Building,
    Field::Controller,
    Field::Elevation,
    Field::Flag,
    Field::Health,
    Field::IsShooting,
    Field::Lifetime,
    Field::MineTile,
    Field::Mounts,
    Field::Payloads,
    Field::Plans,
    Field::Rotation,
    Field::Shield,
    Field::SpawnedByCore,
    Field::Stack,
    Field::Statuses,
    Field::Team,
    Field::Time,
    Field::Type,
    Field::UpdateBuilding,
    Field::Vel,
    Field::X,
    Field::Y,
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Basic,
    Mech,
    Payload,
    TetherPayload,
    Timed,
    TargetDummy,
}

fn layout(class: u8) -> io::Result<Layout> {
    Ok(match class {
        0 | 2 | 3 | 16 | 18 | 20 | 21 | 24 | 29 | 30 | 31 | 33 | 43 | 45 | 46 => Layout::Basic,
        4 | 17 | 19 | 32 => Layout::Mech,
        5 | 23 | 26 => Layout::Payload,
        36 => Layout::TetherPayload,
        39 => Layout::Timed,
        49 => Layout::TargetDummy,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("unit sync class {class}"),
            ));
        }
    })
}

fn fields(layout: Layout) -> impl Iterator<Item = Field> {
    FIELDS.into_iter().filter(move |field| match field {
        Field::BaseRotation => layout == Layout::Mech,
        Field::Building => matches!(layout, Layout::TetherPayload | Layout::TargetDummy),
        Field::Payloads => matches!(layout, Layout::Payload | Layout::TetherPayload),
        Field::Lifetime | Field::Time => layout == Layout::Timed,
        _ => true,
    })
}

/// Generated Unit.writeSync. `unit` may be the canonical detached update object;
/// controller state is passed explicitly instead of inferred from its live slot.
/// The caller writes the entity ID and class ID before this body.
pub fn write_unit_sync(
    unit: &Unit,
    world: &World,
    units: &UnitWorld,
    fog: bool,
    registry: &ContentRegistry,
    controller: Option<&ControllerState>,
    output: &mut dyn Write,
) -> io::Result<()> {
    write_unit_sync_view(unit, world, units, fog, registry, controller, output)
}

/// Synchronous UnitSyncContainer emission while the frame holds split canonical
/// unit access. Recursively serialized payloads use the same read-only view.
pub fn write_unit_sync_from_parts(
    unit: &Unit,
    world: &World,
    units: &UnitCombatAccess<'_>,
    fog: bool,
    registry: &ContentRegistry,
    controller: Option<&ControllerState>,
    output: &mut dyn Write,
) -> io::Result<()> {
    write_unit_sync_view(unit, world, units, fog, registry, controller, output)
}

fn write_unit_sync_view(
    unit: &Unit,
    world: &World,
    units: &dyn EntityWriteUnits,
    fog: bool,
    registry: &ContentRegistry,
    controller: Option<&ControllerState>,
    output: &mut dyn Write,
) -> io::Result<()> {
    let writer = EntityWriter {
        world,
        units,
        registry,
        fog,
    };
    let class = writer.class_id(unit)?;
    let layout = layout(class)?;
    writer.write_unit_fields(
        &mut Writes::new(output),
        unit,
        controller,
        EntityWriteScope::Unit(unit),
        fields(layout),
        true,
    )
}

#[derive(Clone, Debug)]
pub struct UnitSyncRead {
    pub reference: UnitRef,
    pub created: bool,
    pub added: bool,
}

/// NetClient.readSyncEntity's Unit branch. Groups.sync selects an existing
/// object's identity and generated class; the incoming class only creates one.
pub fn read_unit_sync_entity(
    id: EntityId,
    class: u8,
    logic: &mut Logic,
    registry: &ContentRegistry,
    input: &mut dyn Read,
    local_player: EntityId,
    now_millis: i64,
    already_removed: bool,
    services: &mut RuntimeServices<'_>,
) -> io::Result<UnitSyncRead> {
    let reference = match logic.world.sync_entities.get_by_id(id) {
        Some(crate::entities::sync_group::SyncEntity::Unit(reference)) => Some(reference),
        Some(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Existing Groups.sync object is not a Unit",
            ));
        }
        None => None,
    };
    read_unit_sync_owned(
        reference,
        id,
        class,
        logic,
        registry,
        input,
        local_player,
        now_millis,
        already_removed,
        services,
    )
}

/// TypeIO.readUnitContainer looks up Groups.unit rather than Groups.sync. The
/// framing reader consumes its ID/class before calling this method.
pub fn read_unit_sync_container(
    id: EntityId,
    class: u8,
    logic: &mut Logic,
    registry: &ContentRegistry,
    input: &mut dyn Read,
    local_player: EntityId,
    now_millis: i64,
    already_removed: bool,
    services: &mut RuntimeServices<'_>,
) -> io::Result<UnitSyncRead> {
    let reference = logic.units.unit_ref(id);
    read_unit_sync_owned(
        reference,
        id,
        class,
        logic,
        registry,
        input,
        local_player,
        now_millis,
        already_removed,
        services,
    )
}

fn read_unit_sync_owned(
    existing: Option<UnitRef>,
    id: EntityId,
    class: u8,
    logic: &mut Logic,
    registry: &ContentRegistry,
    input: &mut dyn Read,
    local_player: EntityId,
    now_millis: i64,
    already_removed: bool,
    services: &mut RuntimeServices<'_>,
) -> io::Result<UnitSyncRead> {
    let created = existing.is_none();
    let reference = match existing {
        Some(reference) => reference,
        None => {
            layout(class)?;
            let kind = entity_save::class_kind(class)?;
            // EntityComp's constructor consumes a fresh ID before the network
            // setter replaces it. Unlike SaveVersion, this setter does not call
            // checkNextId on the received network ID.
            let mut unit = Unit::new_generated_blank(
                crate::entities::entity_group::next_id(),
                class,
                kind,
                crate::content::unit_types::UnitTypes::ALPHA,
                &mut logic.world,
            );
            unit.set_id(id);
            let reference = unit.unit_ref();
            logic.units.retain_removed_with_controller(unit, None);
            reference
        }
    };
    read_unit_sync(
        &reference,
        logic,
        registry,
        input,
        local_player,
        now_millis,
        services,
    )?;
    if created {
        let class = logic
            .units
            .resolve_ref(&logic.world, &reference, None)
            .generated_class
            .unwrap();
        snap_unit_sync(
            logic
                .units
                .resolve_ref_mut(&mut logic.world, &reference, None),
            class,
            now_millis,
        )?;
    }
    let added = created && !already_removed;
    if added {
        logic.with_frame(services, |world, units, _, frame| {
            units.add_retained(&reference, &mut UnitCreateContext { world, frame })
        })?;
    }
    Ok(UnitSyncRead {
        reference,
        created,
        added,
    })
}

/// Generated Unit.readSync on an already owned canonical object. Creation,
/// snapSync and group insertion are the enclosing snapshot/container lifecycle.
pub fn read_unit_sync(
    reference: &UnitRef,
    logic: &mut Logic,
    registry: &ContentRegistry,
    input: &mut dyn Read,
    local_player: EntityId,
    now_millis: i64,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    read_unit_sync_fields(reference, logic, registry, input, local_player, now_millis, services)?;
    after_unit_sync(reference, logic, local_player, services)
}

/// UnitComp.afterSync: setType, then bind the existing controller to this Unit.
/// The controller compares allocation identity, not the mutable network ID, so
/// only a genuinely new binding runs its concrete AIController.init hook.
pub fn after_unit_sync(
    reference: &UnitRef,
    logic: &mut Logic,
    local_player: EntityId,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    let time = logic.time.time;
    logic.with_frame(services, |world, units, _, frame| {
        entity_save::finish_unit_read(
            world,
            units,
            frame,
            time,
            reference,
            UnitRead::Sync { local_player },
        )
    })
}

/// Reads the generated fields into the one canonical object, including the
/// original local-player skip rules and controller mutator semantics.
/// The lifecycle caller must run UnitComp.afterSync after this succeeds.
pub fn read_unit_sync_fields(
    reference: &UnitRef,
    logic: &mut Logic,
    registry: &ContentRegistry,
    input: &mut dyn Read,
    local_player: EntityId,
    now_millis: i64,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    let unit = logic.units.resolve_ref(&logic.world, reference, None);
    let class = EntityWriter {
        world: &logic.world,
        units: &logic.units,
        registry,
        fog: logic.state.rules.fog,
    }
    .class_id(unit)?;
    let layout = layout(class)?;
    begin_sync(
        logic
            .units
            .resolve_ref_mut(&mut logic.world, reference, None),
        now_millis,
    );
    let header = ContentHeader {
        entries: Vec::new(),
        mapped: None,
    };
    with_entity_reader(logic, registry, &header, services, |reader| {
        reader.read_unit_fields(
            reference,
            class,
            &mut Reads::new(input),
            fields(layout),
            UnitRead::Sync { local_player },
        )
    })
}

pub(super) fn read_position_field(
    unit: &mut Unit,
    field: Field,
    local: bool,
    input: &mut Reads<&mut dyn Read>,
) -> io::Result<()> {
    let (current, last, target) = match field {
        Field::BaseRotation => (
            unit.base_rotation,
            &mut unit.base_rotation_last,
            &mut unit.base_rotation_target,
        ),
        Field::Rotation => (
            unit.rotation,
            &mut unit.rotation_last,
            &mut unit.rotation_target,
        ),
        Field::X => (unit.x, &mut unit.x_last, &mut unit.x_target),
        Field::Y => (unit.y, &mut unit.y_last, &mut unit.y_target),
        _ => unreachable!(),
    };
    // EntityIO.writeSync reads and discards @SyncLocal floats for the controlled
    // unit. Both interpolation endpoints then follow its live pose on release.
    let received = input.read_f32()?;
    *last = current;
    *target = if local { current } else { received };
    Ok(())
}

/// Number of sorted @SyncField floats, excluding all ordinary sync fields.
pub fn unit_manual_sync_float_count(class: u8) -> io::Result<usize> {
    Ok(if layout(class)? == Layout::Mech { 4 } else { 3 })
}

pub fn write_unit_sync_manual(unit: &Unit, class: u8, buffer: &mut [f32]) -> io::Result<usize> {
    let mech = layout(class)? == Layout::Mech;
    let mut index = 0;
    if mech {
        buffer[index] = unit.base_rotation;
        index += 1;
    }
    buffer[index] = unit.rotation;
    buffer[index + 1] = unit.x;
    buffer[index + 2] = unit.y;
    Ok(index + 3)
}

/// Manual synchronization ignores @SyncLocal and does not invoke afterSync.
pub fn read_unit_sync_manual(
    unit: &mut Unit,
    class: u8,
    buffer: &[f32],
    now_millis: i64,
) -> io::Result<usize> {
    let mech = layout(class)? == Layout::Mech;
    begin_sync(unit, now_millis);
    let mut index = 0;
    if mech {
        unit.base_rotation_last = unit.base_rotation;
        unit.base_rotation_target = buffer[index];
        index += 1;
    }
    unit.rotation_last = unit.rotation;
    unit.rotation_target = buffer[index];
    unit.x_last = unit.x;
    unit.x_target = buffer[index + 1];
    unit.y_last = unit.y;
    unit.y_target = buffer[index + 2];
    Ok(index + 3)
}

fn begin_sync(unit: &mut Unit, now_millis: i64) {
    if unit.last_updated != 0 {
        unit.update_spacing = now_millis.wrapping_sub(unit.last_updated);
    }
    unit.last_updated = now_millis;
}

pub fn interpolate_unit(unit: &mut Unit, class: u8, now_millis: i64) -> io::Result<()> {
    let mech = layout(class)? == Layout::Mech;
    if unit.last_updated != 0 && unit.update_spacing != 0 {
        let elapsed = now_millis.wrapping_sub(unit.last_updated) as f32;
        let alpha = Mathf::min(elapsed / unit.update_spacing as f32, 2.0);
        if mech {
            unit.base_rotation =
                Mathf::slerp(unit.base_rotation_last, unit.base_rotation_target, alpha);
        }
        unit.rotation = Mathf::slerp(unit.rotation_last, unit.rotation_target, alpha);
        unit.x = Mathf::lerp(unit.x_last, unit.x_target, alpha);
        unit.y = Mathf::lerp(unit.y_last, unit.y_target, alpha);
    } else if unit.last_updated != 0 {
        if mech {
            unit.base_rotation = unit.base_rotation_target;
        }
        unit.rotation = unit.rotation_target;
        unit.x = unit.x_target;
        unit.y = unit.y_target;
    }
    Ok(())
}

pub fn snap_unit_sync(unit: &mut Unit, class: u8, now_millis: i64) -> io::Result<()> {
    let mech = layout(class)? == Layout::Mech;
    unit.update_spacing = 16;
    unit.last_updated = now_millis;
    if mech {
        unit.base_rotation_last = unit.base_rotation_target;
        unit.base_rotation = unit.base_rotation_target;
    }
    unit.rotation_last = unit.rotation_target;
    unit.rotation = unit.rotation_target;
    unit.x_last = unit.x_target;
    unit.x = unit.x_target;
    unit.y_last = unit.y_target;
    unit.y = unit.y_target;
    Ok(())
}

pub fn snap_unit_interpolation(unit: &mut Unit, class: u8, now_millis: i64) -> io::Result<()> {
    let mech = layout(class)? == Layout::Mech;
    snap_interpolation(unit, mech, now_millis);
    Ok(())
}

pub(crate) fn snap_controlled_unit_interpolation(unit: &mut Unit, now_millis: i64) {
    let mech = unit.is_mech;
    snap_interpolation(unit, mech, now_millis);
}

fn snap_interpolation(unit: &mut Unit, mech: bool, now_millis: i64) {
    unit.update_spacing = 16;
    unit.last_updated = now_millis;
    if mech {
        unit.base_rotation_last = unit.base_rotation;
        unit.base_rotation_target = unit.base_rotation;
    }
    unit.rotation_last = unit.rotation;
    unit.rotation_target = unit.rotation;
    unit.x_last = unit.x;
    unit.x_target = unit.x;
    unit.y_last = unit.y;
    unit.y_target = unit.y;
}
