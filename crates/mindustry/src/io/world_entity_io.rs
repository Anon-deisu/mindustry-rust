// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/versions/LegacySaveVersion2.java
// Source: core/src/mindustry/io/versions/ShortChunkSaveVersion.java
//! Shared entity-region writing and canonical installation for saves and NetworkIO.
//! Entity fields continue to use entity_save/world_entity_save; this module owns
//! no parallel entity store and does not retain a decoded region after installation.
use super::{
    data::{Reads, Writes},
    entity_save::{EntityReader, EntityWriter},
    save_legacy::EntityReadMode,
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
    entities::{UnitRef, comp::unit_comp::Unit, entity_group, entity_pool::EntityHandle},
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
    let providers = super::entity_schema::save_mapping(&decoded.mapping, &logic.units, registry)?;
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
                &|position| logic.world.current_build_ref(position),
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
    for record in decoded.records {
        let Some(class) = providers[record.class as usize] else {
            continue;
        };
        let bytes = record.data;
        let mut chunk = Reads::new(bytes.as_slice());
        let saved_id = match decoded.mode {
            EntityReadMode::Legacy => None,
            EntityReadMode::ShortChunk | EntityReadMode::Current => Some(chunk.read_i32()?),
        };
        let entity = if matches!(class,
            world_entity_save::DECAL_CLASS | world_entity_save::FIRE_CLASS
            | world_entity_save::LAUNCH_CORE_CLASS | world_entity_save::PUDDLE_CLASS
            | world_entity_save::WEATHER_CLASS | world_entity_save::LAUNCH_PAYLOAD_CLASS
            | super::world_entity_sync::WORLD_LABEL_CLASS | world_entity_save::POS_TEAM_CLASS
        ) {
            DecodedEntity::World(world_entity_save::read_entity_with_id(
                &mut chunk,
                class,
                saved_id,
                &mut logic.world,
                &mut logic.weather,
                &mut |kind, id| header.map_id(registry, kind, id),
            )?)
        } else if class == super::player_serialization::PLAYER_CLASS_ID {
            let reference = if let Some(id) = saved_id {
                let reference = logic.players.create_pending(id);
                entity_group::check_next_id(id);
                reference
            } else {
                let id = logic.players.create();
                logic.players.player(id).reference.clone()
            };
            super::player_serialization::read_player_mapped(
                logic.players.resolve_handle_mut(&reference),
                &mut logic.world,
                &mut logic.units,
                &mut chunk,
                &logic.state.rules.borrow(),
                services.player_units,
                Some((header, registry)),
            )?;
            DecodedEntity::Player(reference)
        } else if matches!(class, 6 | 7 | 9 | 42) {
            // These generated definitions have empty EntityComp IO, but their
            // live state belongs to non-save groups / tile chunk serialization.
            // A world-entity record cannot reconstruct the Java runtime owner.
            return Err(unserialized_world_entity_class(class));
        } else {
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
                delta: logic.time.delta,
            }
            .read_generated_unit(&mut chunk, class, entity_group::next_id(), saved_id);
            for graph in power_graphs {
                logic.world.logistics.graphs.insert(graph.id(), graph);
            }
            let (unit, controller) = result?;
            // A Player may already reference this object after UnitComp.afterRead.
            // Keep deferred duplicates addressable without adding them to Groups.unit.
            let reference = unit.unit_ref();
            logic.units.retain_removed_with_controller(unit, controller.map(Box::new));
            DecodedEntity::Unit(reference)
        };
        if chunk.position() as usize != bytes.len() {
            return Err(invalid(format!(
                "entity class {class} read length {} / {}",
                chunk.position(),
                bytes.len()
            )));
        }
        // ShortChunkSaveVersion adds every object with its saved ID; only
        // SaveVersion defers duplicate IDs for reassignment.
        if decoded.mode == EntityReadMode::Current && !used.insert(saved_id.unwrap()) {
            reassign.push(entity);
        } else {
            install_entity(logic, entity, services)?;
        }
    }
    for mut entity in reassign {
        entity.set_id(entity_group::next_id(), logic);
        install_entity(logic, entity, services)?;
    }
    if decoded.mode != EntityReadMode::Legacy {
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
            if decoded.mode == EntityReadMode::Current {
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
        DecodedEntity::Player(reference) => logic.players.add_pending(&reference),
        DecodedEntity::World(entity) => entity.install(&mut logic.world, &mut logic.weather),
        DecodedEntity::Unit(reference) => {
            // BlockUnitComp.tile is transient. The generated add hook rejects
            // the unattached unit, while UnitPayload.read only retains it.
            let unit = logic.units.resolve_ref(&logic.world, &reference, None);
            if unit.entity_kind == crate::type_::UnitEntityKind::Block {
                return Err(invalid("Cannot add a BlockUnit without its controlling building"));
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
            logic.units.add_retained(
                &reference,
                &mut crate::entities::unit_creation::UnitCreateContext {
                    world: &mut logic.world,
                    frame: &mut frame,
                },
            )?;
        }
    }
    Ok(())
}

fn unserialized_world_entity_class(class: u8) -> io::Error {
    let reason = match class {
        6 => "BuildingComp is serialize=false and building state is stored with its tile; standalone building records have no block/tile owner",
        7 => "BulletComp is serialize=false and Bullet.add requires a BulletType that no world-entity record contains",
        9 => "EffectStateComp is serialize=false; its effect definition and transient render state are not stored in world-entity records",
        42 => "PowerGraphUpdaterComp is serialize=false and its transient graph pointer is initialized by PowerGraph, not by entity IO",
        _ => unreachable!(),
    };
    invalid(format!("entity class {class} cannot be installed from the world-entity region: {reason}"))
}

enum DecodedEntity {
    Unit(UnitRef),
    Player(EntityHandle),
    World(DecodedWorldEntity),
}
impl DecodedEntity {
    fn set_id(&mut self, id: EntityId, logic: &mut Logic) {
        match self {
            Self::Unit(reference) => {
                logic.units.resolve_ref_mut(&mut logic.world, reference, None).set_id(id);
                if let Some(mut controller) = logic.units.take_controller_ref(&mut logic.world, reference) {
                    controller.set_unit(id);
                    logic.units.put_controller_ref(&mut logic.world, reference, controller);
                }
            }
            Self::Player(reference) => logic.players.resolve_handle_mut(reference).set_id(id),
            Self::World(entity) => entity.set_id(id, &mut logic.world),
        }
    }
}
