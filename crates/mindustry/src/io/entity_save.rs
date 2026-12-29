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
            ControllerState,
            command_ai::{CommandAI, CommandPosition},
            command_target::CommandTarget,
        },
        unit_command::UnitCommand,
    },
    arc::math::Vec2,
    content::ContentRegistry,
    core::{
        Logic, World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    ctype::ContentType,
    entities::{
        UnitWorld, entity_pool::EntityHandle,
        comp::unit_comp::Unit,
        units::{
            BuildPlanQueue, StatusEntry, ai_controller::AIController,
            unit_controller::UnitControllerKind,
        },
    },
    type_::{ControllerFactory, ItemStack, UnitEntityKind, UnitType},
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
    logic.with_frame(services, |world, units, _, frame| {
        read(&mut EntityReader {
            world,
            units,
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
        for field in entity_schema::fields(class, revision)? {
            match field {
                Field::Abilities => {
                    out.write_u8(unit.abilities.len() as u8)?;
                    for ability in &unit.abilities {
                        out.write_f32(ability.data().data)?;
                    }
                }
                Field::Ammo => out.write_f32(unit.ammo)?,
                Field::Armor => out.write_f32(unit.shield_comp.armor)?,
                Field::BaseRotation => out.write_f32(unit.base_rotation)?,
                Field::Building => {
                    let reference = if class == 49 {
                        unit.target_dummy_building.as_ref()
                    } else {
                        unit.tether_building.as_ref()
                    };
                    out.write_i32(
                        reference.map_or(-1, |reference| self.building_position(reference, scope)),
                    )?;
                }
                Field::Controller => {
                    self.write_controller_scoped(&mut out, unit, controller, scope)?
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
                    for mount in &unit.mounts {
                        out.write_u8(u8::from(mount.shoot) | u8::from(mount.rotate) << 1)?;
                        out.write_f32(mount.aim_x)?;
                        out.write_f32(mount.aim_y)?;
                    }
                }
                Field::Payloads => {
                    out.write_i32(unit.payloads.len() as i32)?;
                    for payload in &unit.payloads {
                        self.write_payload_scoped(&mut out, Some(payload), scope)?;
                    }
                }
                Field::Plans => {
                    if let Some(plans) = unit.plans.as_option() {
                        out.write_i32(plans.len() as i32)?;
                        for plan in plans {
                            type_io::write_plan(&mut out, &plan.borrow(), &|reference| {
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
                Field::Stack => type_io::write_items(&mut out, &unit.stack)?,
                Field::Statuses => {
                    out.write_i32(unit.statuses.len() as i32)?;
                    for status in &unit.statuses {
                        write_status(
                            &mut out,
                            status,
                            self.units.status_effect(status.effect).dynamic,
                        )?;
                    }
                }
                Field::Team => out.write_u8(unit.team)?,
                Field::Time => out.write_f32(unit.time)?,
                Field::Type => out.write_i16(unit.type_id)?,
                Field::UpdateBuilding => out.write_bool(unit.update_building)?,
                Field::Vel => type_io::write_vec2(&mut out, Some(unit.vel))?,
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

struct UnitFields {
    abilities: Vec<f32>,
    base_rotation: f32,
    building: i32,
    controller: SavedController,
    elevation: f32,
    flag: f64,
    health: f32,
    is_shooting: bool,
    lifetime: f32,
    mine_tile: i32,
    payloads: Vec<Payload>,
    plans: BuildPlanQueue,
    rotation: f32,
    shield: f32,
    spawned_by_core: bool,
    stack: ItemStack,
    statuses: Vec<StatusEntry>,
    team: u8,
    time: f32,
    type_id: ContentId,
    update_building: bool,
    vel: Vec2,
    x: f32,
    y: f32,
}
impl Default for UnitFields {
    fn default() -> Self {
        Self {
            abilities: Vec::new(),
            base_rotation: 0.0,
            building: -1,
            controller: SavedController::Other,
            elevation: 0.0,
            flag: 0.0,
            health: 0.0,
            is_shooting: false,
            lifetime: 0.0,
            mine_tile: -1,
            payloads: Vec::new(),
            plans: BuildPlanQueue::new(),
            rotation: 0.0,
            shield: 0.0,
            spawned_by_core: false,
            stack: ItemStack::new(-1, 0),
            statuses: Vec::new(),
            team: 0,
            time: 0.0,
            type_id: -1,
            update_building: true,
            vel: Vec2::ZERO,
            x: 0.0,
            y: 0.0,
        }
    }
}
// Temporary controller fields exist until type (late in Java's sorted schema) is read.
// Entity references bind at their read boundary, before the controller is restored.
enum SavedController {
    Other,
    Discarded(AIController),
    Player(EntityHandle),
    Logic(AIController, Option<BuildingRef>),
    Command {
        base: AIController,
        target: Option<Vec2>,
        attack: Option<CommandTarget>,
        read_attack_target: i32,
        command: Option<ContentId>,
        queue: Vec<CommandPosition>,
        stances: Vec<ContentId>,
    },
}
impl EntityReader<'_, '_, '_> {
    pub fn read_unit(
        &mut self,
        input: &mut dyn Read,
        class: u8,
        id: EntityId,
    ) -> io::Result<(Unit, Option<ControllerState>)> {
        // Generated constructor order: crawlTime, resupplyTime, then readController timers.
        let kind = class_kind(class)?;
        let movement = Unit::new_move_components(kind, &self.world.blocks, &mut self.world.rng);
        let resupply_time = self.world.rng.random_max(10.0);
        let mut input = Reads::new(input);
        let revision = input.read_i16()?;
        let mut value = UnitFields::default();
        for field in entity_schema::fields(class, revision)? {
            match field {
                Field::Abilities => {
                    for _ in 0..type_io::array_length(input.read_i8()? as i32)? {
                        value.abilities.push(input.read_f32()?);
                    }
                }
                Field::Ammo | Field::Armor => {
                    input.read_f32()?;
                }
                Field::BaseRotation => value.base_rotation = input.read_f32()?,
                Field::Building => value.building = input.read_i32()?,
                Field::Controller => value.controller = self.read_controller(&mut input, id)?,
                Field::Deactivated => {
                    input.read_bool()?;
                }
                Field::Elevation => value.elevation = input.read_f32()?,
                Field::Flag => value.flag = input.read_f64()?,
                Field::Health => value.health = input.read_f32()?,
                Field::IsShooting => value.is_shooting = input.read_bool()?,
                Field::Lifetime => value.lifetime = input.read_f32()?,
                Field::MineTile => value.mine_tile = input.read_i32()?,
                // Fresh generated entities have no mounts before UnitComp.afterRead/setType.
                Field::Mounts => {
                    for _ in 0..input.read_i8()? {
                        input.read_u8()?;
                        input.read_f32()?;
                        input.read_f32()?;
                    }
                }
                Field::Payloads => {
                    for _ in 0..type_io::array_length(input.read_i32()?)? {
                        if let Some(payload) = self.read_payload(&mut input)? {
                            value.payloads.push(payload);
                        }
                    }
                }
                Field::Plans => {
                    value.plans = type_io::read_plans_queue(
                        &mut input,
                        self.world,
                        self.units,
                        self.header,
                        self.registry,
                    )?
                    .unwrap_or_else(BuildPlanQueue::null);
                }
                Field::Rotation => value.rotation = input.read_f32()?,
                Field::Shield => value.shield = input.read_f32()?,
                Field::SpawnedByCore => value.spawned_by_core = input.read_bool()?,
                Field::Stack => {
                    value.stack = type_io::read_items(&mut input)?;
                    value.stack.item = self.map(ContentType::Item, value.stack.item).unwrap_or(-1);
                }
                Field::Statuses => {
                    for _ in 0..type_io::array_length(input.read_i32()?)? {
                        value.statuses.push(self.read_status(&mut input)?);
                    }
                }
                Field::Team => value.team = input.read_u8()?,
                Field::Time => value.time = input.read_f32()?,
                Field::Type => {
                    value.type_id = self.required(ContentType::Unit, input.read_i16()?)?
                }
                Field::UpdateBuilding => value.update_building = input.read_bool()?,
                Field::Vel => value.vel = type_io::read_vec2(&mut input)?,
                Field::X => value.x = input.read_f32()?,
                Field::Y => value.y = input.read_f32()?,
            }
        }
        let def = self
            .units
            .unit_types
            .get(&value.type_id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!(
                        "saved unit type {} has no runtime definition",
                        value.type_id
                    ),
                )
            })?
            .clone();
        let mut unit = Unit::new_loaded(id, &def, value.team, kind);
        (unit.crawl, unit.water_move) = movement;
        unit.generated_class = Some(class);
        unit.resupply_time = resupply_time;
        unit.base_rotation = value.base_rotation;
        unit.elevation = value.elevation;
        unit.flag = value.flag;
        unit.health_comp.health = value.health;
        unit.is_shooting = value.is_shooting;
        unit.lifetime = value.lifetime;
        unit.mine_tile = self
            .world
            .tiles
            .getp(value.mine_tile)
            .map(|tile| tile.pos());
        unit.payloads = value.payloads;
        unit.plans = value.plans;
        unit.rotation = value.rotation;
        unit.shield_comp.shield = value.shield;
        unit.spawned_by_core = value.spawned_by_core;
        unit.stack = value.stack;
        unit.statuses = value.statuses;
        unit.time = value.time;
        unit.update_building = value.update_building;
        unit.vel = value.vel;
        unit.x = value.x;
        unit.y = value.y;
        for (ability, data) in unit.abilities.iter_mut().zip(value.abilities) {
            ability.data_mut().data = data;
        }
        if class == 49 {
            unit.target_dummy_building = self
                .world
                .build_at(value.building)
                .map(|build| build.object_ref());
        }
        if class == 36 {
            unit.tether_building = self
                .world
                .build_at(value.building)
                .map(|build| build.object_ref());
        }
        unit.after_read(&def);
        unit.rule_health_multiplier = self.frame.state.rules.unit_health(unit.team);
        self.restore_controller(unit, &def, value.controller)
    }
    pub fn read_payload(&mut self, input: &mut dyn Read) -> io::Result<Option<Payload>> {
        let mut input = Reads::new(input);
        if !input.read_bool()? {
            return Ok(None);
        }
        Ok(Some(match input.read_u8()? {
            0 => {
                let class = input.read_u8()?;
                let (unit, controller) =
                    self.read_unit(&mut input, class, crate::entities::entity_group::next_id())?;
                let mut payload = UnitPayload::new(unit);
                payload.controller_state = controller.map(Box::new);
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
    fn read_controller(
        &mut self,
        input: &mut Reads<&mut dyn Read>,
        id: EntityId,
    ) -> io::Result<SavedController> {
        Ok(match input.read_u8()? {
            0 => self
                .frame
                .players
                .player_group
                .get_by_id(input.read_i32()?)
                .map_or(SavedController::Other, SavedController::Player),
            1 => {
                input.read_i32()?;
                SavedController::Other
            }
            3 => {
                let building = self.world.build_at(input.read_i32()?).map(|b| b.object_ref());
                SavedController::Logic(AIController::new(id, self.time, &mut self.world.rng), building)
            }
            5 => SavedController::Discarded(AIController::new(id, self.time, &mut self.world.rng)),
            tag @ (4 | 6 | 7 | 8 | 9) => {
                let base = AIController::new(id, self.time, &mut self.world.rng);
                let has_attack = input.read_bool()?;
                let has_pos = input.read_bool()?;
                let target = if has_pos {
                    Some(type_io::read_vec2(input)?)
                } else {
                    None
                };
                let mut read_attack_target = -1;
                let attack = if has_attack {
                    if input.read_u8()? == 1 {
                        self.world
                            .build_at(input.read_i32()?)
                            .map(|build| CommandTarget::Building(build.reference.clone()))
                    } else {
                        read_attack_target = input.read_i32()?;
                        self.units
                            .unit_ref(read_attack_target)
                            .map(CommandTarget::Unit)
                    }
                } else {
                    None
                };
                let command = if tag >= 6 {
                    let id = input.read_i8()?;
                    Some(
                        self.map(ContentType::UnitCommand, id as i16)
                            .unwrap_or(UnitCommand::MOVE),
                    )
                } else {
                    None
                };
                let mut queue = Vec::new();
                if tag >= 7 {
                    for _ in 0..input.read_u8()? {
                        match input.read_u8()? {
                            0 => {
                                if let Some(build) = self.world.build_at(input.read_i32()?) {
                                    queue.push(CommandPosition::Target(CommandTarget::Building(
                                        build.reference.clone(),
                                    )));
                                }
                            }
                            1 => {
                                if let Some(unit) = self.units.unit_ref(input.read_i32()?) {
                                    queue.push(CommandPosition::Target(CommandTarget::Unit(unit)));
                                }
                            }
                            2 => queue.push(CommandPosition::Position(type_io::read_vec2(input)?)),
                            _ => {}
                        }
                    }
                }
                let count = if tag == 8 {
                    1
                } else if tag == 9 {
                    input.read_u8()?
                } else {
                    0
                };
                let mut stances = Vec::new();
                for _ in 0..count {
                    let id = input.read_u8()?;
                    stances.push(
                        if id == 255 || id as usize >= self.registry.count(ContentType::UnitStance)
                        {
                            0
                        } else {
                            self.map(ContentType::UnitStance, id as i16).unwrap_or(0)
                        },
                    );
                }
                SavedController::Command {
                    base,
                    target,
                    attack,
                    read_attack_target,
                    command,
                    queue,
                    stances,
                }
            }
            _ => SavedController::Discarded(AIController::new(id, self.time, &mut self.world.rng)),
        })
    }
    fn restore_controller(
        &mut self,
        mut unit: Unit,
        def: &UnitType,
        saved: SavedController,
    ) -> io::Result<(Unit, Option<ControllerState>)> {
        let mut controller = match saved {
            SavedController::Player(player) => {
                // The player sees this exact Unit before its group insertion.
                // UnitChangeEvent can itself assign a keepState controller.
                unit.controller = UnitControllerKind::Player(player.clone());
                let reference = unit.unit_ref();
                self.units.retain_removed_with_controller(unit, None);
                self.frame.set_player_unit(
                    self.world,
                    self.units,
                    &player,
                    Some(reference.clone()),
                )?;
                let controller = self.units.take_controller_ref(self.world, &reference);
                (unit, _) = self.units.take_group_unit(&reference);
                unit.local = false;
                controller.map(|state| *state)
            }
            SavedController::Command {
                base,
                target,
                attack,
                read_attack_target,
                command,
                queue,
                stances,
            } => {
                let mut ai = CommandAI::new_uninitialized(base);
                ai.target_pos = target;
                ai.setup_last_pos();
                ai.command = command;
                ai.command_queue = queue;
                ai.attack_target = attack;
                ai.read_attack_target = read_attack_target;
                for id in stances {
                    ai.set_stance(&self.world.unit_stances.all[id as usize]);
                }
                unit.controller = UnitControllerKind::Command;
                let mut state = ControllerState::Command(ai);
                state.bind_sync_unit(&unit, def, &self.frame.state.rules);
                Some(state)
            }
            SavedController::Logic(base, building) => {
                let mut ai = crate::ai::types::LogicAI::new(base);
                ai.controller = building;
                unit.controller = UnitControllerKind::Logic(ai.controller.clone());
                let mut state = ControllerState::Logic(ai);
                state.bind_sync_unit(&unit, def, &self.frame.state.rules);
                Some(state)
            }
            SavedController::Discarded(_base) => None,
            // A missing Player or removed formation leaves the field null.
            // setType installs its factory before the keepState check below.
            SavedController::Other => Some(self.create_controller(&mut unit)?),
        };
        if !matches!(controller, Some(ControllerState::Command(_) | ControllerState::Logic(_))) {
            controller = Some(self.create_controller(&mut unit)?);
        }
        Ok((unit, controller))
    }
    fn create_controller(&mut self, unit: &mut Unit) -> io::Result<ControllerState> {
        let definition = self.units.unit_type(unit.type_id);
        crate::ai::types::AiRuntime::loaded_controller(
            unit,
            definition,
            &self.frame.state.rules,
            self.time,
            &mut self.world.rng,
        )
        .map_err(|error| io::Error::new(io::ErrorKind::Unsupported, error.to_string()))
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
        arc::math::Rand,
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
                Ok((reader.read_unit(&mut input, 46, 17)?, reader.read_payload(&mut input)?))
            })
        })?;
        let mut expected = Rand::new(42);
        let (unit, Some(ControllerState::Command(ai))) = loaded else {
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
