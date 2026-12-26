// Source: core/src/mindustry/io/TypeIO.java; generated EntityIO.java unit serializers.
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
        },
        unit_command::UnitCommand,
        unit_stance::UnitStances,
    },
    arc::math::{Rand, Vec2},
    content::ContentRegistry,
    core::World,
    ctype::ContentType,
    entities::{
        UnitWorld,
        comp::unit_comp::Unit,
        units::{
            BuildPlan, BuildPlanRef, StatusEntry, ai_controller::AIController,
            unit_controller::UnitControllerKind, weapon_mount::WeaponTargetId,
        },
    },
    type_::{ControllerFactory, ItemStack, UnitEntityKind, UnitType},
    world::blocks::payloads::{Payload, UnitPayload},
};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    rc::Rc,
};

pub struct EntityWriter<'a> {
    pub world: &'a World,
    pub units: &'a UnitWorld,
    pub registry: &'a ContentRegistry,
    pub stances: &'a UnitStances,
    pub fog: bool,
}
pub struct EntityReader<'a> {
    pub world: &'a World,
    pub units: &'a UnitWorld,
    pub registry: &'a ContentRegistry,
    pub header: &'a ContentHeader,
    pub stances: &'a UnitStances,
    pub random: &'a mut Rand,
    pub time: f32,
}
impl EntityReader<'_> {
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

impl EntityWriter<'_> {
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
                    let id = if class == 49 {
                        unit.target_dummy_building
                    } else {
                        unit.tether_building
                    };
                    out.write_i32(
                        id.and_then(|id| self.world.buildings.get(&id))
                            .map_or(-1, |b| b.tile),
                    )?;
                }
                Field::Controller => self.write_controller(&mut out, unit, controller)?,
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
                        self.write_payload(&mut out, Some(payload))?;
                    }
                }
                Field::Plans => {
                    out.write_i32(unit.plans.len() as i32)?;
                    for plan in &unit.plans {
                        write_plan(&mut out, &plan.borrow())?;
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
                            self.units.status_effects[status.effect as usize].dynamic,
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
    fn write_controller(
        &self,
        out: &mut Writes<&mut dyn Write>,
        unit: &Unit,
        state: Option<&ControllerState>,
    ) -> io::Result<()> {
        if let UnitControllerKind::Player(id) = unit.controller {
            out.write_u8(0)?;
            return out.write_i32(id);
        }
        if let Some(ControllerState::Logic(ai)) = state {
            if let Some(build) = ai.controller.and_then(|id| self.world.buildings.get(&id)) {
                out.write_u8(3)?;
                return out.write_i32(build.tile);
            }
        }
        if let Some(ControllerState::Command(ai)) = state {
            out.write_u8(9)?;
            out.write_bool(ai.attack_target.is_some())?;
            out.write_bool(ai.target_pos.is_some())?;
            if let Some(pos) = ai.target_pos {
                type_io::write_vec2(out, Some(pos))?;
            }
            if let Some(target) = ai.attack_target {
                match target {
                    WeaponTargetId::Building(id) => {
                        out.write_u8(1)?;
                        out.write_i32(self.world.buildings[&id].tile)?;
                    }
                    WeaponTargetId::Unit(id) => {
                        out.write_u8(0)?;
                        out.write_i32(id)?;
                    }
                    WeaponTargetId::Position { .. } | WeaponTargetId::Bullet(_) => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "CommandAI attack target is not a Building or Unit",
                        ));
                    }
                }
            }
            out.write_i8(ai.command.map_or(-1, |id| id as i8))?;
            out.write_u8(ai.command_queue.len() as u8)?;
            for entry in &ai.command_queue {
                match *entry {
                    CommandPosition::Target(WeaponTargetId::Building(id)) => {
                        out.write_u8(0)?;
                        out.write_i32(self.world.buildings[&id].tile)?;
                    }
                    CommandPosition::Target(WeaponTargetId::Unit(id)) => {
                        out.write_u8(1)?;
                        out.write_i32(id)?;
                    }
                    CommandPosition::Position(pos) => {
                        out.write_u8(2)?;
                        type_io::write_vec2(out, Some(pos))?;
                    }
                    CommandPosition::Target(
                        WeaponTargetId::Position { .. } | WeaponTargetId::Bullet(_),
                    ) => out.write_u8(3)?,
                }
            }
            let stances: Vec<_> = self
                .stances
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
        let mut out = Writes::new(output);
        out.write_bool(payload.is_some())?;
        match payload {
            None => Ok(()),
            Some(Payload::Unit(payload)) => {
                out.write_u8(0)?;
                out.write_u8(self.class_id(&payload.unit)?)?;
                self.write_unit(&mut out, &payload.unit, payload.controller_state.as_deref())
            }
            Some(Payload::Build(payload)) => {
                out.write_u8(1)?;
                out.write_i16(payload.build.block)?;
                super::building_save::write_payload(self, &mut out, payload)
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
    plans: VecDeque<BuildPlanRef>,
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
            plans: VecDeque::new(),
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
// Temporary wire values exist only until type (which occurs late in Java's sorted schema) is read.
enum SavedController {
    Other,
    Player(EntityId),
    Logic(i32),
    Assembler,
    Command {
        target: Option<Vec2>,
        attack: Option<(u8, i32)>,
        command: Option<ContentId>,
        queue: Vec<CommandPosition>,
        stances: Vec<ContentId>,
    },
}
impl EntityReader<'_> {
    pub fn read_unit(
        &mut self,
        input: &mut dyn Read,
        class: u8,
        id: EntityId,
    ) -> io::Result<(Unit, Option<ControllerState>)> {
        let resupply_time = self.random.random_max(10.0);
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
                Field::Controller => value.controller = self.read_controller(&mut input)?,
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
                    let len = input.read_i32()?;
                    for _ in 0..len {
                        if let Some(plan) = self.read_plan(&mut input)? {
                            value.plans.push_back(plan.into());
                        }
                    }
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
        let mut unit = Unit::new(id, &def, value.team);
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
            unit.target_dummy_building = self.world.build_at(value.building).map(|build| build.id);
        }
        if class == 36 {
            unit.tether_building = self.world.build_at(value.building).map(|build| build.id);
        }
        unit.after_read(&def);
        unit.rule_health_multiplier = self.units.rules.unit_health(unit.team);
        let controller = self.restore_controller(&mut unit, &def, value.controller)?;
        Ok((unit, controller))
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
    fn read_controller(&self, input: &mut Reads<&mut dyn Read>) -> io::Result<SavedController> {
        Ok(match input.read_u8()? {
            0 => SavedController::Player(input.read_i32()?),
            1 => {
                input.read_i32()?;
                SavedController::Other
            }
            3 => SavedController::Logic(input.read_i32()?),
            5 => SavedController::Assembler,
            tag @ (4 | 6 | 7 | 8 | 9) => {
                let has_attack = input.read_bool()?;
                let has_pos = input.read_bool()?;
                let target = if has_pos {
                    Some(type_io::read_vec2(input)?)
                } else {
                    None
                };
                let attack = if has_attack {
                    Some((input.read_u8()?, input.read_i32()?))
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
                                    queue.push(CommandPosition::Target(WeaponTargetId::Building(
                                        build.id,
                                    )));
                                }
                            }
                            1 => {
                                let id = input.read_i32()?;
                                if self.units.units.contains_key(&id) {
                                    queue.push(CommandPosition::Target(WeaponTargetId::Unit(id)));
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
                    target,
                    attack,
                    command,
                    queue,
                    stances,
                }
            }
            _ => SavedController::Other,
        })
    }
    fn restore_controller(
        &mut self,
        unit: &mut Unit,
        def: &UnitType,
        saved: SavedController,
    ) -> io::Result<Option<ControllerState>> {
        // UnitComp.afterRead resets non-keepState controllers to the type's normal factory.
        unit.controller =
            crate::entities::units::unit_controller::assign_kind(def, unit.team, &self.units.rules);
        Ok(match saved {
            SavedController::Command {
                target,
                attack,
                command,
                queue,
                stances,
            } => {
                let mut ai =
                    CommandAI::new(AIController::new(unit.id, self.time, self.random), def);
                ai.target_pos = target;
                ai.setup_last_pos();
                ai.command = command;
                ai.command_queue = queue;
                ai.init(def);
                if let Some((kind, id)) = attack {
                    if kind == 1 {
                        ai.attack_target = self
                            .world
                            .build_at(id)
                            .map(|build| WeaponTargetId::Building(build.id));
                    } else {
                        ai.read_attack_target = id;
                        ai.attack_target = self
                            .units
                            .units
                            .contains_key(&id)
                            .then_some(WeaponTargetId::Unit(id));
                    }
                }
                for id in stances {
                    ai.set_stance(&self.stances.all[id as usize]);
                }
                unit.controller = UnitControllerKind::Command;
                Some(ControllerState::Command(ai))
            }
            SavedController::Logic(pos) => {
                let mut ai = crate::ai::types::LogicAI::new(AIController::new(
                    unit.id,
                    self.time,
                    self.random,
                ));
                ai.controller = self.world.build_at(pos).map(|build| build.id);
                unit.controller = UnitControllerKind::Logic(ai.controller);
                Some(ControllerState::Logic(ai))
            }
            SavedController::Player(_) | SavedController::Assembler | SavedController::Other => {
                Some(
                    crate::ai::types::AiRuntime::loaded_controller(
                        unit,
                        def,
                        &self.units.rules,
                        self.time,
                        self.random,
                    )
                    .map_err(|error| {
                        io::Error::new(io::ErrorKind::Unsupported, error.to_string())
                    })?,
                )
            }
        })
    }
    fn read_plan(&self, input: &mut Reads<&mut dyn Read>) -> io::Result<Option<BuildPlan>> {
        let kind = input.read_u8()?;
        let pos = input.read_i32()?;
        // Matches TypeIO.readPlan's early return for plans outside the loaded world.
        let Some(tile) = self.world.tiles.getp(pos) else {
            return Ok(None);
        };
        let plan = if kind == 1 {
            BuildPlan::breaking(tile.x as i32, tile.y as i32, self.world)
        } else {
            let block = self.required(ContentType::Block, input.read_i16()?)?;
            let rotation = input.read_i8()? as i32;
            let has_config = input.read_u8()? == 1;
            let mut config = type_io::read_object_safe(input)?;
            self.header.map_object(self.registry, &mut config);
            type_io::resolve_object_entities(
                &mut config,
                &|position| self.world.build_at(position).is_some(),
                &|id| self.units.units.contains_key(&id),
            );
            BuildPlan::configured(
                tile.x as i32,
                tile.y as i32,
                rotation,
                &self.world.blocks[block as usize],
                (has_config && !matches!(config, type_io::Object::Null)).then_some(Rc::new(config)),
            )
        };
        Ok(Some(plan))
    }
    fn read_status(&self, input: &mut Reads<&mut dyn Read>) -> io::Result<StatusEntry> {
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
fn write_plan<W: Write>(out: &mut Writes<W>, plan: &BuildPlan) -> io::Result<()> {
    out.write_u8(u8::from(plan.breaking))?;
    out.write_i32(crate::arc::math::geom::Point2::pack(plan.x, plan.y))?;
    if !plan.breaking {
        out.write_i16(plan.block.unwrap())?;
        out.write_i8(plan.rotation as i8)?;
        out.write_u8(1)?;
        type_io::write_object(
            out,
            plan.config.as_deref().unwrap_or(&type_io::Object::Null),
        )?;
    }
    Ok(())
}
fn write_status<W: Write>(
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
