// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/versions/LegacySaveVersion2.java
// Source: core/src/mindustry/io/versions/ShortChunkSaveVersion.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: core/src/mindustry/content/UnitTypes.java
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
    arc::math::Rand,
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
    let state = &mut logic.state;
    let mut teams = state.teams.get_active(&state.rules).to_vec();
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
                &mut out,
                plan.config
                    .as_deref()
                    .unwrap_or(&super::type_io::Object::Null),
                &|reference| {
                    logic
                        .world
                        .resolve_building_ref(&logic.units, reference, None)
                        .pos()
                },
            )?;
        }
    }
    let world_entities = world_entity_save::world_entities(&logic.world);
    let group = logic.units.unit_group.clone();
    let unit_count = match unit_filter {
        None => group.size(),
        Some(filter) => {
            let mut count = 0;
            let mut index = 0;
            while index < group.size() {
                let reference = group.index(index);
                index += 1;
                let unit = logic.units.resolve_ref(&logic.world, &reference, None);
                if filter(logic, unit) {
                    count += 1;
                }
            }
            count
        }
    };
    out.write_i32((world_entities.len() + unit_count) as i32)?;
    for (class, reference) in world_entities {
        super::save_file_reader::write_chunk(&mut out, |out| {
            out.write_u8(class)?;
            out.write_i32(reference.id())?;
            world_entity_save::write_entity(out, class, &reference, &logic.world, &logic.weather)
        })?;
    }
    let writer = EntityWriter {
        world: &logic.world,
        units: &logic.units,
        registry: registry,

        fog: logic.state.rules.fog,
    };
    // SaveVersion traverses the original Seq a second time after counting;
    // retained references do not become a lookup of a later same-ID unit.
    let mut index = 0;
    while index < group.size() {
        let reference = group.index(index);
        index += 1;
        let unit = logic.units.resolve_ref(&logic.world, &reference, None);
        if unit_filter.is_some_and(|filter| !filter(logic, unit)) {
            continue;
        }
        let controller = logic.units.controller_ref(&logic.world, &reference);
        super::save_file_reader::write_chunk(&mut out, |out| {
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
            let config = plan.config.resolve_blocks(&logic.world.blocks, Some);
            let config = super::type_io::resolve_object_entities(
                config,
                &|position| {
                    logic
                        .world
                        .build_at(position)
                        .map(crate::world::Building::object_ref)
                },
                &|id| logic.units.units.contains_key(&id),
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
        let saved_class = record.class;
        let class = if let Some(name) = mapping.get(&(saved_class as i16)) {
            match class_named(logic, registry, name) {
                Some(id) => id,
                None => continue,
            }
        } else {
            saved_class
        };
        // EntityMapping.idMap is sparse. SaveVersion.readWorldEntities skips a
        // record when the current runtime has no provider for its class instead
        // of rejecting the whole save. This is required for historical records
        // of entities that became serialize=false (Building, Bullet, Decal,
        // EffectState, LaunchCore, Player, PosTeamDef, WorldLabel and
        // PowerGraphUpdater) as well as removed mod classes.
        let unsupported_class =
            !matches!(class, 10 | 13 | 14 | 15) && super::entity_schema::latest(class).is_err();
        if skipped_legacy_class(class) || unsupported_class {
            continue;
        }
        // The source skips len - 1 bytes for a missing provider; in particular,
        // it never reads a network ID out of a removed class's opaque payload.
        let mut chunk = Reads::new(bytes.as_slice());
        let saved_id = if decoded.version >= 6 {
            Some(chunk.read_i32()?)
        } else {
            None
        };
        let entity = if matches!(class, 10 | 13 | 14 | 15) {
            DecodedEntity::World(world_entity_save::read_entity_with_id(
                &mut chunk,
                class,
                saved_id,
                &mut logic.world,
                &mut logic.weather,
                &mut |kind, id| header.map_id(registry, kind, id),
            )?)
        } else {
            let fresh_id = entity_group::next_id();
            let id = if let Some(id) = saved_id {
                entity_group::check_next_id(id);
                id
            } else {
                fresh_id
            };
            let mut random = std::mem::replace(&mut logic.world.rng, Rand::new(0));
            let mut power_graphs = Vec::new();
            let result = EntityReader {
                world: &logic.world,
                power_graphs: &mut power_graphs,
                units: &mut logic.units,
                registry: registry,
                header,

                random: &mut random,
                time: logic.time.time,
            }
            .read_unit(&mut chunk, class, id);
            logic.world.rng = random;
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
        // ShortChunkSaveVersion adds immediately, even for repeated IDs.
        // Only the 32-bit chunk format defers duplicates for reassignment.
        if decoded.version >= 10 && !used.insert(id) {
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
    if decoded.version >= 6 {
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
        // Versions 6–9 traverse Groups.build. From version 10 the original
        // save context holds the exact objects created while reading the map.
        let group_buildings: Vec<_>;
        let read_buildings = if decoded.version < 10 {
            group_buildings = logic
                .world
                .building_group
                .copy()
                .into_iter()
                .map(|id| logic.world.buildings[&id].object_ref())
                .collect();
            group_buildings.as_slice()
        } else {
            read_buildings
        };
        let mut processors = std::mem::take(&mut logic.world.processors);
        let result = processors.after_read_building_refs(
            &mut logic.world,
            &mut logic.units,
            &logic.state.rules,
            read_buildings,
            &|kind, id| header.map_id(registry, kind, id),
        );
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
    // EntityProcess registers generated names, their camelToKebab forms and
    // every @EntityDef field, including fields with no live UnitType (missile).
    match name {
        "UnitEntity" | "unit-entity" | "flare" | "eclipse" | "horizon" | "zenith" | "antumbra"
        | "avert" | "obviate" => Some(3),
        "MechUnit" | "mech-unit" | "mace" | "dagger" | "crawler" | "fortress" | "scepter"
        | "reign" | "vela" => Some(4),
        "PayloadUnit" | "payload-unit" | "mega" | "evoke" | "incite" | "emanate" | "quell"
        | "disrupt" => Some(5),
        "UnitWaterMove" | "unit-water-move" | "risso" | "minke" | "bryde" | "sei" | "omura"
        | "retusa" | "oxynoe" | "cyerce" | "aegires" | "navanax" => Some(20),
        "LegsUnit" | "legs-unit" | "corvus" | "atrax" | "merui" | "cleroi" | "anthicus"
        | "tecta" | "collaris" => Some(24),
        "BlockUnitUnit" | "block-unit-unit" | "block" => Some(2),
        "BuildingTetherPayloadUnit" | "building-tether-payload-unit" | "manifold"
        | "assemblyDrone" | "assembly-drone" => Some(36),
        "TimedKillUnit" | "timed-kill-unit" | "missile" => Some(39),
        "TankUnit" | "tank-unit" | "stell" | "locus" | "precept" | "vanquish" | "conquer" => {
            Some(43)
        }
        "ElevationMoveUnit" | "elevation-move-unit" | "elude" => Some(45),
        "CrawlUnit" | "crawl-unit" | "latum" | "renale" => Some(46),
        "TargetDummyUnit" | "target-dummy-unit" | "dummy" => Some(49),
        "UnitEntityLegacyAlpha" | "unit-entity-legacy-alpha" | "alpha" => Some(0),
        "UnitEntityLegacyBeta" | "unit-entity-legacy-beta" | "beta" => Some(30),
        "UnitEntityLegacyGamma" | "unit-entity-legacy-gamma" | "gamma" => Some(31),
        "UnitEntityLegacyMono" | "unit-entity-legacy-mono" | "mono" => Some(16),
        "UnitEntityLegacyPoly" | "unit-entity-legacy-poly" | "poly" => Some(18),
        "MechUnitLegacyNova" | "mech-unit-legacy-nova" | "nova" => Some(17),
        "MechUnitLegacyPulsar" | "mech-unit-legacy-pulsar" | "pulsar" => Some(19),
        "MechUnitLegacyQuasar" | "mech-unit-legacy-quasar" | "quasar" => Some(32),
        "LegsUnitLegacySpiroct" | "legs-unit-legacy-spiroct" | "spiroct" => Some(21),
        "LegsUnitLegacyArkyid" | "legs-unit-legacy-arkyid" | "arkyid" => Some(29),
        "LegsUnitLegacyToxopid" | "legs-unit-legacy-toxopid" | "toxopid" => Some(33),
        "PayloadUnitLegacyQuad" | "payload-unit-legacy-quad" | "quad" => Some(23),
        "PayloadUnitLegacyOct" | "payload-unit-legacy-oct" | "oct" => Some(26),
        "Fire" | "fire" => Some(10),
        "Puddle" | "puddle" => Some(13),
        "WeatherState" | "weather-state" => Some(14),
        "LaunchPayload" | "launch-payload" => Some(15),
        _ => registry.id(ContentType::Unit, name).and_then(|id| {
            logic
                .units
                .unit_types
                .get(&id)
                .and_then(|unit| unit_class(unit).ok())
        }),
    }
}

/// Entity IDs retained in the Java class-id table after their entities stopped
/// participating in `Groups.all`. They can still occur in old saves; their
/// chunk has already been isolated by `save_legacy::read_entities`, so the
/// compatible action is to discard it and continue with the next record.
fn skipped_legacy_class(class: u8) -> bool {
    matches!(class, 6 | 7 | 8 | 9 | 11 | 12 | 28 | 34 | 35 | 42)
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
