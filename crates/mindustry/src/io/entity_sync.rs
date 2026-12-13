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
// Source: core/src/mindustry/entities/units/AIController.java
//! Generated Unit network fields, independent of the historical save layouts.
//! In particular, @NoSerialize aimX/aimY are present, there is no revision short,
//! and builder plans use TypeIO's network writer rather than the save queue.

use super::{
    data::{Reads, Writes},
    entity_save::{self, EntityReader, EntityWriteScope, EntityWriteUnits, EntityWriter},
    save_version::ContentHeader,
    type_io,
};
use crate::{
    EntityId,
    ai::{
        types::{
            AssemblerAI, ControllerState, GroundAI, LogicAI,
            command_ai::{CommandAI, CommandPosition},
            command_target::CommandTarget,
        },
        unit_command::UnitCommand,
        unit_stance::UnitStance,
    },
    arc::math::Mathf,
    content::ContentRegistry,
    core::{
        Logic, World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    ctype::ContentType,
    entities::{
        Unit, UnitCombatAccess, UnitWorld,
        abilities::{Ability, AbilityRef, EmptyDataAbility},
        unit_ref::UnitRef,
        units::{BuildPlanQueue, ai_controller::AIController, unit_controller::UnitControllerKind},
    },
    type_::ControllerFactory,
};
use std::io::{self, Read, Write};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Abilities,
    AimX,
    AimY,
    BaseRotation,
    Building,
    Controller,
    Elevation,
    Flag,
    Health,
    IsShooting,
    Lifetime,
    MineTile,
    Mounts,
    Payloads,
    Plans,
    Rotation,
    Shield,
    SpawnedByCore,
    Stack,
    Statuses,
    Team,
    Time,
    Type,
    UpdateBuilding,
    Vel,
    X,
    Y,
}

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
    let scope = EntityWriteScope::Unit(unit);
    let mut output = Writes::new(output);
    for field in fields(layout) {
        match field {
            Field::Abilities => {
                output.write_u8(unit.abilities.len() as u8)?;
                for ability in &unit.abilities {
                    output.write_f32(ability.data().data.get())?;
                }
            }
            Field::AimX => output.write_f32(unit.aim_x)?,
            Field::AimY => output.write_f32(unit.aim_y)?,
            Field::BaseRotation => output.write_f32(unit.base_rotation)?,
            Field::Building => {
                let building = if layout == Layout::TargetDummy {
                    unit.target_dummy_building.as_ref()
                } else {
                    unit.tether_building.as_ref()
                };
                let position = match building {
                    None => -1,
                    Some(building) => writer.building_position(building, scope),
                };
                output.write_i32(position)?;
            }
            Field::Controller => writer.write_controller(&mut output, unit, controller)?,
            Field::Elevation => output.write_f32(unit.elevation)?,
            Field::Flag => output.write_f64(unit.flag)?,
            Field::Health => output.write_f32(unit.health_comp.health)?,
            Field::IsShooting => output.write_bool(unit.is_shooting)?,
            Field::Lifetime => output.write_f32(unit.lifetime)?,
            Field::MineTile => output.write_i32(unit.mine_tile.unwrap_or(-1))?,
            Field::Mounts => {
                output.write_u8(unit.mounts.len() as u8)?;
                for reference in &unit.mounts {
                    let flags = {
                        let mount = reference.borrow();
                        u8::from(mount.shoot) | u8::from(mount.rotate) << 1
                    };
                    output.write_u8(flags)?;
                    let x = reference.borrow().aim_x;
                    output.write_f32(x)?;
                    let y = reference.borrow().aim_y;
                    output.write_f32(y)?;
                }
            }
            Field::Payloads => {
                output.write_i32(unit.payloads.len() as i32)?;
                for payload in &unit.payloads {
                    writer.write_payload_scoped(&mut output, Some(&payload), scope)?;
                }
            }
            Field::Plans => type_io::write_plans_queue_net(
                &mut output,
                Some(&unit.plans),
                &|reference| writer.building_position(reference, scope),
            )?,
            Field::Rotation => output.write_f32(unit.rotation)?,
            Field::Shield => output.write_f32(unit.shield_comp.shield)?,
            Field::SpawnedByCore => output.write_bool(unit.spawned_by_core)?,
            Field::Stack => type_io::write_items(&mut output, &unit.stack, |item| writer.world.items.resolve(item).id())?,
            Field::Statuses => {
                output.write_i32(unit.statuses.len() as i32)?;
                for reference in &unit.statuses {
                    let status = reference.borrow();
                    entity_save::write_status(
                        &mut output,
                        &status,
                        units.status_effect(status.effect.as_ref().unwrap()).dynamic,
                    )?;
                }
            }
            Field::Team => output.write_u8(unit.team)?,
            Field::Time => output.write_f32(unit.time)?,
            Field::Type => output.write_i16(unit.type_ref.as_ref().map_or(-1, crate::ctype::ContentRef::id))?,
            Field::UpdateBuilding => output.write_bool(unit.update_building)?,
            Field::Vel => type_io::write_vec2(&mut output, Some(unit.vel))?,
            Field::X => output.write_f32(unit.x)?,
            Field::Y => output.write_f32(unit.y)?,
        }
    }
    Ok(())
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
                registry.unit_builtin_reference(crate::content::unit_types::UnitTypes::ALPHA),
                &mut logic.world,
            );
            unit.set_id(id);
            let reference = unit.unit_ref();
            logic.units.retain_removed_with_controller(unit, None);
            reference
        }
    };
    let local_player = logic.players.player(local_player).reference.clone();
    read_unit_sync(&reference, logic, registry, input, &local_player, now_millis, services)?;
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
        let mut frame = UnitFrameContext {
            event_owners: crate::core::simulation_events::EventOwners::default(),
            weather: &mut logic.weather,
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            detached_turrets: Vec::new(),
            services,
        };
        logic.units.add_retained(
            &reference,
            &mut crate::entities::unit_creation::UnitCreateContext {
                world: &mut logic.world,
                frame: &mut frame,
            },
        )?;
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
    local_player: &crate::entities::entity_pool::EntityHandle,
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
    local_player: &crate::entities::entity_pool::EntityHandle,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    let type_ref = logic.units.resolve_ref(&logic.world, reference, None).type_ref().clone();
    logic.units.with_unit_ref_mut_access(&mut logic.world, reference, |unit, _, units| {
        unit.set_type(units.resolve_unit_type(&type_ref));
    });
    let kind = &logic
        .units
        .resolve_ref(&logic.world, reference, None)
        .controller;
    if let UnitControllerKind::Player(player) = kind {
        let player = player.clone();
        let mut frame = UnitFrameContext {
            event_owners: crate::core::simulation_events::EventOwners::default(),
            weather: &mut logic.weather,
            detached_turrets: Vec::new(),
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services,
        };
        frame.set_player_unit(
            &mut logic.world,
            &mut logic.units,
            &mut logic.combat,
            &player,
            Some(reference.clone()),
        )?;
    } else {
        if kind == &UnitControllerKind::Uninitialized {
            // The source's setType creates the actual type factory only when its
            // controller is null. It does not replace an existing synced AI.
            logic
                .units
                .reset_controller_ref(&mut logic.world, reference, &logic.state.rules.borrow())
                .map_err(io::Error::other)?;
        }
        let mut controller = logic
            .units
            .take_controller_ref(&mut logic.world, reference)
            .unwrap();
        let unit = logic.units.resolve_ref(&logic.world, reference, None);
        let definition = logic.units.resolve_unit_type(unit.type_ref());
        controller.bind_sync_unit(unit, definition, &logic.state.rules.borrow());
        logic
            .units
            .put_controller_ref(&mut logic.world, reference, controller);
    }
    let unit = logic
        .units
        .resolve_ref_mut(&mut logic.world, reference, None);
    unit.local =
        matches!(&unit.controller, UnitControllerKind::Player(player) if player.ptr_eq(local_player));
    Ok(())
}

/// Reads the generated fields into the one canonical object, including the
/// original local-player skip rules and controller mutator semantics.
/// The lifecycle caller must run UnitComp.afterSync after this succeeds.
pub fn read_unit_sync_fields(
    reference: &UnitRef,
    logic: &mut Logic,
    registry: &ContentRegistry,
    input: &mut dyn Read,
    local_player: &crate::entities::entity_pool::EntityHandle,
    now_millis: i64,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    let unit = logic.units.resolve_ref(&logic.world, reference, None);
    let class = EntityWriter {
        world: &logic.world,
        units: &logic.units,
        registry,
        fog: logic.state.rules.borrow().fog,
    }
    .class_id(unit)?;
    let layout = layout(class)?;
    let local = matches!(&unit.controller, UnitControllerKind::Player(player) if player.ptr_eq(local_player));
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
    let mut input = Reads::new(input);
    for field in fields(layout) {
        match field {
            Field::Abilities => {
                let count = type_io::array_length(input.read_i8()? as i32)?;
                let unit = logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None);
                if count != unit.abilities.len() {
                    unit.abilities = (0..count)
                        .map(|_| AbilityRef::new(Ability::EmptyData(EmptyDataAbility::default())))
                        .collect();
                }
                for ability in &unit.abilities {
                    ability.data().data.set(input.read_f32()?);
                }
            }
            Field::AimX => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .aim_x = input.read_f32()?
            }
            Field::AimY => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .aim_y = input.read_f32()?
            }
            Field::BaseRotation | Field::Rotation | Field::X | Field::Y => {
                read_position_field(
                    logic
                        .units
                        .resolve_ref_mut(&mut logic.world, reference, None),
                    field,
                    local,
                    &mut input,
                )?;
            }
            Field::Building => {
                let position = input.read_i32()?;
                let building = logic.world.current_build_ref(position);
                let unit = logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None);
                if layout == Layout::TargetDummy {
                    unit.target_dummy_building = building;
                } else {
                    unit.tether_building = building;
                }
            }
            Field::Controller => {
                read_controller_sync(reference, logic, &mut input)?;
                // isLocal() follows the controller immediately, including
                // during nested payload reads. @SyncLocal uses the value
                // captured once at the beginning of this packet.
                let unit = logic.units.resolve_ref_mut(&mut logic.world, reference, None);
                unit.local = matches!(&unit.controller,
                    UnitControllerKind::Player(player) if player.ptr_eq(local_player));
            }
            Field::Elevation => {
                let value = input.read_f32()?;
                if !local {
                    logic
                        .units
                        .resolve_ref_mut(&mut logic.world, reference, None)
                        .elevation = value;
                }
            }
            Field::Flag => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .flag = input.read_f64()?
            }
            Field::Health => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .health_comp
                    .health = input.read_f32()?
            }
            Field::IsShooting => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .is_shooting = input.read_bool()?
            }
            Field::Lifetime => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .lifetime = input.read_f32()?
            }
            Field::MineTile => {
                let position = input.read_i32()?;
                let tile = logic.world.tile_at(position).map(|tile| tile.pos());
                if !local {
                    logic
                        .units
                        .resolve_ref_mut(&mut logic.world, reference, None)
                        .mine_tile = tile;
                }
            }
            Field::Mounts => {
                let count = input.read_i8()?;
                if local {
                    // The non-mutator readMounts overload skips signed count * 9.
                    if count > 0 {
                        input.skip_bytes(count as usize * 9)?;
                    }
                } else {
                    for i in 0..count {
                        let flags = input.read_u8()?;
                        let x = input.read_f32()?;
                        let y = input.read_f32()?;
                        if let Some(mount) = logic
                            .units
                            .resolve_ref_mut(&mut logic.world, reference, None)
                            .mounts
                            .get(i as usize)
                        {
                            let mut mount = mount.borrow_mut();
                            mount.aim_x = x;
                            mount.aim_y = y;
                            mount.shoot = flags & 1 != 0;
                            mount.rotate = flags & 2 != 0;
                        }
                    }
                }
            }
            Field::Payloads => {
                let count = input.read_i32()?;
                logic.units.resolve_ref(&logic.world, reference, None).payloads.clear();
                for _ in 0..count {
                    let payload = with_entity_reader(logic, registry, &header, services, |reader| {
                        reader.read_payload(&mut input)
                    })?;
                    if let Some(payload) = payload {
                        logic
                            .units
                            .resolve_ref_mut(&mut logic.world, reference, None)
                            .payloads
                            .push(payload);
                    }
                }
            }
            Field::Plans => {
                let plans = type_io::read_plans_queue_net(
                    &mut input,
                    &logic.world,
                    &logic.units,
                    registry,
                    &|key| crate::content::runtime_context::read_tech_node(
                        &logic.world, &logic.units, &logic.weather.definitions,
                        services.planets, services.presets, key,
                    ),
                )?;
                if !local {
                    logic
                        .units
                        .resolve_ref_mut(&mut logic.world, reference, None)
                        .plans = plans.unwrap_or_else(BuildPlanQueue::null);
                }
            }
            Field::Shield => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .shield_comp
                    .shield = input.read_f32()?
            }
            Field::SpawnedByCore => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .spawned_by_core = input.read_bool()?
            }
            Field::Stack => {
                let unit = logic.units.resolve_ref(&logic.world, reference, None);
                type_io::read_items_into(&mut input, &unit.stack, |id| {
                    header.map_id(registry, ContentType::Item, id)
                        .map(|id| registry.item_reference(id))
                })?;
            }
            Field::Statuses => {
                let count = input.read_i32()?;
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .statuses
                    .clear();
                for _ in 0..count {
                    let status = with_entity_reader(logic, registry, &header, services, |reader| {
                        reader.read_status(&mut input)
                    })?;
                    logic
                        .units
                        .resolve_ref_mut(&mut logic.world, reference, None)
                        .statuses
                        .push(status);
                }
            }
            Field::Team => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .team = input.read_u8()?
            }
            Field::Time => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .time = input.read_f32()?
            }
            Field::Type => {
                let id = input.read_i16()?;
                let type_ref = header.map_id(registry, ContentType::Unit, id)
                    .map(|id| logic.units.unit_type_ref(id));
                logic.units.resolve_ref_mut(&mut logic.world, reference, None).type_ref = type_ref;
            }
            Field::UpdateBuilding => {
                let value = input.read_bool()?;
                if !local {
                    logic
                        .units
                        .resolve_ref_mut(&mut logic.world, reference, None)
                        .update_building = value;
                }
            }
            Field::Vel => {
                let value = type_io::read_vec2(&mut input)?;
                if !local {
                    logic
                        .units
                        .resolve_ref_mut(&mut logic.world, reference, None)
                        .vel = value;
                }
            }
        }
    }
    Ok(())
}

fn read_position_field(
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
    if local {
        input.read_f32()?;
        *last = current;
        *target = current;
    } else {
        *last = current;
        *target = input.read_f32()?;
    }
    Ok(())
}

fn with_entity_reader<T>(
    logic: &mut Logic,
    registry: &ContentRegistry,
    header: &ContentHeader,
    services: &mut RuntimeServices<'_>,
    read: impl FnOnce(&mut EntityReader<'_>) -> io::Result<T>,
) -> io::Result<T> {
    let mut power_graphs = Vec::new();
    let mut frame = UnitFrameContext {
        event_owners: crate::core::simulation_events::EventOwners::default(),
        weather: &mut logic.weather,
        detached_turrets: Vec::new(),
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
    };
    let result = read(&mut EntityReader {
        world: &mut logic.world,
        power_graphs: &mut power_graphs,
        units: &mut logic.units,
        combat: &mut logic.combat,
        registry,
        header,
        lifecycle: &mut frame,
        time: logic.time.time,
        delta: logic.time.delta,
    });
    for graph in power_graphs {
        logic.world.logistics.graphs.insert(graph.id(), graph);
    }
    result
}

fn unbound_ai_base(logic: &mut Logic, id: EntityId) -> AIController {
    let mut base = AIController::new(id, logic.time.time, &mut logic.world.rng);
    // AIController's source constructor resets timers but has no unit yet.
    base.unit_id = None;
    base
}

/// TypeIO.readController's mutator overload. Existing CommandAI/LogicAI objects
/// are retained; Player lookup only uses actual Groups.player membership.
fn read_controller_sync(
    reference: &UnitRef,
    logic: &mut Logic,
    input: &mut Reads<&mut dyn Read>,
) -> io::Result<()> {
    let unit = logic.units.resolve_ref(&logic.world, reference, None);
    let id = unit.id;
    let previous_kind = unit.controller.clone();
    let mut controller = logic.units.take_controller_ref(&mut logic.world, reference);
    let mut replacement = None;
    let mut replace = false;
    let result = (|| -> io::Result<UnitControllerKind> {
        Ok(match input.read_i8()? {
            0 => {
                let player = input.read_i32()?;
                if let Some(player) = logic.players.player_group.get_by_id(player) {
                    replace = true;
                    UnitControllerKind::Player(player)
                } else {
                    previous_kind
                }
            }
            1 => {
                input.read_i32()?;
                previous_kind
            }
            3 => {
                let position = input.read_i32()?;
                let building = logic.world.current_build_ref(position);
                if !matches!(controller.as_deref(), Some(ControllerState::Logic(_))) {
                    replace = true;
                    replacement = Some(Box::new(ControllerState::Logic(LogicAI::new(
                        unbound_ai_base(logic, id),
                    ))));
                }
                let active = if replace {
                    &mut replacement
                } else {
                    &mut controller
                };
                let ControllerState::Logic(ai) = active.as_deref_mut().unwrap() else {
                    unreachable!()
                };
                ai.controller = building.clone();
                UnitControllerKind::Logic(building)
            }
            tag @ (4 | 6 | 7 | 8 | 9) => {
                if !matches!(controller.as_deref(), Some(ControllerState::Command(_))) {
                    replace = true;
                    replacement = Some(Box::new(ControllerState::Command(
                        CommandAI::new_uninitialized(unbound_ai_base(logic, id)),
                    )));
                }
                let active = if replace {
                    &mut replacement
                } else {
                    &mut controller
                };
                let ControllerState::Command(ai) = active.as_deref_mut().unwrap() else {
                    unreachable!()
                };
                let has_attack = input.read_bool()?;
                let has_position = input.read_bool()?;
                ai.target_pos = if has_position {
                    Some(type_io::read_vec2(input)?)
                } else {
                    None
                };
                ai.setup_last_pos();
                ai.read_attack_target = -1;
                ai.attack_target = if has_attack {
                    if input.read_i8()? == 1 {
                        logic
                            .world
                            .current_build_ref(input.read_i32()?)
                            .map(CommandTarget::Building)
                    } else {
                        ai.read_attack_target = input.read_i32()?;
                        logic
                            .units
                            .unit_ref(ai.read_attack_target)
                            .map(CommandTarget::Unit)
                    }
                } else {
                    None
                };
                if tag >= 6 {
                    let command = input.read_i8()?;
                    ai.command = Some(
                        logic
                            .world
                            .unit_commands
                            .get(command as usize)
                            .map_or(UnitCommand::MOVE, |command| command.id()),
                    );
                }
                if tag >= 7 {
                    ai.command_queue.clear();
                    let count = input.read_u8()?;
                    for _ in 0..count {
                        match input.read_i8()? {
                            0 => {
                                if let Some(building) = logic.world.current_build_ref(input.read_i32()?) {
                                    ai.command_queue.push(CommandPosition::Target(
                                        CommandTarget::Building(building),
                                    ));
                                }
                            }
                            1 => {
                                if let Some(unit) = logic.units.unit_ref(input.read_i32()?) {
                                    ai.command_queue.push(CommandPosition::Target(
                                        CommandTarget::Unit(unit),
                                    ));
                                }
                            }
                            2 => ai
                                .command_queue
                                .push(CommandPosition::Position(type_io::read_vec2(input)?)),
                            _ => {}
                        }
                    }
                }
                let stance_count = if tag == 8 {
                    1
                } else if tag == 9 {
                    input.read_u8()?
                } else {
                    0
                };
                for _ in 0..stance_count {
                    let stance = input.read_u8()? as usize;
                    let stance = if stance == 255 || stance >= logic.world.unit_stances.all.len() {
                        UnitStance::STOP as usize
                    } else {
                        stance
                    };
                    ai.set_stance(&logic.world.unit_stances.all[stance]);
                }
                UnitControllerKind::Command
            }
            5 => {
                if !matches!(controller.as_deref(), Some(ControllerState::Assembler(_))) {
                    replace = true;
                    replacement = Some(Box::new(ControllerState::Assembler(AssemblerAI::new(
                        unbound_ai_base(logic, id),
                    ))));
                }
                UnitControllerKind::Factory(ControllerFactory::Assembler)
            }
            _ => {
                if controller.is_none()
                    || matches!(
                        controller.as_deref(),
                        Some(ControllerState::Logic(_) | ControllerState::NoAI(_))
                    )
                {
                    replace = true;
                    replacement = Some(Box::new(ControllerState::Ground(GroundAI::new(
                        unbound_ai_base(logic, id),
                    ))));
                    UnitControllerKind::Ground
                } else {
                    previous_kind
                }
            }
        })
    })();
    // A mutator may have changed the existing AI before an input failure; restore
    // that same object. A newly constructed replacement is only assigned after
    // TypeIO.readController returns, just like the generated Java assignment.
    if result.is_ok() && replace {
        controller = replacement;
    }
    if let Some(controller) = controller {
        if controller.bound_unit_object().is_none() {
            // TypeIO creates an unbound AI before the later type field is read.
            // Keep it in the object's own slot until afterSync binds it. The
            // live ID map can only resolve controllers already bound to a Unit.
            logic.units.retired_controllers.insert(reference.object_id(), controller);
        } else {
            logic
                .units
                .put_controller_ref(&mut logic.world, reference, controller);
        }
    }
    let kind = result?;
    logic
        .units
        .resolve_ref_mut(&mut logic.world, reference, None)
        .controller = kind;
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
    Ok(())
}
