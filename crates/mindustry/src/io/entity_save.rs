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
            command_target::CommandTarget,
        },
        unit_command::UnitCommand,
    },
    arc::math::{Rand, Vec2},
    content::ContentRegistry,
    core::World,
    ctype::ContentType,
    entities::{
        UnitWorld,
        comp::unit_comp::Unit,
        units::{
            BuildPlan, BuildPlanRef, StatusEntry, StatusEntryRef, ai_controller::AIController,
            unit_controller::UnitControllerKind,
        },
    },
    type_::{ControllerFactory, UnitEntityKind, UnitType},
    world::{
        BuildingRef,
        blocks::payloads::{BuildPayload, BuildingOwnedState, Payload, PayloadRef, PayloadSeq, UnitPayload},
    },
};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
};

/// Borrowed definitions used by entity field writers; this is not an entity store.
pub trait EntityWriteUnits {
    fn resolve_unit_type(&self, reference: &crate::ctype::ContentRef) -> &UnitType;
    fn status_effect(&self, reference: &crate::type_::StatusEffectRef) -> &crate::type_::StatusEffect;
    fn unit<'a>(&'a self, world: &'a World, reference: &crate::entities::UnitRef) -> &'a Unit;
    fn building<'a>(
        &'a self,
        world: &'a World,
        reference: &crate::world::building_ref::BuildingRef,
    ) -> &'a crate::world::Building;
    fn controller<'a>(&'a self, world: &'a World, reference: &crate::entities::UnitRef, detached: Option<&'a Unit>) -> Option<&'a ControllerState>;
    fn building_owned_state<'a>(&'a self, world: &'a World, reference: &BuildingRef) -> Option<&'a BuildingOwnedState>;
}
impl EntityWriteUnits for UnitWorld {
    fn unit<'a>(&'a self, world: &'a World, reference: &crate::entities::UnitRef) -> &'a Unit {
        self.resolve_ref(world, reference, None)
    }
    fn resolve_unit_type(&self, reference: &crate::ctype::ContentRef) -> &UnitType {
        UnitWorld::resolve_unit_type(self, reference)
    }
    fn status_effect(&self, reference: &crate::type_::StatusEffectRef) -> &crate::type_::StatusEffect {
        self.status_effects.resolve(reference)
    }
    fn building<'a>(
        &'a self,
        world: &'a World,
        reference: &crate::world::building_ref::BuildingRef,
    ) -> &'a crate::world::Building {
        world.resolve_building_ref(self, reference, None)
    }
    fn controller<'a>(&'a self, world: &'a World, reference: &crate::entities::UnitRef, detached: Option<&'a Unit>) -> Option<&'a ControllerState> {
        self.controller_ref_with_detached(world, reference, detached)
    }
    fn building_owned_state<'a>(&'a self, world: &'a World, reference: &BuildingRef) -> Option<&'a BuildingOwnedState> {
        world.building_owned_state(reference)
    }
}
impl EntityWriteUnits for crate::entities::UnitCombatAccess<'_> {
    fn unit<'a>(&'a self, world: &'a World, reference: &crate::entities::UnitRef) -> &'a Unit {
        self.resolve_ref(world, reference, None)
    }
    fn resolve_unit_type(&self, reference: &crate::ctype::ContentRef) -> &UnitType {
        self.world.resolve_unit_type(reference)
    }
    fn status_effect(&self, reference: &crate::type_::StatusEffectRef) -> &crate::type_::StatusEffect {
        self.status_effects.resolve(reference)
    }
    fn building<'a>(
        &'a self,
        world: &'a World,
        reference: &crate::world::building_ref::BuildingRef,
    ) -> &'a crate::world::Building {
        world.resolve_building_ref(self.world, reference, None)
    }
    fn controller<'a>(&'a self, world: &'a World, reference: &crate::entities::UnitRef, detached: Option<&'a Unit>) -> Option<&'a ControllerState> {
        self.world.controller_ref_with_detached(world, reference, detached)
    }
    fn building_owned_state<'a>(&'a self, world: &'a World, reference: &BuildingRef) -> Option<&'a BuildingOwnedState> {
        world.building_owned_state(reference)
    }
}
/// The borrowed serialization root includes all original sibling and ancestor
/// payload bodies, including when this root is temporarily outside World.
#[derive(Clone, Copy)]
pub(crate) enum EntityWriteScope<'a> {
    Unit(&'a Unit),
    BuildingOwnedState(&'a BuildingOwnedState),
    Canonical,
}
pub struct EntityWriter<'a> {
    pub world: &'a World,
    pub units: &'a dyn EntityWriteUnits,
    pub registry: &'a ContentRegistry,
    pub fog: bool,
}
/// The original synchronous application services used by generated afterRead.
/// The reader borrows this same frame; no temporary PlayerWorld or queued event exists.
pub trait EntityReadLifecycle {
    fn rules(&self) -> &crate::game::RulesRef;
    fn tech_node(
        &self,
        blocks: &crate::world::BlockStore,
        team_entries: &crate::type_::TeamEntryStore,
        items: &crate::type_::ItemStore,
        liquids: &crate::type_::LiquidStore,
        units: &UnitWorld,
        key: crate::ctype::ContentKey,
    ) -> io::Result<Option<crate::content::TechNodeRef>>;
    fn player_controller(&self, id: EntityId) -> Option<crate::entities::entity_pool::EntityHandle>;
    fn bind_player_unit(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        player: &crate::entities::entity_pool::EntityHandle,
        unit: &mut Unit,
    ) -> io::Result<()>;
}
impl EntityReadLifecycle for crate::core::runtime_context::UnitFrameContext<'_, '_> {
    fn rules(&self) -> &crate::game::RulesRef { &self.state.rules }
    fn tech_node(
        &self,
        blocks: &crate::world::BlockStore,
        team_entries: &crate::type_::TeamEntryStore,
        items: &crate::type_::ItemStore,
        liquids: &crate::type_::LiquidStore,
        units: &UnitWorld,
        key: crate::ctype::ContentKey,
    ) -> io::Result<Option<crate::content::TechNodeRef>> {
        crate::content::runtime_context::read_tech_node_parts(
            blocks, team_entries, items, liquids, units, &self.weather.definitions,
            &*self.services.planets, self.services.presets, key,
        )
    }
    fn player_controller(&self, id: EntityId) -> Option<crate::entities::entity_pool::EntityHandle> {
        self.players.player_group.get_by_id(id)
    }
    fn bind_player_unit(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        player: &crate::entities::entity_pool::EntityHandle,
        unit: &mut Unit,
    ) -> io::Result<()> {
        self.set_player_unit_with_detached(world, units, combat, player, Some(unit.unit_ref()), Some(unit))
    }
}

pub struct EntityReader<'a> {
    pub world: &'a mut World,
    pub lifecycle: &'a mut dyn EntityReadLifecycle,
    /// Original graphs constructed while the reader borrows content immutably.
    /// The owning read entry transfers these bodies to World before returning.
    pub power_graphs: &'a mut Vec<crate::world::blocks::power::PowerGraph>,
    pub units: &'a mut UnitWorld,
    pub combat: &'a mut crate::entities::CombatWorld,
    pub registry: &'a ContentRegistry,
    pub header: &'a ContentHeader,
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
        if let EntityWriteScope::BuildingOwnedState(state) = scope {
            if state.build.reference == *reference {
                return state.build.pos();
            }
        }
        self.units.building(self.world, reference).pos()
    }
    pub fn class_id(&self, unit: &Unit) -> io::Result<u8> {
        match unit.generated_class {
            Some(class) => Ok(class),
            None => unit_class(self.units.resolve_unit_type(unit.type_ref())),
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
                        out.write_f32(ability.data().data.get())?;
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
                    out.write_i32(reference.map_or(-1, |reference| {
                        self.building_position(reference, scope)
                    }))?;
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
                    for reference in &unit.mounts {
                        let flags = {
                            let mount = reference.borrow();
                            u8::from(mount.shoot) | u8::from(mount.rotate) << 1
                        };
                        out.write_u8(flags)?;
                        let x = reference.borrow().aim_x;
                        out.write_f32(x)?;
                        let y = reference.borrow().aim_y;
                        out.write_f32(y)?;
                    }
                }
                Field::Payloads => {
                    out.write_i32(unit.payloads.len() as i32)?;
                    for payload in &unit.payloads {
                        self.write_payload_scoped(&mut out, Some(&payload), scope)?;
                    }
                }
                Field::Plans => {
                    out.write_i32(unit.plans.len() as i32)?;
                    for plan in &unit.plans {
                        type_io::write_plan(&mut out, &plan.borrow(), &|reference| {
                            self.building_position(reference, scope)
                        })?;
                    }
                }
                Field::Rotation => out.write_f32(unit.rotation)?,
                Field::Shield => out.write_f32(unit.shield_comp.shield)?,
                Field::SpawnedByCore => out.write_bool(unit.spawned_by_core)?,
                Field::Stack => type_io::write_items(&mut out, &unit.stack, |item| self.world.items.resolve(item).id())?,
                Field::Statuses => {
                    out.write_i32(unit.statuses.len() as i32)?;
                    for reference in &unit.statuses {
                        let status = reference.borrow();
                        write_status(
                            &mut out,
                            &status,
                            self.units.status_effect(status.effect.as_ref().unwrap()).dynamic,
                        )?;
                    }
                }
                Field::Team => out.write_u8(unit.team)?,
                Field::Time => out.write_f32(unit.time)?,
                Field::Type => out.write_i16(unit.type_ref.as_ref().map_or(-1, crate::ctype::ContentRef::id))?,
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
        if let UnitControllerKind::Player(id) = &unit.controller {
            out.write_u8(0)?;
            return out.write_i32(id.id());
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
                .filter(|stance| ai.stances.get(stance.id()))
                .collect();
            out.write_u8(stances.len() as u8)?;
            for stance in stances {
                out.write_u8(stance.id() as u8)?;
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
        payload: Option<&PayloadRef>,
    ) -> io::Result<()> {
        self.write_payload_scoped(output, payload, EntityWriteScope::Canonical)
    }
    pub(crate) fn write_payload_scoped(
        &self,
        output: &mut dyn Write,
        payload: Option<&PayloadRef>,
        scope: EntityWriteScope<'_>,
    ) -> io::Result<()> {
        let mut out = Writes::new(output);
        out.write_bool(payload.is_some())?;
        let Some(payload) = payload else { return Ok(()) };
        // Retain the selected original reference, not a borrow of its wrapper,
        // while recursively writing entity fields and nested payload wrappers.
        let (unit, building) = match &*payload.borrow() {
            Payload::Unit(payload) => (Some(payload.unit.clone()), None),
            Payload::Build(payload) => (None, Some(payload.build.clone())),
        };
        if let Some(reference) = unit {
            let unit = match scope {
                EntityWriteScope::Unit(unit) if unit.unit_ref() == reference => unit,
                _ => self.units.unit(self.world, &reference),
            };
            out.write_u8(0)?;
            out.write_u8(self.class_id(unit)?)?;
            self.write_unit_scoped(
                &mut out, unit, self.units.controller(self.world, &reference, Some(unit)), scope,
            )
        } else {
            let reference = building.unwrap();
            let building = match scope {
                EntityWriteScope::BuildingOwnedState(state) if state.build.reference == reference => &state.build,
                _ => self.units.building(self.world, &reference),
            };
            out.write_u8(1)?;
            out.write_i16(building.block.id())?;
            super::building_save::write_payload_scoped(self, &mut out, &reference, scope)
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
    payloads: PayloadSeq,
    plans: VecDeque<BuildPlanRef>,
    rotation: f32,
    shield: f32,
    spawned_by_core: bool,
    stack: Option<(Option<crate::ctype::ContentRef>, i32)>,
    statuses: Vec<StatusEntryRef>,
    team: u8,
    time: f32,
    type_ref: Option<crate::ctype::ContentRef>,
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
            payloads: PayloadSeq::default(),
            plans: VecDeque::new(),
            rotation: 0.0,
            shield: 0.0,
            spawned_by_core: false,
            stack: None,
            statuses: Vec::new(),
            team: 0,
            time: 0.0,
            type_ref: None,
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
    Player(Option<crate::entities::entity_pool::EntityHandle>),
    Logic(AIController, i32),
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
impl EntityReader<'_> {
    pub fn read_unit(
        &mut self,
        input: &mut dyn Read,
        class: u8,
        id: EntityId,
    ) -> io::Result<(Unit, Option<ControllerState>)> {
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
                    let len = input.read_i32()?;
                    for _ in 0..len {
                        let plan = match self.read_plan(&mut input)? {
                            Some(plan) => plan.into(),
                            None => BuildPlanRef::null(),
                        };
                        value.plans.push_back(plan);
                    }
                }
                Field::Rotation => value.rotation = input.read_f32()?,
                Field::Shield => value.shield = input.read_f32()?,
                Field::SpawnedByCore => value.spawned_by_core = input.read_bool()?,
                Field::Stack => {
                    let item = self.map(ContentType::Item, input.read_i16()?)
                        .map(|id| self.registry.item_reference(id));
                    value.stack = Some((item, input.read_i32()?));
                }
                Field::Statuses => {
                    for _ in 0..type_io::array_length(input.read_i32()?)? {
                        value.statuses.push(self.read_status(&mut input)?);
                    }
                }
                Field::Team => value.team = input.read_u8()?,
                Field::Time => value.time = input.read_f32()?,
                Field::Type => {
                    value.type_ref = self.map(ContentType::Unit, input.read_i16()?)
                        .map(|id| self.units.unit_type_ref(id));
                }
                Field::UpdateBuilding => value.update_building = input.read_bool()?,
                Field::Vel => value.vel = type_io::read_vec2(&mut input)?,
                Field::X => value.x = input.read_f32()?,
                Field::Y => value.y = input.read_f32()?,
            }
        }
        let type_ref = value.type_ref.unwrap();
        let def = self.units.resolve_unit_type(&type_ref);
        let mut unit = Unit::new_loaded(id, def, value.team, class_kind(class)?, &self.registry.item_builtin_reference(crate::content::Items::COPPER));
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
        if let Some((item, amount)) = value.stack { unit.stack.set(item, amount); }
        unit.statuses = value.statuses;
        unit.time = value.time;
        unit.update_building = value.update_building;
        unit.vel = value.vel;
        unit.x = value.x;
        unit.y = value.y;
        for (ability, data) in unit.abilities.iter().zip(value.abilities) {
            ability.data().data.set(data);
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
        unit.after_read(def);
        unit.rule_health_multiplier = self.units.rules.borrow().unit_health(unit.team);
        self.restore_controller(unit, &type_ref, value.controller)
    }
    pub fn read_payload(&mut self, input: &mut dyn Read) -> io::Result<Option<PayloadRef>> {
        let mut input = Reads::new(input);
        if !input.read_bool()? {
            return Ok(None);
        }
        Ok(Some(PayloadRef::new(match input.read_u8()? {
            0 => {
                let class = input.read_u8()?;
                let (unit, controller) =
                    self.read_unit(&mut input, class, crate::entities::entity_group::next_id())?;
                let reference = unit.unit_ref();
                self.units.retain_removed_with_controller(unit, controller.map(Box::new));
                Payload::Unit(UnitPayload::new(reference))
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
        })))
    }
    fn read_controller(
        &mut self,
        input: &mut Reads<&mut dyn Read>,
        id: EntityId,
    ) -> io::Result<SavedController> {
        Ok(match input.read_u8()? {
            0 => SavedController::Player(self.lifecycle.player_controller(input.read_i32()?)),
            1 => {
                input.read_i32()?;
                SavedController::Other
            }
            3 => {
                let position = input.read_i32()?;
                SavedController::Logic(AIController::new(id, self.time, &mut self.world.rng), position)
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
        type_ref: &crate::ctype::ContentRef,
        saved: SavedController,
    ) -> io::Result<(Unit, Option<ControllerState>)> {
        if let SavedController::Player(Some(player)) = &saved {
            // TypeIO captured Groups.player's original object while reading the field.
            unit.controller = UnitControllerKind::Player(player.clone());
            self.lifecycle.bind_player_unit(self.world, self.units, self.combat, player, &mut unit)?;
            // UnitChangeEvent may synchronously change the controller or UnitType.
            let reference = unit.unit_ref();
            let controller = self.units.take_controller_ref_with_detached(self.world, &reference, Some(&mut unit));
            if matches!(controller.as_deref(), Some(ControllerState::Command(_) | ControllerState::Logic(_))) {
                return Ok((unit, controller.map(|controller| *controller)));
            }
            let current = unit.type_ref().clone();
            let definition = self.units.resolve_unit_type(&current);
            let controller = crate::ai::types::AiRuntime::loaded_controller(
                &mut unit, definition, &self.lifecycle.rules().borrow(), self.time, &mut self.world.rng,
            ).map_err(io::Error::other)?;
            return Ok((unit, Some(controller)));
        }
        let def = self.units.resolve_unit_type(type_ref);
        // UnitComp.afterRead resets non-keepState controllers to the type's normal factory.
        unit.controller =
            crate::entities::units::unit_controller::assign_kind(def, unit.team, &self.lifecycle.rules().borrow());
        let mut controller = match saved {
            SavedController::Command {
                base,
                target,
                attack,
                read_attack_target,
                command,
                queue,
                stances,
            } => {
                let mut ai = CommandAI::new(base, def);
                ai.target_pos = target;
                ai.setup_last_pos();
                ai.command = command;
                ai.command_queue = queue;
                ai.init(def);
                ai.attack_target = attack;
                ai.read_attack_target = read_attack_target;
                for id in stances {
                    ai.set_stance(&self.world.unit_stances.all[id as usize]);
                }
                unit.controller = UnitControllerKind::Command;
                Some(ControllerState::Command(ai))
            }
            SavedController::Logic(base, pos) => {
                let mut ai = crate::ai::types::LogicAI::new(base);
                ai.controller = self.world.build_at(pos).map(|build| build.object_ref());
                unit.controller = UnitControllerKind::Logic(ai.controller.clone());
                Some(ControllerState::Logic(ai))
            }
            SavedController::Discarded(_base) => Some(
                crate::ai::types::AiRuntime::loaded_controller(
                    &mut unit,
                    def,
                    &self.lifecycle.rules().borrow(),
                    self.time,
                    &mut self.world.rng,
                )
                .map_err(|error| io::Error::new(io::ErrorKind::Unsupported, error.to_string()))?,
            ),
            SavedController::Player(_) | SavedController::Other => {
                // A missing Player or removed formation leaves controller null. setType
                // first installs its factory; afterRead only keeps keepState controllers.
                let controller = crate::ai::types::AiRuntime::loaded_controller(
                    &mut unit,
                    def,
                    &self.lifecycle.rules().borrow(),
                    self.time,
                    &mut self.world.rng,
                )
                .map_err(|error| io::Error::new(io::ErrorKind::Unsupported, error.to_string()))?;
                if matches!(
                    controller,
                    ControllerState::Command(_) | ControllerState::Logic(_)
                ) {
                    Some(controller)
                } else {
                    Some(
                        crate::ai::types::AiRuntime::loaded_controller(
                            &mut unit,
                            def,
                            &self.lifecycle.rules().borrow(),
                            self.time,
                            &mut self.world.rng,
                        )
                        .map_err(|error| {
                            io::Error::new(io::ErrorKind::Unsupported, error.to_string())
                        })?,
                    )
                }
            }
        };
        // UnitComp.afterRead binds the decoded controller to this Unit object
        // before either live-group installation or payload retention. Keeping
        // only its numeric ID loses CommandAI/LogicAI ownership on lookup.
        if let Some(controller) = &mut controller {
            controller.bind_sync_unit(&unit, def, &self.lifecycle.rules().borrow());
        }
        Ok((unit, controller))
    }
    fn read_plan(&self, input: &mut Reads<&mut dyn Read>) -> io::Result<Option<BuildPlan>> {
        type_io::read_plan(
            input, self.world, self.units, self.header, self.registry,
            &|key| self.lifecycle.tech_node(
                &self.world.blocks, &self.world.team_entries, &self.world.items,
                &self.world.liquids, self.units, key,
            ),
        )
    }
    pub fn read_status(&self, input: &mut Reads<&mut dyn Read>) -> io::Result<StatusEntryRef> {
        let effect = self.map(ContentType::Status, input.read_i16()?)
            .map(|id| self.registry.status_reference(id));
        let mut status = StatusEntry {
            effect,
            time: input.read_f32()?,
            ..StatusEntry::default()
        };
        if self.units.status_effects.resolve(status.effect.as_ref().unwrap()).dynamic {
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
        Ok(StatusEntryRef::new(status))
    }
}
pub fn write_status<W: Write>(
    out: &mut Writes<W>,
    status: &StatusEntry,
    dynamic: bool,
) -> io::Result<()> {
    out.write_i16(status.effect.as_ref().unwrap().id())?;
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

impl crate::world::blocks::payloads::state_io::PayloadReadContext for EntityReader<'_> {
    fn read_payload(&mut self, input: &mut dyn Read) -> io::Result<Option<PayloadRef>> {
        EntityReader::read_payload(self, input)
    }
    fn map_content(&mut self, kind: ContentType, id: ContentId) -> Option<crate::world::blocks::payloads::PayloadContent> {
        super::building_save::decode_payload_content(&self.world.blocks, self.header, self.registry, kind, id)
    }
    fn payload_content(&mut self, payload: &PayloadRef) -> crate::world::blocks::payloads::PayloadContent {
        use crate::world::blocks::payloads::{Payload, PayloadContent};
        let content = payload.content_ref(self.world, self.units);
        match &*payload.borrow() {
            Payload::Build(_) => PayloadContent::Block(content),
            Payload::Unit(_) => PayloadContent::Unit(content),
        }
    }
}
