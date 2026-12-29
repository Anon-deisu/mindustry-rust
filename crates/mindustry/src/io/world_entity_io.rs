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
    entity_save::{EntityWriter, unit_class, with_entity_reader},
    save_version::{self, ContentHeader},
    world_entity_save::{self, DecodedWorldEntity},
};
use crate::{
    EntityId,
    arc::util::floating_decimal::float_to_java_string,
    content::ContentRegistry,
    core::{Logic, runtime_context::RuntimeServices},
    ctype::ContentType,
    entities::{Unit, UnitRef, entity_group, unit_creation::UnitCreateContext},
};
use std::{
    collections::{BTreeMap, HashSet},
    io::{self, Read, Write},
};

pub fn write_entities(
    output: &mut dyn Write,
    logic: &mut Logic,
    registry: &ContentRegistry,
    mapping: &BTreeMap<i16, String>,
    unit_filter: Option<&dyn Fn(&Logic, &Unit) -> bool>,
) -> io::Result<()> {
    let mut out = Writes::new(output);
    save_version::write_entity_mapping(&mut out, mapping)?;
    save_version::write_team_blocks(&mut out, logic)?;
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
        registry,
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

pub(super) fn read_world_entities<R: Read>(
    input: &mut Reads<R>,
    version: i32,
    mapping: &BTreeMap<i16, String>,
    logic: &mut Logic,
    registry: &ContentRegistry,
    header: &ContentHeader,
    read_buildings: &[crate::world::BuildingRef],
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    let mut used = HashSet::new();
    let mut reassign = Vec::new();
    let mut tile_registrations = BTreeMap::new();
    for _ in 0..input.read_i32()? {
        let len = if version <= 9 {
            input.read_u16()? as i32
        } else {
            input.read_i32()?
        };
        let saved_class = input.read_u8()?;
        let class = match mapping.get(&(saved_class as i16)) {
            Some(name) => class_named(logic, registry, name),
            None => Some(saved_class),
        };
        let Some(class) = class.filter(|&class| {
            matches!(class, 10 | 13 | 14 | 15) || super::entity_schema::latest(class).is_ok()
        }) else {
            // Only a missing provider uses the chunk length. Its body, even
            // the network ID in versions 6+, belongs to the removed class.
            if len > 1 {
                input.skip_bytes((len - 1) as usize)?;
            }
            continue;
        };
        let saved_id = if version >= 6 {
            Some(input.read_i32()?)
        } else {
            None
        };
        let entity = if matches!(class, 10 | 13 | 14 | 15) {
            DecodedEntity::World(world_entity_save::read_entity_with_id(
                input,
                class,
                saved_id,
                &mut logic.world,
                &mut logic.weather,
                &mut |kind, id| header.map_id(registry, kind, id),
            )?)
        } else {
            let reference = with_entity_reader(logic, registry, header, services, |reader| {
                reader.read_unit(input, class, saved_id)
            })?;
            DecodedEntity::Unit(reference)
        };
        if let DecodedEntity::World(entity) = &entity {
            if let Some((class, tile, identity)) = entity.tile_registration() {
                tile_registrations.insert((class, tile), identity);
            }
        }
        // ShortChunkSaveVersion adds immediately, even for repeated IDs.
        // The later format compares the stream ID, not an ID changed by a listener.
        if let Some(id) = saved_id.filter(|id| version >= 10 && !used.insert(*id)) {
            crate::arc::util::log::warn!(
                "Duplicate entity ID in save: {id} ({})",
                entity.description(logic)
            );
            reassign.push(entity);
        } else {
            install_entity(logic, entity, services)?;
        }
    }
    for mut entity in reassign {
        entity.set_id(logic, entity_group::next_id());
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
    if version >= 6 {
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
        let read_buildings = if version < 10 {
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
        DecodedEntity::Unit(reference) => {
            logic.with_frame(services, |world, units, _, frame| {
                units.add_retained(&reference, &mut UnitCreateContext { world, frame })
            })?;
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

enum DecodedEntity {
    Unit(UnitRef),
    World(DecodedWorldEntity),
}
impl DecodedEntity {
    fn description(&self, logic: &Logic) -> String {
        match self {
            Self::Unit(reference) => {
                let unit = logic.units.resolve_ref(&logic.world, reference, None);
                format!(
                    "Unit#{}:{} ({}, {})",
                    unit.id,
                    logic.units.unit_type(unit.type_id).name,
                    float_to_java_string(unit.x),
                    float_to_java_string(unit.y),
                )
            }
            Self::World(entity) => {
                let name = match entity {
                    DecodedWorldEntity::Fire(_) => "Fire",
                    DecodedWorldEntity::Puddle(_) => "Puddle",
                    DecodedWorldEntity::Weather(_) => "WeatherState",
                    DecodedWorldEntity::LaunchPayload(_) => "LaunchPayload",
                };
                format!("{name}#{}", entity.id())
            }
        }
    }
    fn set_id(&mut self, logic: &mut Logic, id: EntityId) {
        match self {
            Self::Unit(reference) => {
                logic
                    .units
                    .resolve_ref_mut(&mut logic.world, reference, None)
                    .set_id(id);
                if let Some(controller) =
                    logic.units.controller_ref_mut(&mut logic.world, reference, None)
                {
                    controller.set_unit(id);
                }
            }
            Self::World(entity) => entity.set_id(id),
        }
    }
}
