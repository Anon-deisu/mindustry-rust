// Source: core/src/mindustry/io/TypeIO.java; generated EntityIO.java unit serializers.
// Source: core/src/mindustry/entities/comp/UnitComp.java (afterRead)
// Source: core/src/mindustry/entities/comp/PlayerComp.java (unit)
use super::{
    data::{Reads, Writes},
    entity_schema::{self, Field},
    save_version::ContentHeader,
    type_io,
};
use crate::{
    ContentId, EntityId,
    ai::{
        types::{
            AssemblerAI, ControllerState, GroundAI, LogicAI,
            command_ai::{CommandAI, CommandPosition},
            command_target::CommandTarget,
        },
        unit_command::UnitCommand,
        unit_stance::UnitStance,
    },
    content::ContentRegistry,
    core::{
        Logic, World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    ctype::ContentType,
    entities::{
        Unit, UnitRef, UnitWorld,
        abilities::{Ability, EmptyDataAbility},
        entity_group,
        units::{
            BuildPlanQueue, StatusEntry, ai_controller::AIController,
            unit_controller::UnitControllerKind,
        },
    },
    type_::{ControllerFactory, UnitEntityKind, UnitType},
    world::{
        BuildingRef,
        blocks::payloads::{BuildPayload, Payload, UnitPayload},
    },
};
use std::io::{self, Read, Write};

/// Borrowed definitions used by entity field writers; this is not an entity store.
pub trait EntityWriteUnits {
    fn unit_type(&self, id: ContentId) -> &UnitType;
    fn status_effect(&self, id: ContentId) -> &crate::type_::StatusEffect;
    fn unit<'a>(&'a self, world: &'a World, reference: &crate::entities::UnitRef) -> &'a Unit;
    fn building<'a>(
        &'a self,
        world: &'a World,
        reference: &crate::world::building_ref::BuildingRef,
    ) -> &'a crate::world::Building;
}
impl EntityWriteUnits for UnitWorld {
    fn unit<'a>(&'a self, world: &'a World, reference: &crate::entities::UnitRef) -> &'a Unit {
        self.resolve_ref(world, reference, None)
    }
    fn unit_type(&self, id: ContentId) -> &UnitType {
        UnitWorld::unit_type(self, id)
    }
    fn status_effect(&self, id: ContentId) -> &crate::type_::StatusEffect {
        &self.status_effects[id as usize]
    }
    fn building<'a>(
        &'a self,
        world: &'a World,
        reference: &crate::world::building_ref::BuildingRef,
    ) -> &'a crate::world::Building {
        world.resolve_building_ref(self, reference, None)
    }
}
impl EntityWriteUnits for crate::entities::UnitCombatAccess<'_> {
    fn unit<'a>(&'a self, world: &'a World, reference: &crate::entities::UnitRef) -> &'a Unit {
        self.resolve_ref(world, reference, None)
    }
    fn unit_type(&self, id: ContentId) -> &UnitType {
        &self.unit_types[&id]
    }
    fn status_effect(&self, id: ContentId) -> &crate::type_::StatusEffect {
        &self.status_effects[id as usize]
    }
    fn building<'a>(
        &'a self,
        world: &'a World,
        reference: &crate::world::building_ref::BuildingRef,
    ) -> &'a crate::world::Building {
        world.resolve_building_ref(self.world, reference, None)
    }
}
/// The borrowed serialization root includes all original sibling and ancestor
/// payload bodies, including when this root is temporarily outside World.
#[derive(Clone, Copy)]
pub(crate) enum EntityWriteScope<'a> {
    Unit(&'a Unit),
    BuildPayload(&'a BuildPayload),
}
pub struct EntityWriter<'a> {
    pub world: &'a World,
    pub units: &'a dyn EntityWriteUnits,
    pub registry: &'a ContentRegistry,
    pub fog: bool,
}
pub struct EntityReader<'a, 'frame, 'services> {
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub weathers: &'a [crate::type_::Weather],
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub registry: &'a ContentRegistry,
    pub header: &'a ContentHeader,
    pub time: f32,
}
pub(crate) fn with_entity_reader<T>(
    logic: &mut Logic,
    registry: &ContentRegistry,
    header: &ContentHeader,
    services: &mut RuntimeServices<'_>,
    read: impl FnOnce(&mut EntityReader<'_, '_, '_>) -> io::Result<T>,
) -> io::Result<T> {
    let time = logic.time.time;
    logic.with_weather_frame(services, |world, units, _, weather, frame| {
        read(&mut EntityReader {
            world,
            units,
            weathers: &weather.definitions,
            frame,
            registry,
            header,
            time,
        })
    })
}
impl EntityReader<'_, '_, '_> {
    pub fn map(&self, kind: ContentType, id: ContentId) -> Option<ContentId> {
        self.header.map_id(self.registry, kind, id)
    }
    fn required(&self, kind: ContentType, id: ContentId) -> io::Result<ContentId> {
        self.map(kind, id).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("missing saved {kind:?} content {id}"),
            )
        })
    }
}

/// EntityDef aliases select shared generated classes; only legacy definitions retain their own ID.
pub fn unit_class(def: &UnitType) -> io::Result<u8> {
    Ok(match def.name.as_str() {
        "alpha" => 0,
        "beta" => 30,
        "gamma" => 31,
        "nova" => 17,
        "pulsar" => 19,
        "quasar" => 32,
        "mono" => 16,
        "poly" => 18,
        "quad" => 23,
        "oct" => 26,
        "spiroct" => 21,
        "arkyid" => 29,
        "toxopid" => 33,
        _ => match def.constructor {
            UnitEntityKind::Unit => 3,
            UnitEntityKind::Mech => 4,
            UnitEntityKind::Legs => 24,
            UnitEntityKind::WaterMove => 20,
            UnitEntityKind::Payload => 5,
            UnitEntityKind::TimedKill => 39,
            UnitEntityKind::Tank => 43,
            UnitEntityKind::ElevationMove => 45,
            UnitEntityKind::BuildingTetherPayload => 36,
            UnitEntityKind::Crawl => 46,
            UnitEntityKind::Block => 2,
            UnitEntityKind::TargetDummy => 49,
            kind => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("unmapped generated unit family {kind:?}"),
                ));
            }
        },
    })
}

pub fn class_kind(class: u8) -> io::Result<UnitEntityKind> {
    Ok(match class {
        0 | 3 | 16 | 18 | 30 | 31 => UnitEntityKind::Unit,
        4 | 17 | 19 | 32 => UnitEntityKind::Mech,
        21 | 24 | 29 | 33 => UnitEntityKind::Legs,
        5 | 23 | 26 => UnitEntityKind::Payload,
        20 => UnitEntityKind::WaterMove,
        2 => UnitEntityKind::Block,
        36 => UnitEntityKind::BuildingTetherPayload,
        39 => UnitEntityKind::TimedKill,
        43 => UnitEntityKind::Tank,
        45 => UnitEntityKind::ElevationMove,
        46 => UnitEntityKind::Crawl,
        49 => UnitEntityKind::TargetDummy,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("unit entity class {class}"),
            ));
        }
    })
}

impl EntityWriter<'_> {
    pub(crate) fn building_position(
        &self,
        reference: &BuildingRef,
        scope: EntityWriteScope<'_>,
    ) -> crate::TilePosition {
        self.building_in_scope(reference, scope).pos()
    }
    pub(crate) fn building_in_scope<'b>(
        &'b self,
        reference: &BuildingRef,
        scope: EntityWriteScope<'b>,
    ) -> &'b crate::world::Building {
        let payload = match scope {
            EntityWriteScope::Unit(unit) => {
                crate::world::building_ref::find_in_unit(unit, reference)
            }
            EntityWriteScope::BuildPayload(payload) => {
                crate::world::building_ref::find_in_build_payload(payload, reference)
            }
        };
        match payload {
            Some(payload) => &payload.build,
            None => self.units.building(self.world, reference),
        }
    }
    pub fn class_id(&self, unit: &Unit) -> io::Result<u8> {
        match unit.generated_class {
            Some(class) => Ok(class),
            None => unit_class(self.units.unit_type(unit.type_id)),
        }
    }
    pub fn write_unit(
        &self,
        output: &mut dyn Write,
        unit: &Unit,
        controller: Option<&ControllerState>,
    ) -> io::Result<()> {
        self.write_unit_scoped(output, unit, controller, EntityWriteScope::Unit(unit))
    }
    fn write_unit_scoped(
        &self,
        output: &mut dyn Write,
        unit: &Unit,
        controller: Option<&ControllerState>,
        scope: EntityWriteScope<'_>,
    ) -> io::Result<()> {
        let class = self.class_id(unit)?;
        let revision = entity_schema::latest(class)?;
        let mut out = Writes::new(output);
        out.write_i16(revision)?;
        self.write_unit_fields(
            &mut out,
            unit,
            controller,
            scope,
            entity_schema::fields(class, revision)?.iter().copied(),
            false,
        )
    }
    pub(super) fn write_unit_fields(
        &self,
        out: &mut Writes<&mut dyn Write>,
        unit: &Unit,
        controller: Option<&ControllerState>,
        scope: EntityWriteScope<'_>,
        fields: impl IntoIterator<Item = Field>,
        network: bool,
    ) -> io::Result<()> {
        for field in fields {
            match field {
                Field::Abilities => {
                    out.write_u8(unit.abilities.len() as u8)?;
                    for ability in &unit.abilities {
                        out.write_f32(ability.data().data)?;
                    }
                }
                Field::AimX => out.write_f32(unit.aim_x)?,
                Field::AimY => out.write_f32(unit.aim_y)?,
                Field::Ammo => out.write_f32(unit.ammo)?,
                Field::Armor => out.write_f32(unit.shield_comp.armor)?,
                Field::BaseRotation => out.write_f32(unit.base_rotation)?,
                Field::Building => {
                    let reference = if self.class_id(unit)? == 49 {
                        unit.target_dummy_building.as_ref()
                    } else {
                        unit.tether_building.as_ref()
                    };
                    out.write_i32(
                        reference.map_or(-1, |reference| self.building_position(reference, scope)),
                    )?;
                }
                Field::Controller => {
                    self.write_controller_scoped(out, unit, controller, scope)?
                }
                Field::Deactivated => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "removed deactivated field in current schema",
                    ));
                }
                Field::Elevation => out.write_f32(unit.elevation)?,
                Field::Flag => out.write_f64(unit.flag)?,
                Field::Health => out.write_f32(unit.health_comp.health)?,
                Field::IsShooting => out.write_bool(unit.is_shooting)?,
                Field::Lifetime => out.write_f32(unit.lifetime)?,
                Field::MineTile => out.write_i32(unit.mine_tile.unwrap_or(-1))?,
                Field::Mounts => {
                    out.write_u8(unit.mounts.len() as u8)?;
                    for handle in &unit.mounts {
                        let mount = handle.borrow();
                        out.write_u8(u8::from(mount.shoot) | u8::from(mount.rotate) << 1)?;
                        out.write_f32(mount.aim_x)?;
                        out.write_f32(mount.aim_y)?;
                    }
                }
                Field::Payloads => {
                    out.write_i32(unit.payloads.len() as i32)?;
                    for payload in &unit.payloads {
                        self.write_payload_scoped(out, Some(payload), scope)?;
                    }
                }
                Field::Plans if network => {
                    type_io::write_plans_queue_net(out, Some(&unit.plans), &|reference| {
                        self.building_position(reference, scope)
                    })?
                }
                Field::Plans => {
                    if let Some(plans) = unit.plans.as_option() {
                        out.write_i32(plans.len() as i32)?;
                        for plan in plans {
                            type_io::write_plan(out, &plan.borrow(), &|reference| {
                                self.building_position(reference, scope)
                            })?;
                        }
                    } else {
                        out.write_i32(-1)?;
                    }
                }
                Field::Rotation => out.write_f32(unit.rotation)?,
                Field::Shield => out.write_f32(unit.shield_comp.shield)?,
                Field::SpawnedByCore => out.write_bool(unit.spawned_by_core)?,
                Field::Stack => type_io::write_items(out, &unit.stack)?,
                Field::Statuses => {
                    out.write_i32(unit.statuses.len() as i32)?;
                    for status in &unit.statuses {
                        let status = status.borrow();
                        write_status(
                            out,
                            &status,
                            self.units.status_effect(status.effect).dynamic,
                        )?;
                    }
                }
                Field::Team => out.write_u8(unit.team)?,
                Field::Time => out.write_f32(unit.time)?,
                Field::Type => out.write_i16(unit.type_id)?,
                Field::UpdateBuilding => out.write_bool(unit.update_building)?,
                Field::Vel => type_io::write_vec2(out, Some(unit.vel))?,
                Field::X => out.write_f32(unit.x)?,
                Field::Y => out.write_f32(unit.y)?,
            }
        }
        Ok(())
    }
    pub fn write_controller(
        &self,
        out: &mut Writes<&mut dyn Write>,
        unit: &Unit,
        state: Option<&ControllerState>,
    ) -> io::Result<()> {
        self.write_controller_scoped(out, unit, state, EntityWriteScope::Unit(unit))
    }
    fn write_controller_scoped(
        &self,
        out: &mut Writes<&mut dyn Write>,
        unit: &Unit,
        state: Option<&ControllerState>,
        scope: EntityWriteScope<'_>,
    ) -> io::Result<()> {
        if matches!(unit.controller, UnitControllerKind::Command)
            && !matches!(state, Some(ControllerState::Command(_)))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Command unit has no canonical CommandAI state at serialization",
            ));
        }
        if matches!(unit.controller, UnitControllerKind::Logic(Some(_)))
            && !matches!(state, Some(ControllerState::Logic(_)))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Logic-controlled unit has no canonical LogicAI state at serialization",
            ));
        }
        if let UnitControllerKind::Player(player) = &unit.controller {
            out.write_u8(0)?;
            return out.write_i32(player.id());
        }
        if let Some(ControllerState::Logic(ai)) = state {
            if let Some(reference) = ai.controller.as_ref() {
                out.write_u8(3)?;
                return out.write_i32(self.building_position(reference, scope));
            }
        }
        if let Some(ControllerState::Command(ai)) = state {
            out.write_u8(9)?;
            out.write_bool(ai.attack_target.is_some())?;
            out.write_bool(ai.target_pos.is_some())?;
            if let Some(pos) = ai.target_pos {
                type_io::write_vec2(out, Some(pos))?;
            }
            if let Some(target) = &ai.attack_target {
                match target {
                    CommandTarget::Building(reference) => {
                        out.write_u8(1)?;
                        out.write_i32(self.building_position(reference, scope))?;
                    }
                    CommandTarget::Unit(reference) => {
                        out.write_u8(0)?;
                        out.write_i32(reference.id())?;
                    }
                }
            }
            out.write_i8(ai.command.map_or(-1, |id| id as i8))?;
            out.write_u8(ai.command_queue.len() as u8)?;
            for entry in &ai.command_queue {
                match entry {
                    CommandPosition::Target(CommandTarget::Building(reference)) => {
                        out.write_u8(0)?;
                        out.write_i32(self.building_position(reference, scope))?;
                    }
                    CommandPosition::Target(CommandTarget::Unit(reference)) => {
                        out.write_u8(1)?;
                        out.write_i32(reference.id())?;
                    }
                    CommandPosition::Position(pos) => {
                        out.write_u8(2)?;
                        type_io::write_vec2(out, Some(*pos))?;
                    }
                }
            }
            let stances: Vec<_> = self
                .world
                .unit_stances
                .all
                .iter()
                .filter(|stance| ai.stances.get(stance.id))
                .collect();
            out.write_u8(stances.len() as u8)?;
            for stance in stances {
                out.write_u8(stance.id as u8)?;
            }
            return Ok(());
        }
        out.write_u8(
            if matches!(
                unit.controller,
                UnitControllerKind::Factory(ControllerFactory::Assembler)
            ) {
                5
            } else {
                2
            },
        )
    }
    pub fn write_payload(
        &self,
        output: &mut dyn Write,
        payload: Option<&Payload>,
    ) -> io::Result<()> {
        match payload {
            Some(Payload::Unit(root)) => {
                self.write_payload_scoped(output, payload, EntityWriteScope::Unit(&root.unit))
            }
            Some(Payload::Build(root)) => {
                self.write_payload_scoped(output, payload, EntityWriteScope::BuildPayload(root))
            }
            None => Writes::new(output).write_bool(false),
        }
    }
    pub(crate) fn write_payload_scoped(
        &self,
        output: &mut dyn Write,
        payload: Option<&Payload>,
        scope: EntityWriteScope<'_>,
    ) -> io::Result<()> {
        let mut out = Writes::new(output);
        out.write_bool(payload.is_some())?;
        match payload {
            None => Ok(()),
            Some(Payload::Unit(payload)) => {
                out.write_u8(0)?;
                out.write_u8(self.class_id(&payload.unit)?)?;
                self.write_unit_scoped(
                    &mut out,
                    &payload.unit,
                    payload.controller_state.as_deref(),
                    scope,
                )
            }
            Some(Payload::Build(payload)) => {
                out.write_u8(1)?;
                out.write_i16(payload.build.block.id())?;
                super::building_save::write_payload_scoped(self, &mut out, payload, scope)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum UnitRead {
    Save,
    Sync { local_player: EntityId },
}

impl UnitRead {
    fn local(self, unit: &Unit, frame: &UnitFrameContext<'_, '_>) -> bool {
        matches!(
            (self, &unit.controller),
            (Self::Sync { local_player }, UnitControllerKind::Player(player))
                if player.ptr_eq(&frame.players.player(local_player).reference)
        )
    }
}

/// Both generated readers run setType and controller.unit on the original
/// allocation. Only a saved unit then replaces a non-keepState controller.
pub(super) fn finish_unit_read(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    time: f32,
    reference: &UnitRef,
    stream: UnitRead,
) -> io::Result<()> {
    let type_id = units.resolve_ref(world, reference, None).type_id;
    let definition = units.unit_types.get(&type_id).cloned().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("missing unit type {type_id} in generated entity"),
        )
    })?;
    let unit = units.resolve_ref_mut(world, reference, None);
    match stream {
        UnitRead::Save => unit.after_read(&definition),
        UnitRead::Sync { .. } => unit.set_type(&definition),
    }
    match unit.controller.clone() {
        // setType creates a controller only if the field is null.
        UnitControllerKind::Uninitialized => {
            units
                .reset_controller_ref_at(world, reference, &frame.state.rules, time)
                .map_err(io::Error::other)?;
        }
        UnitControllerKind::Player(player) => {
            frame.set_player_unit(world, units, &player, Some(reference.clone()))?;
        }
        _ => {
            let mut controller = units.take_controller_ref(world, reference).unwrap();
            controller.bind_sync_unit(
                units.resolve_ref(world, reference, None),
                &definition,
                &frame.state.rules,
            );
            units.put_controller_ref(world, reference, controller);
        }
    }
    // UnitChangeEvent is synchronous and can itself assign another controller.
    if matches!(stream, UnitRead::Save)
        && !matches!(
            units.controller_ref(world, reference),
            Some(ControllerState::Command(_) | ControllerState::Logic(_))
        )
    {
        units
            .reset_controller_ref_at(world, reference, &frame.state.rules, time)
            .map_err(io::Error::other)?;
    }
    let group = units.unit_group.clone();
    let unit = units.resolve_ref_mut(world, reference, None);
    if let Some(tether) = &mut unit.unit_tether {
        tether.resolve_spawner(&group);
    }
    unit.local = stream.local(unit, frame);
    Ok(())
}

impl EntityReader<'_, '_, '_> {
    /// EntityMapping constructs the unit before assigning the optional saved ID.
    /// Payloads and old save versions retain the generated constructor ID.
    pub fn read_unit(
        &mut self,
        input: &mut dyn Read,
        class: u8,
        saved_id: Option<EntityId>,
    ) -> io::Result<UnitRef> {
        let kind = class_kind(class)?;
        let mut unit = Unit::new_generated_blank(
            entity_group::next_id(),
            class,
            kind,
            crate::content::unit_types::UnitTypes::ALPHA,
            self.world,
        );
        if let Some(id) = saved_id {
            entity_group::check_next_id(id);
            unit.set_id(id);
        }
        let reference = unit.unit_ref();
        self.units.retain_removed_with_controller(unit, None);
        let mut input = Reads::new(input);
        let revision = input.read_i16()?;
        self.read_unit_fields(
            &reference,
            class,
            &mut input,
            entity_schema::fields(class, revision)?.iter().copied(),
            UnitRead::Save,
        )?;
        finish_unit_read(
            self.world,
            self.units,
            self.frame,
            self.time,
            &reference,
            UnitRead::Save,
        )?;
        Ok(reference)
    }

    /// The class/revision and the network layout select different field lists.
    /// TypeIO mutators and object lookup operate on the same canonical body.
    pub(super) fn read_unit_fields(
        &mut self,
        reference: &UnitRef,
        class: u8,
        input: &mut Reads<&mut dyn Read>,
        fields: impl IntoIterator<Item = Field>,
        stream: UnitRead,
    ) -> io::Result<()> {
        let local = stream.local(
            self.units.resolve_ref(self.world, reference, None),
            self.frame,
        );
        for field in fields {
            let unit = self.units.resolve_ref_mut(self.world, reference, None);
            match field {
                Field::Abilities => {
                    let count = type_io::array_length(input.read_i8()? as i32)?;
                    if count == unit.abilities.len() {
                        for ability in &mut unit.abilities {
                            ability.data_mut().data = input.read_f32()?;
                        }
                    } else {
                        let mut abilities = Vec::with_capacity(count);
                        for _ in 0..count {
                            let mut ability = Ability::EmptyData(EmptyDataAbility::default());
                            ability.data_mut().data = input.read_f32()?;
                            abilities.push(ability);
                        }
                        unit.abilities = abilities;
                    }
                }
                Field::AimX => unit.aim_x = input.read_f32()?,
                Field::AimY => unit.aim_y = input.read_f32()?,
                Field::Ammo | Field::Armor => {
                    input.read_f32()?;
                }
                Field::BaseRotation | Field::Rotation | Field::X | Field::Y
                    if matches!(stream, UnitRead::Sync { .. }) =>
                {
                    super::entity_sync::read_position_field(unit, field, local, input)?;
                }
                Field::BaseRotation => unit.base_rotation = input.read_f32()?,
                Field::Building => {
                    let building = self.world.current_build_ref(input.read_i32()?);
                    let unit = self.units.resolve_ref_mut(self.world, reference, None);
                    if class == 49 {
                        unit.target_dummy_building = building;
                    } else {
                        unit.tether_building = building;
                    }
                }
                Field::Controller => self.read_controller(reference, input)?,
                Field::Deactivated => {
                    input.read_bool()?;
                }
                Field::Elevation => {
                    let elevation = input.read_f32()?;
                    if !local {
                        unit.elevation = elevation;
                    }
                }
                Field::Flag => unit.flag = input.read_f64()?,
                Field::Health => unit.health_comp.health = input.read_f32()?,
                Field::IsShooting => unit.is_shooting = input.read_bool()?,
                Field::Lifetime => unit.lifetime = input.read_f32()?,
                Field::MineTile => {
                    let tile = self.world.tile_at(input.read_i32()?).map(|tile| tile.pos());
                    if !local {
                        self.units.resolve_ref_mut(self.world, reference, None).mine_tile = tile;
                    }
                }
                Field::Mounts => {
                    let count = input.read_i8()?;
                    if local {
                        // The non-mutator readMounts skips signed count * 9.
                        if count > 0 {
                            input.skip_bytes(count as usize * 9)?;
                        }
                    } else {
                        for i in 0..count {
                            let flags = input.read_u8()?;
                            let x = input.read_f32()?;
                            let y = input.read_f32()?;
                            if let Some(handle) = unit.mounts.get(i as usize) {
                                let mut mount = handle.borrow_mut();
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
                    let old = std::mem::take(&mut unit.payloads);
                    for payload in old {
                        self.units.retire_payload(self.world, payload);
                    }
                    for _ in 0..count {
                        if let Some(payload) = self.read_payload(input)? {
                            self.units
                                .resolve_ref_mut(self.world, reference, None)
                                .payloads
                                .push(payload);
                        }
                    }
                }
                Field::Plans => {
                    let content = type_io::ObjectContent::new(
                        self.world, self.registry, self.weathers, self.frame.services,
                    );
                    let plans = match stream {
                        UnitRead::Save => type_io::read_plans_queue(
                            input, self.world, self.units, self.header, &content,
                        )?,
                        UnitRead::Sync { .. } => type_io::read_plans_queue_net(
                            input, self.world, self.units, &content,
                        )?,
                    };
                    if !local {
                        self.units.resolve_ref_mut(self.world, reference, None).plans =
                            plans.unwrap_or_else(BuildPlanQueue::null);
                    }
                }
                Field::Rotation => unit.rotation = input.read_f32()?,
                Field::Shield => unit.shield_comp.shield = input.read_f32()?,
                Field::SpawnedByCore => unit.spawned_by_core = input.read_bool()?,
                Field::Stack => {
                    let mut stack = type_io::read_items(input)?;
                    stack.item = self.header
                        .map_id(self.registry, ContentType::Item, stack.item)
                        .unwrap_or(-1);
                    unit.stack = stack;
                }
                Field::Statuses => {
                    let count = input.read_i32()?;
                    unit.statuses.clear();
                    for _ in 0..count {
                        let status = self.read_status(input)?;
                        self.units
                            .resolve_ref_mut(self.world, reference, None)
                            .statuses
                            .push(status.into_ref());
                    }
                }
                Field::Team => unit.team = input.read_u8()?,
                Field::Time => unit.time = input.read_f32()?,
                Field::Type => {
                    unit.type_id = self.header
                        .map_id(self.registry, ContentType::Unit, input.read_i16()?)
                        .unwrap_or(-1);
                }
                Field::UpdateBuilding => {
                    let value = input.read_bool()?;
                    if !local {
                        unit.update_building = value;
                    }
                }
                Field::Vel => {
                    let vel = type_io::read_vec2(input)?;
                    if !local {
                        unit.vel = vel;
                    }
                }
                Field::X => unit.x = input.read_f32()?,
                Field::Y => unit.y = input.read_f32()?,
            }
        }
        Ok(())
    }

    pub fn read_payload(&mut self, input: &mut dyn Read) -> io::Result<Option<Payload>> {
        let mut input = Reads::new(input);
        if !input.read_bool()? {
            return Ok(None);
        }
        Ok(Some(match input.read_u8()? {
            0 => {
                let class = input.read_u8()?;
                let reference = self.read_unit(&mut input, class, None)?;
                let controller = self.units.take_controller_ref(self.world, &reference);
                let (unit, _) = self.units.take_group_unit(&reference);
                let mut payload = UnitPayload::new(unit);
                payload.controller_state = controller;
                Payload::Unit(payload)
            }
            1 => {
                let block = self.required(ContentType::Block, input.read_i16()?)?;
                Payload::Build(super::building_save::read_payload(self, &mut input, block)?)
            }
            kind => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unknown payload type {kind}"),
                ));
            }
        }))
    }

    fn unbound_ai_base(&mut self, id: EntityId) -> AIController {
        let mut base = AIController::new(id, self.time, &mut self.world.rng);
        // AIController's source constructor resets timers but has no unit yet.
        base.unit_id = None;
        base
    }

    /// TypeIO.readController's mutator overload. Existing CommandAI/LogicAI objects
    /// are retained; Player lookup only uses actual Groups.player membership.
    fn read_controller(
        &mut self,
        reference: &UnitRef,
        input: &mut Reads<&mut dyn Read>,
    ) -> io::Result<()> {
        let unit = self.units.resolve_ref(self.world, reference, None);
        let id = unit.id;
        let previous_kind = unit.controller.clone();
        let mut controller = self.units.take_controller_ref(self.world, reference);
        let mut replacement = None;
        let mut replace = false;
        let result = (|| -> io::Result<UnitControllerKind> {
            Ok(match input.read_i8()? {
                0 => {
                    if let Some(player) = self.frame.players.player_group.get_by_id(input.read_i32()?) {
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
                    let building = self.world.current_build_ref(input.read_i32()?);
                    if !matches!(controller.as_deref(), Some(ControllerState::Logic(_))) {
                        replace = true;
                        replacement = Some(Box::new(ControllerState::Logic(LogicAI::new(
                            self.unbound_ai_base(id),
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
                            CommandAI::new_uninitialized(self.unbound_ai_base(id)),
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
                            self.world
                                .current_build_ref(input.read_i32()?)
                                .map(CommandTarget::Building)
                        } else {
                            ai.read_attack_target = input.read_i32()?;
                            self.units
                                .unit_ref(ai.read_attack_target)
                                .map(CommandTarget::Unit)
                        }
                    } else {
                        None
                    };
                    if tag >= 6 {
                        let command = input.read_i8()?;
                        ai.command = Some(
                            self.map(ContentType::UnitCommand, command as ContentId)
                                .unwrap_or(UnitCommand::MOVE),
                        );
                    }
                    if tag >= 7 {
                        ai.command_queue.clear();
                        let count = input.read_u8()?;
                        for _ in 0..count {
                            match input.read_i8()? {
                                0 => {
                                    if let Some(building) =
                                        self.world.current_build_ref(input.read_i32()?)
                                    {
                                        ai.command_queue.push(CommandPosition::Target(
                                            CommandTarget::Building(building),
                                        ));
                                    }
                                }
                                1 => {
                                    if let Some(unit) = self.units.unit_ref(input.read_i32()?) {
                                        ai.command_queue
                                            .push(CommandPosition::Target(CommandTarget::Unit(unit)));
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
                        let id = input.read_u8()?;
                        let stance = if id == 255
                            || id as usize >= self.registry.count(ContentType::UnitStance)
                        {
                            UnitStance::STOP
                        } else {
                            self.required(ContentType::UnitStance, id as ContentId)?
                        };
                        ai.set_stance(&self.world.unit_stances.all[stance as usize]);
                    }
                    UnitControllerKind::Command
                }
                5 => {
                    if !matches!(controller.as_deref(), Some(ControllerState::Assembler(_))) {
                        replace = true;
                        replacement = Some(Box::new(ControllerState::Assembler(AssemblerAI::new(
                            self.unbound_ai_base(id),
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
                            self.unbound_ai_base(id),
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
            self.units
                .put_controller_ref(self.world, reference, controller);
        }
        let kind = result?;
        self.units
            .resolve_ref_mut(self.world, reference, None)
            .controller = kind;
        Ok(())
    }

    pub fn read_status(&self, input: &mut Reads<&mut dyn Read>) -> io::Result<StatusEntry> {
        let effect = self.required(ContentType::Status, input.read_i16()?)?;
        let mut status = StatusEntry {
            effect,
            time: input.read_f32()?,
            ..StatusEntry::default()
        };
        if self.units.status_effects[effect as usize].dynamic {
            let flags = input.read_u8()?;
            for (bit, field) in [
                &mut status.damage_multiplier,
                &mut status.health_multiplier,
                &mut status.speed_multiplier,
                &mut status.reload_multiplier,
                &mut status.build_speed_multiplier,
                &mut status.drag_multiplier,
                &mut status.armor_override,
            ]
            .into_iter()
            .enumerate()
            {
                if flags & (1 << bit) != 0 {
                    *field = input.read_f32()?;
                }
            }
        }
        Ok(status)
    }
}
pub fn write_status<W: Write>(
    out: &mut Writes<W>,
    status: &StatusEntry,
    dynamic: bool,
) -> io::Result<()> {
    out.write_i16(status.effect)?;
    out.write_f32(status.time)?;
    if dynamic {
        let values = [
            status.damage_multiplier,
            status.health_multiplier,
            status.speed_multiplier,
            status.reload_multiplier,
            status.build_speed_multiplier,
            status.drag_multiplier,
            status.armor_override,
        ];
        let mut flags = 0;
        for (i, value) in values.iter().enumerate() {
            if (i == 6 && *value >= 0.0) || (i != 6 && *value != 1.0) {
                flags |= 1 << i;
            }
        }
        out.write_u8(flags)?;
        for (i, value) in values.iter().enumerate() {
            if flags & (1 << i) != 0 {
                out.write_f32(*value)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn with_test_services<T>(
    registry: &ContentRegistry,
    read: impl FnOnce(&mut RuntimeServices<'_>) -> io::Result<T>,
) -> io::Result<T> {
    use crate::{
        arc::settings::Settings,
        core::{net_server::NetServer, runtime_context::RuntimePlayerUnitResolver},
        game::Universe,
        net::{Net, administration::Administration},
        service::AchievementContext,
    };
    let mut settings = Settings::new();
    read(&mut RuntimeServices {
        announcements: None,
        announcement_text: None,
        events: Default::default(),
        script_runtime: None,
        script_bundle: None,
        net: &mut Net::default(),
        net_server: &mut NetServer::new(Administration::load(&settings).unwrap(), false),
        net_client: None,
        planets: &mut [],
        presets: &[],
        universe: &mut Universe::new(&settings, 0),
        registry,
        settings: &mut settings,
        service: None,
        achievement: AchievementContext {
            console_shown: false,
            username: "",
        },
        regions: None,
        blocks: None,
        fog_renderer: None,
        minimap: None,
        player_units: &mut RuntimePlayerUnitResolver::new(),
        local_player_id: None,
        command_selection: None,
        headless: true,
        effect_viewport: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::math::{Rand, Vec2},
        content::Blocks,
        game::team::SHARDED,
        world::{Block, BlockClass, BlockStore, Building},
    };

    #[test]
    fn loaded_crawl_and_naval_units_bind_saved_controllers_before_add() -> io::Result<()> {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        for id in 1..=Blocks::WATER {
            blocks.declare(Block::new(id, format!("block-{id}")), BlockClass::Block);
        }
        let mut logic = Logic::new(World::new(blocks, 0, 0), vec![], 1);
        let world = &mut logic.world;
        world.resize(1, 1);
        let processor = Building::new(world.block(1), SHARDED, (0, 0), 0);
        let owner = processor.object_ref();
        world.tiles.getn_mut(0, 0).build = Some(owner.clone());
        world.buildings.insert(processor.id, processor);

        // The saved class, not the remapped type's current constructor, selects movement.
        let mut registry = ContentRegistry::new();
        registry.register(ContentType::Unit, "unit").unwrap();
        registry.register(ContentType::UnitCommand, "move").unwrap();
        registry
            .register(ContentType::UnitCommand, "repair")
            .unwrap();
        let def = UnitType::new(0, "unit");
        let mut unit = Unit::new(7, &def, SHARDED);
        let mut source = Rand::new(1);
        let mut runtime = crate::ai::types::AiRuntime::default();
        let command = runtime.command_mut(&mut unit, &def, 0.0, &mut source);
        command.command = Some(UnitCommand::REPAIR);
        command.target_pos = Some(Vec2::new(8.0, 16.0));
        let writer = EntityWriter {
            world,
            units: &logic.units,
            registry: &registry,
            fog: false,
        };
        let mut bytes = Vec::new();
        unit.generated_class = Some(46);
        writer.write_unit(&mut bytes, &unit, runtime.controllers.get(&unit.id))?;
        let mut ship = Unit::new(8, &def, SHARDED);
        ship.generated_class = Some(20);
        runtime.logic_mut(&mut ship, owner.clone(), 0.0, &mut source);
        let mut payload = UnitPayload::new(ship);
        payload.controller_state = runtime.controllers.remove(&8).map(Box::new);
        writer.write_payload(&mut bytes, Some(&Payload::Unit(payload)))?;

        logic.units.unit_types.insert(0, def.into());
        let mut input = bytes.as_slice();
        let header = ContentHeader {
            entries: vec![],
            mapped: None,
        };
        logic.world.rng = Rand::new(42);
        logic.time.time = 20.0;
        let (loaded, payload) = with_test_services(&registry, |services| {
            with_entity_reader(&mut logic, &registry, &header, services, |reader| {
                Ok((
                    reader.read_unit(&mut input, 46, Some(17))?,
                    reader.read_payload(&mut input)?,
                ))
            })
        })?;
        let mut expected = Rand::new(42);
        let unit = logic.units.resolve_ref(&logic.world, &loaded, None);
        let Some(ControllerState::Command(ai)) = logic.units.controller_ref(&logic.world, &loaded)
        else {
            panic!("saved CommandAI must survive afterRead")
        };
        assert_eq!(
            unit.crawl.as_ref().unwrap().crawl_time,
            expected.random_max(100.0)
        );
        assert_eq!(unit.resupply_time, expected.random_max(10.0));
        assert_eq!(
            ai.base.timers,
            AIController::new(17, 20.0, &mut expected).timers
        );
        assert_eq!(ai.base.bound_object, Some(unit.object_id));
        assert_eq!(ai.base.unit_id, Some(17));
        assert_eq!(ai.command, Some(UnitCommand::REPAIR));
        assert_eq!(ai.last_target_pos, Some(Vec2::new(8.0, 16.0)));

        let Some(Payload::Unit(payload)) = payload else {
            panic!("saved naval payload must remain a unit")
        };
        let Some(ControllerState::Logic(ai)) = payload.controller_state.as_deref() else {
            panic!("saved LogicAI must survive afterRead")
        };
        let unit = payload.unit;
        let water = unit.water_move.as_ref().unwrap();
        assert_eq!((water.tleft.length, water.tright.length), (1, 1));
        assert_eq!(unit.resupply_time, expected.random_max(10.0));
        assert_eq!(
            ai.base.timers,
            AIController::new(unit.id, 20.0, &mut expected).timers
        );
        assert_eq!(ai.base.bound_object, Some(unit.object_id));
        assert_eq!(ai.base.unit_id, Some(unit.id));
        assert_eq!(ai.controller, Some(owner));
        assert_eq!(logic.world.rng, expected);
        Ok(())
    }
}
