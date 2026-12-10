// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/versions/LegacySaveVersion2.java
// Source: core/src/mindustry/io/versions/ShortChunkSaveVersion.java
//! Shared entity-region writing and canonical installation for saves and NetworkIO.
//! Entity fields continue to use entity_save/world_entity_save; this module owns
//! no parallel entity store and does not retain a decoded region after installation.
use super::{
    data::{Reads, Writes},
    entity_save::{EntityReader, EntityWriter, unit_class},
    save_version::{self, ContentHeader},
    world_entity_save::{self, DecodedWorldEntity},
};
use crate::{
    EntityId,
    content::ContentRegistry,
    core::{
        Logic,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    ctype::ContentType,
    entities::{comp::unit_comp::Unit, entity_group},
    game::team::SHARDED,
};
use std::{
    collections::{BTreeMap, HashSet},
    io::{self, Write},
};

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

pub fn write_entities(
    output: &mut dyn Write,
    logic: &mut Logic,
    registry: &ContentRegistry,
    mapping: &BTreeMap<i16, String>,
    unit_filter: Option<&dyn Fn(&Logic, &Unit) -> bool>,
) -> io::Result<()> {
    let mut out = Writes::new(output);
    save_version::write_entity_mapping(&mut out, mapping)?;
    write_entity_teams(&mut out, &mut logic.state, &logic.world, &logic.units)?;
    let logic: &Logic = logic;
    let filter = unit_filter.map(|filter| move |unit: &Unit| filter(logic, unit));
    write_entity_groups(
        &mut out, &logic.world, &logic.units, &logic.weather,
        logic.state.rules.borrow().fog, registry,
        filter.as_ref().map(|filter| filter as &dyn Fn(&Unit) -> bool),
    )
}

/// SaveVersion's entity region over the same owners borrowed by synchronous events.
pub fn write_entities_parts(
    output: &mut dyn Write,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    weather: &crate::entities::WeatherWorld,
    state: &mut crate::game::GameState,
    registry: &ContentRegistry,
    mapping: &BTreeMap<i16, String>,
) -> io::Result<()> {
    let mut out = Writes::new(output);
    save_version::write_entity_mapping(&mut out, mapping)?;
    write_entity_teams(&mut out, state, world, units)?;
    write_entity_groups(&mut out, world, units, weather, state.rules.borrow().fog, registry, None)
}

fn write_entity_teams<W: Write>(
    out: &mut Writes<W>,
    state: &mut crate::game::GameState,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
) -> io::Result<()> {
    let mut teams = state.teams.get_active(&state.rules.borrow()).to_vec();
    if !teams.contains(&SHARDED) {
        teams.push(SHARDED);
    }
    out.write_i32(teams.len() as i32)?;
    for team in teams {
        let data = state.teams.get_mut(team);
        out.write_i32(team as i32)?;
        let plans = data.plans.borrow();
        out.write_i32(plans.len() as i32)?;
        for plan in plans.iter() {
            let plan = plan.borrow();
            out.write_i16(plan.x)?;
            out.write_i16(plan.y)?;
            out.write_i16(plan.rotation)?;
            out.write_i16(plan.block.id())?;
            super::type_io::write_object(
                out,
                plan.config
                    .as_deref()
                    .unwrap_or(&super::type_io::Object::Null),
                &|reference| world.resolve_building_ref(units, reference, None).pos(),
            )?;
        }
    }
    Ok(())
}

fn write_entity_groups<W: Write>(
    out: &mut Writes<W>,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    weather: &crate::entities::WeatherWorld,
    fog: bool,
    registry: &ContentRegistry,
    unit_filter: Option<&dyn Fn(&Unit) -> bool>,
) -> io::Result<()> {
    let world_entities = world_entity_save::world_entities(world);
    let group = units.unit_group.clone();
    let unit_count = match unit_filter {
        None => group.size(),
        Some(filter) => {
            let mut count = 0;
            let mut index = 0;
            while index < group.size() {
                let reference = group.index(index);
                index += 1;
                let unit = units.resolve_ref(world, &reference, None);
                if filter(unit) {
                    count += 1;
                }
            }
            count
        }
    };
    out.write_i32((world_entities.len() + unit_count) as i32)?;
    for (class, reference) in world_entities {
        super::save_file_reader::write_chunk(out, |out| {
            out.write_u8(class)?;
            out.write_i32(reference.id())?;
            world_entity_save::write_entity(out, class, &reference, world, weather)
        })?;
    }
    let writer = EntityWriter {
        world,
        units,
        registry,

        fog,
    };
    // SaveVersion traverses the original Seq a second time after counting;
    // retained references do not become a lookup of a later same-ID unit.
    let mut index = 0;
    while index < group.size() {
        let reference = group.index(index);
        index += 1;
        let unit = units.resolve_ref(world, &reference, None);
        if unit_filter.is_some_and(|filter| !filter(unit)) {
            continue;
        }
        let controller = units.controller_ref(world, &reference);
        super::save_file_reader::write_chunk(out, |out| {
            out.write_u8(writer.class_id(unit)?)?;
            out.write_i32(unit.id)?;
            writer.write_unit(out, unit, controller)
        })?;
    }
    Ok(())
}

pub fn install_entities(
    logic: &mut Logic,
    registry: &ContentRegistry,
    header: &ContentHeader,
    decoded: super::save_legacy::EntityRegion,
    read_buildings: &[crate::world::building_ref::BuildingRef],
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    let mapping = decoded.mapping;
    for row in decoded.teams {
        let data = logic.state.teams.get_mut(row.team as u8);
        let mut target = data.plans.borrow_mut();
        if row.clear {
            target.clear();
        }
        for mut plan in row.plans {
            let block = header
                .map_id(registry, ContentType::Block, plan.block)
                .unwrap_or(0);
            header.map_object(registry, &mut plan.config);
            let mut config = plan.config.resolve_blocks(&logic.world.blocks, Some);
            super::type_io::resolve_object_content(&mut config, registry, &logic.world.blocks)?;
            super::type_io::bind_team_entries(&mut config, &logic.world.team_entries)?;
            let config = super::type_io::resolve_object_entities(
                config,
                &|position| logic.world.build_at(position).map(crate::world::Building::object_ref),
                &|id| logic.units.unit_ref(id),
            );
            target.push_back(
                crate::game::BlockPlan::new(
                    plan.x as i32,
                    plan.y as i32,
                    plan.rotation,
                    logic.world.block_ref(block),
                    config,
                )
                .into(),
            );
        }
    }

    let mut used = HashSet::new();
    let mut reassign = Vec::new();
    let mut tile_registrations = BTreeMap::new();
    for record in decoded.records {
        let bytes = record.data;
        let mut chunk = Reads::new(bytes.as_slice());
        let saved_class = record.class;
        let class = if let Some(name) = mapping.get(&(saved_class as i16)) {
            match class_named(logic, registry, name) {
                Some(id) => id,
                None => continue,
            }
        } else {
            saved_class
        };
        // EntityMapping.idMap is sparse; unregistered classes are skipped by the original reader.
        if !matches!(class, 10 | 13 | 14 | 15) && super::entity_schema::latest(class).is_err() {
            if matches!(class, 6 | 7 | 8 | 9 | 11 | 12 | 28 | 35 | 42) {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("generated entity class {class} read provider is not implemented"),
                ));
            }
            continue;
        }
        let entity = if matches!(class, 10 | 13 | 14 | 15) {
            DecodedEntity::World(world_entity_save::read_entity_with_id(
                &mut chunk,
                class,
                record.id,
                &mut logic.world,
                &mut logic.weather,
                &mut |kind, id| header.map_id(registry, kind, id),
            )?)
        } else {
            let fresh_id = entity_group::next_id();
            let id = if let Some(id) = record.id {
                entity_group::check_next_id(id);
                id
            } else {
                fresh_id
            };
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
            let result = EntityReader {
                world: &mut logic.world,
                power_graphs: &mut power_graphs,
                units: &mut logic.units,
                combat: &mut logic.combat,
                registry,
                header,
                lifecycle: &mut frame,
                time: logic.time.time,
            }
            .read_unit(&mut chunk, class, id);
            for graph in power_graphs {
                logic.world.logistics.graphs.insert(graph.id(), graph);
            }
            let (unit, controller) = result?;
            DecodedEntity::Unit(unit, controller)
        };
        if chunk.position() as usize != bytes.len() {
            return Err(invalid(format!(
                "entity class {class} read length {} / {}",
                chunk.position(),
                bytes.len()
            )));
        }
        if let DecodedEntity::World(entity) = &entity {
            if let Some((class, tile, identity)) = entity.tile_registration() {
                tile_registrations.insert((class, tile), identity);
            }
        }
        let id = entity.id();
        // ShortChunkSaveVersion adds every object with its saved ID; only
        // SaveVersion defers duplicate IDs for reassignment.
        if decoded.reassign_duplicate_ids && !used.insert(id) {
            reassign.push(entity);
        } else {
            install_entity(logic, entity, services)?;
        }
    }
    for mut entity in reassign {
        entity.set_id(entity_group::next_id());
        install_entity(logic, entity, services)?;
    }
    // add() occurs later for duplicate IDs; the tile index follows read order,
    // not that deferred installation order. Handles track the reassigned IDs.
    for ((class, _tile), identity) in tile_registrations {
        match class {
            world_entity_save::FIRE_CLASS => {
                crate::entities::Fires::register_ref(&mut logic.world, &identity)
            }
            world_entity_save::PUDDLE_CLASS => {
                crate::entities::Puddles::register_ref(&mut logic.world, &identity)
            }
            _ => unreachable!(),
        }
    }
    if decoded.after_read_all {
        let group = logic.units.unit_group.clone();
        group.begin_update();
        while let Some(reference) = group.next_update() {
            if let Some(mut controller) = logic
                .units
                .take_controller_ref(&mut logic.world, &reference)
            {
                if let crate::ai::types::ControllerState::Command(command) = &mut *controller {
                    command.after_read_units(&logic.units);
                }
                logic
                    .units
                    .put_controller_ref(&mut logic.world, &reference, controller);
            }
        }
        let mut processors = std::mem::take(&mut logic.world.processors);
        let result = (|| {
            if decoded.reassign_duplicate_ids {
                processors.after_read_building_refs(
                    &mut logic.world,
                    &mut logic.units,
                    &logic.state.rules,
                    read_buildings,
                    &|kind, id| header.map_id(registry, kind, id),
                )
            } else {
                // ShortChunkSaveVersion visits the live Groups.build, not allBuildings.
                let group = logic.world.building_group.clone();
                group.begin_update();
                while let Some(id) = group.next_update() {
                    let reference = logic.world.buildings[&id].object_ref();
                    processors.after_read_building_refs(
                        &mut logic.world,
                        &mut logic.units,
                        &logic.state.rules,
                        std::slice::from_ref(&reference),
                        &|kind, id| header.map_id(registry, kind, id),
                    )?;
                }
                Ok(())
            }
        })();
        logic.world.processors = processors;
        result?;
    }
    Ok(())
}

fn install_entity(
    logic: &mut Logic,
    entity: DecodedEntity,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    match entity {
        DecodedEntity::World(entity) => entity.install(&mut logic.world, &mut logic.weather),
        DecodedEntity::Unit(unit, mut controller) => {
            if let Some(state) = &mut controller {
                state.set_unit(unit.id);
            }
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
            logic.units.add(
                unit,
                controller.map(Box::new),
                &mut crate::entities::unit_creation::UnitCreateContext {
                    world: &mut logic.world,
                    frame: &mut frame,
                },
            )?;
        }
    }
    Ok(())
}

fn class_named(logic: &Logic, registry: &ContentRegistry, name: &str) -> Option<u8> {
    if let Some(id) = registry.id(ContentType::Unit, name) {
        return logic
            .units
            .unit_types
            .get(&id)
            .and_then(|unit| unit_class(unit).ok());
    }
    match name {
        "UnitEntity" => Some(3),
        "MechUnit" => Some(4),
        "PayloadUnit" => Some(5),
        "WaterMoveUnit" => Some(20),
        "LegsUnit" => Some(24),
        "BlockUnitUnit" => Some(2),
        "BuildingTetherPayloadUnit" => Some(36),
        "TimedKillUnit" => Some(39),
        "TankUnit" => Some(43),
        "ElevationMoveUnit" => Some(45),
        "CrawlUnit" => Some(46),
        "TargetDummyUnit" => Some(49),
        "UnitEntityLegacyAlpha" => Some(0),
        "UnitEntityLegacyBeta" => Some(30),
        "UnitEntityLegacyGamma" => Some(31),
        "UnitEntityLegacyMono" => Some(16),
        "UnitEntityLegacyPoly" => Some(18),
        "MechUnitLegacyNova" => Some(17),
        "MechUnitLegacyPulsar" => Some(19),
        "MechUnitLegacyQuasar" => Some(32),
        "LegsUnitLegacySpiroct" => Some(21),
        "LegsUnitLegacyArkyid" => Some(29),
        "LegsUnitLegacyToxopid" => Some(33),
        "PayloadUnitLegacyQuad" => Some(23),
        "PayloadUnitLegacyOct" => Some(26),
        "Fire" => Some(10),
        "Puddle" => Some(13),
        "WeatherState" => Some(14),
        "LaunchPayload" => Some(15),
        _ => None,
    }
}

enum DecodedEntity {
    Unit(Unit, Option<crate::ai::types::ControllerState>),
    World(DecodedWorldEntity),
}
impl DecodedEntity {
    fn id(&self) -> EntityId {
        match self {
            Self::Unit(unit, _) => unit.id,
            Self::World(entity) => entity.id(),
        }
    }
    fn set_id(&mut self, id: EntityId) {
        match self {
            Self::Unit(unit, _) => unit.set_id(id),
            Self::World(entity) => entity.set_id(id),
        }
    }
}
