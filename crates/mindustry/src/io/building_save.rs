// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/payloads/Payload.java
// Source: core/src/mindustry/io/SaveVersion.java
use super::{
    data::{Reads, Writes},
    entity_save::{EntityReader, EntityWriteScope, EntityWriter},
    save_version::{StoredBuilding, StoredMap, StoredTiles},
};
use crate::{
    ContentId,
    ctype::ContentType,
    world::{
        Block, Building,
        blocks::{
            logic::SwitchBlock,
            payloads::{BuildPayload, PayloadContent},
        },
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Write},
};

fn no_subclass_state(block: &Block) -> io::Result<()> {
    match block.subclass.as_deref() {
        None | Some("Block") => Ok(()),
        Some(class) => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!(
                "building '{}' ({class}) has no saved-state provider",
                block.name
            ),
        )),
    }
}

fn write_build_turret(
    writer: &EntityWriter<'_>,
    state: &crate::world::blocks::defense::build_turret::BuildTurretBuild,
    output: &mut impl Write,
    position: &impl Fn(&crate::world::BuildingRef) -> crate::TilePosition,
) -> io::Result<()> {
    state.write_state(output, writer.units.unit(writer.world, &state.unit), |output, plans| {
        let plans: Vec<_> = plans.iter().cloned().collect();
        super::type_io::write_plans(&mut Writes::new(output), Some(&plans), position)
    })
}

fn read_build_turret(
    state: &mut crate::world::blocks::defense::build_turret::BuildTurretBuild,
    input: &mut impl Read,
    world: &crate::core::World,
    units: &mut crate::entities::UnitWorld,
    header: &super::save_version::ContentHeader,
    registry: &crate::content::ContentRegistry,
) -> io::Result<()> {
    let id = units.block_units.iter()
        .find_map(|(&id, proxy)| (proxy.unit.reference == state.unit).then_some(id)).unwrap();
    let mut proxy = units.block_units.remove(&id).unwrap();
    let result = state.read_state(input, &mut proxy.unit, |input| {
        super::type_io::read_plans(&mut Reads::new(input), world, units, header, registry)
    });
    units.block_units.insert(id, proxy);
    result
}

/// Produces fresh region bytes from live tiles/buildings; never copies a previous SaveDocument.
pub fn capture_map(writer: &EntityWriter<'_>) -> io::Result<StoredMap> {
    let world = writer.world;
    let mut buildings = BTreeMap::new();
    let mut linked_building_tiles = BTreeSet::new();
    let mut data_tiles = BTreeSet::new();
    for (index, tile) in world.tiles.iter().enumerate() {
        if [&tile.floor, &tile.overlay, &tile.block]
            .iter()
            .any(|reference| world.blocks.resolve(reference).save_data)
        {
            data_tiles.insert(index);
        }
        if let Some(reference) = tile.build.as_ref() {
            let building = writer.units.building(world, reference);
            if building.tile == tile.pos() {
                buildings.insert(index, capture_building(writer, building)?);
            } else {
                linked_building_tiles.insert(index);
            }
        }
    }
    // SaveVersion stores tile values, not live Tile/Building object identities.
    let mut tiles = StoredTiles::new(world.width(), world.height());
    for (source, target) in world.tiles.iter().zip(tiles.iter_mut()) {
        target.block = source.block.id();
        target.floor = source.floor.id();
        target.overlay = source.overlay.id();
        target.data = source.data;
        target.floor_data = source.floor_data;
        target.overlay_data = source.overlay_data;
        target.extra_data = source.extra_data;
    }
    Ok(StoredMap {
        tiles,
        buildings,
        linked_building_tiles,
        data_tiles,
    })
}
pub fn capture_building(
    writer: &EntityWriter<'_>,
    building: &Building,
) -> io::Result<StoredBuilding> {
    let world = writer.world;
    let block = world.resolve_block(&building.block);
    let mut data = Vec::new();
    building.write_base(&mut data, writer.fog)?;
    let revision = if let Some(revision) = world
        .logistics
        .write_state_for(&building.object_ref(), &mut data)?
    {
        revision as i8
    } else if world
        .production
        .write_state(building.id, &building.block, &mut data)?
    {
        world.production.state_revision(&building.block).unwrap()
    } else if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state)) =
        world.defense.states.get(&building.id)
    {
        write_build_turret(writer, state, &mut data, &|reference| {
            writer.units.building(world, reference).pos()
        })?;
        0
    } else if world.defense.write_state(building, &mut data)? {
        world.defense.state_revision(&building.block).unwrap()
    } else if world.cargo.write_state(building, &mut data)? {
        world.cargo.state_revision(&building.block).unwrap()
    } else if let Some(revision) =
        world
            .processors
            .write_state(
                building,
                block,
                &mut Writes::new(&mut data),
                &|reference| writer.units.building(world, reference).pos(),
            )?
    {
        revision as i8
    } else if world.payloads.write_state(
        building.id,
        &building.block,
        &mut data,
        &mut |out, payload| writer.write_payload(out, payload),
    )? {
        world.payloads.state_revision(&building.block).unwrap()
    } else if block.subclass.as_deref() == Some("ConstructBlock") {
        world.construction.states[&building.id].write_state(&mut data)?;
        1
    } else if let Some(legacy) = block.legacy.as_ref() {
        legacy.write_saved(&mut data)?;
        0
    } else {
        no_subclass_state(block)?;
        0
    };
    Ok(StoredBuilding { revision, data })
}
pub fn write_payload(
    writer: &EntityWriter<'_>,
    output: &mut dyn Write,
    payload: &BuildPayload,
) -> io::Result<()> {
    write_payload_scoped(writer, output, payload, EntityWriteScope::BuildPayload(payload))
}
pub(crate) fn write_payload_scoped(
    writer: &EntityWriter<'_>,
    output: &mut dyn Write,
    payload: &BuildPayload,
    scope: EntityWriteScope<'_>,
) -> io::Result<()> {
    let world = writer.world;
    let block = world.resolve_block(&payload.build.block);
    let mut data = Vec::new();
    payload.build.write_base(&mut data, writer.fog)?;
    let revision = if let Some(state) = &payload.logistics {
        state.write_saved(&mut data)? as i8
    } else if let Some(state) = &payload.production {
        world
            .production
            .write_payload_state(&payload.build.block, state, &mut data)?;
        world.production.state_revision(&block.reference()).unwrap()
    } else if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state)) =
        payload.defense.as_ref().and_then(|state| state.defense.as_ref())
    {
        write_build_turret(writer, state, &mut data, &|reference| {
            writer.building_position(reference, scope)
        })?;
        0
    } else if payload.defense.as_deref().is_some_and(|state| {
        state.defense.is_some()
            || state.turret.is_some()
            || state.point.is_some()
            || state.tractor.is_some()
    }) {
        world.defense.write_payload_state(
            &payload.build.block,
            payload.defense.as_deref().unwrap(),
            &mut data,
        )?;
        world.defense.state_revision(&block.reference()).unwrap()
    } else if let Some(state) = &payload.cargo {
        state.borrow().write(&mut data)?;
        0
    } else if let Some(state) = &payload.logic {
        state.write_saved(
            &world.processors.definitions[&payload.build.block.object_id()].borrow(),
            block.privileged,
            &mut Writes::new(&mut data),
            &|reference| writer.building_position(reference, scope),
        )?;
        state.version() as i8
    } else if let Some(state) = &payload.payloads {
        world.payloads.write_payload_state(
            &payload.build.block,
            state,
            &mut data,
            &mut |out, payload| writer.write_payload_scoped(out, payload, scope),
        )?;
        world.payloads.state_revision(&block.reference()).unwrap()
    } else if block.subclass.as_deref() == Some("SwitchBlock") {
        SwitchBlock::write_saved(&payload.build, &mut Writes::new(&mut data))?;
        1
    } else if let Some(legacy) = block.legacy.as_ref() {
        legacy.write_saved(&mut data)?;
        0
    } else {
        no_subclass_state(block)?;
        0
    };
    output.write_all(&[revision as u8])?;
    output.write_all(&data)
}
pub fn read_payload(
    reader: &mut EntityReader<'_>,
    input: &mut dyn Read,
    block_id: ContentId,
) -> io::Result<BuildPayload> {
    let world = reader.world;
    let block_reference = world.block_ref(block_id);
    let block = world.resolve_block(&block_reference);
    let mut input = Reads::new(input);
    let graph_id = if block.has_power {
        let graph = crate::world::blocks::power::PowerGraph::new();
        let id = graph.id();
        reader.power_graphs.push(graph);
        id
    } else {
        0
    };
    let mut payload = BuildPayload::new(
        block,
        0,
        (world.item_count, world.liquid_count),
        graph_id,
        world.empty_tile_ref(),
    );
    payload.defense = world
        .defense
        .create_payload_state(&mut payload.build, block, reader.time, reader.random, reader.units, &world.declared_sounds)
        .map(Box::new);
    payload.logistics = world
        .logistics
        .create_payload_state(block, world.item_count, reader.random)
        .map(Box::new);
    let revision = input.read_i8()?;
    payload.build.read_base_mapped(
        &mut input,
        block,
        (world.item_count, world.liquid_count),
        |id| reader.map(ContentType::Item, id),
        |id| reader.map(ContentType::Liquid, id),
    )?;
    if let Some(state) = payload.logistics.as_mut() {
        state.read_saved(&mut input, revision as u8)?;
        state.remap_item_ids(|id| reader.map(ContentType::Item, id));
        state.remap_liquid_ids(|id| reader.map(ContentType::Liquid, id));
        state.after_saved_read(&mut payload.build);
    } else if let Some(state) = world.production.read_payload_state(
        &block_reference,
        payload.build.tile,
        &mut input,
        revision,
    )? {
        payload.production = Some(Box::new(state));
    } else {
        let header = reader.header;
        let registry = reader.registry;
        if let Some(state) = payload.defense.as_mut() {
            if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state)) = &mut state.defense {
                read_build_turret(state, &mut input, world, reader.units, header, registry)?;
            } else {
                world.defense.read_payload_state_into(
                    &block_reference,
                    state,
                    &mut input,
                    revision,
                    |id| header.map_id(registry, ContentType::Item, id),
                    |kind, id| decode_payload_content(&world.blocks, header, registry, kind, id),
                )?;
            }
        } else if let Some(state) = world.cargo.create_state(&block_reference) {
            state
                .borrow_mut()
                .read(&mut input, &mut |id| reader.map(ContentType::Item, id))?;
            world
                .cargo
                .register_state_ref(&payload.build.object_ref(), &state);
            payload.cargo = Some(state);
        } else if let Some(handle) = world
            .processors
            .definitions
            .get(&block_reference.object_id())
        {
            let definition = handle.borrow();
            let mut state = definition.new_saved_state(
                payload.build.object_ref(),
                block.privileged,
                &world.processors.globals,
            );
            state.read_saved(&definition, block, &mut input, revision as u8)?;
            payload.logic = Some(Box::new(state));
        } else if block.subclass.as_deref() == Some("SwitchBlock") {
            SwitchBlock::read_saved(&mut payload.build, &mut input, revision as u8)?;
        } else if let Some(state) = world.payloads.read_payload_state(
            &block_reference,
            payload.build.rotation,
            &mut input,
            revision,
            &mut |input| reader.read_payload(input),
            &mut |kind, id| decode_payload_content(&world.blocks, header, registry, kind, id),
        )? {
            payload.payloads = Some(Box::new(state));
        } else if let Some(legacy) = block.legacy.as_ref() {
            legacy.read_saved(&mut input, revision as u8)?;
        } else {
            no_subclass_state(block)?;
        }
    }
    Ok(payload)
}

/// BuildingComp.readAll, shared by map loads and block network snapshots.
/// The existing canonical building has already completed create/init/created.
pub fn read_building_all(
    input: &mut dyn Read,
    world: &mut crate::core::World,
    registry: &crate::content::ContentRegistry,
    header: &super::save_version::ContentHeader,
    rules: &crate::game::Rules,
    id: crate::EntityId,
    revision: i8,
    legacy: bool,
    mut entities: Option<&mut super::map_io::MapEntityContext<'_>>,
) -> io::Result<()> {
    let reference = world.buildings[&id].object_ref();
    let block = world.buildings[&id].block.clone();
    let mut input = Reads::new(input);
    let building = world.buildings.get_mut(&id).unwrap();
    if legacy {
        super::map_io::read_legacy_base(building, &mut input, &header, registry)?;
    } else {
        building.read_base_mapped(
            &mut input,
            world.blocks.resolve(&block),
            (world.item_count, world.liquid_count),
            |id| header.map_id(registry, ContentType::Item, id),
            |id| header.map_id(registry, ContentType::Liquid, id),
        )?;
    }
    if matches!(world.defense.states.get(&id), Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(_))) {
        let mut state = world.defense.states.remove(&id).unwrap();
        let crate::world::blocks::defense::runtime::DefenseState::BuildTurret(turret) = &mut state else { unreachable!() };
        let units = &mut *entities.as_mut().unwrap().units;
        let result = read_build_turret(turret, &mut input, world, units, header, registry);
        world.defense.states.insert(id, state);
        result?;
    } else if let Some(legacy) = world.blocks.resolve(&block).legacy.as_ref() {
        legacy.read_saved(&mut input, revision as u8)?;
    } else if !world
        .logistics
        .read_state_for(&reference, &block, &mut input, revision)?
        && !world
            .production
            .read_state(id, &block, &mut input, revision)?
        && !world.defense.read_state_mapped(
            id,
            world.blocks.resolve(&block),
            &mut input,
            revision,
            &mut world.rng,
            |id| header.map_id(registry, ContentType::Item, id),
            |kind, id| decode_payload_content(&world.blocks, header, registry, kind, id),
        )?
        && !world.cargo.read_state(building, &mut input, &mut |id| {
            header.map_id(registry, ContentType::Item, id)
        })?
    {
        let handled = world.processors.read_state(
            building,
            world.blocks.resolve(&block),
            &mut input,
            revision,
        )?;
        if !handled && world.payloads.definitions.contains_key(&block.object_id()) {
            let context = entities.as_mut().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::Unsupported,
                    "payload-bearing map buildings require the entity-aware loader",
                )
            })?;
            let rotation = world.buildings[&id].rotation;
            let mut random = std::mem::replace(&mut world.rng, crate::arc::math::Rand::new(0));
            let mut power_graphs = Vec::new();
            let mut reader = super::entity_save::EntityReader {
                world,
                power_graphs: &mut power_graphs,
                units: context.units,
                registry,
                header: &header,
                random: &mut random,
                time: context.time,
            };
            let state = world.payloads.read_payload_state(
                &block,
                rotation,
                &mut input,
                revision,
                &mut |input| reader.read_payload(input),
                &mut |kind, id| decode_payload_content(&world.blocks, header, registry, kind, id),
            );
            world.rng = random;
            for graph in power_graphs {
                world.logistics.graphs.insert(graph.id(), graph);
            }
            let state = state?.unwrap();
            world.payloads.states.insert(id, state);
        }
        if !handled && world.blocks.resolve(&block).subclass.as_deref() == Some("ConstructBlock") {
            let mut state = crate::world::blocks::construct_block::ConstructState::new(
                world.block_ref(crate::content::Blocks::AIR),
            );
            state.read_state_mapped(&mut input, revision, &world.blocks, &rules, |id| {
                header.map_id(registry, ContentType::Block, id)
            })?;
            world.construction.states.insert(id, state);
        }
    }
    if let Some(state) = world.logistics.states.get_ref_mut(&reference) {
        state.remap_item_ids(|id| header.map_id(registry, ContentType::Item, id));
        state.remap_liquid_ids(|id| header.map_id(registry, ContentType::Liquid, id));
    }
    world.finish_logistics_read_for(&reference);

    Ok(())
}

pub fn building_revision(world: &crate::core::World, building: &Building) -> io::Result<i8> {
    let block = world.resolve_block(&building.block);
    if let Some(state) = world.logistics.states.get_ref(&building.object_ref()) {
        return Ok(state.revision() as i8);
    }
    if let Some(revision) = world.production.state_revision(&block.reference()) {
        return Ok(revision);
    }
    if let Some(revision) = world.defense.state_revision(&block.reference()) {
        return Ok(revision);
    }
    if let Some(revision) = world.cargo.state_revision(&block.reference()) {
        return Ok(revision);
    }
    if block.subclass.as_deref() == Some("SwitchBlock") {
        return Ok(1);
    }
    if let Some(state) = world.processors.states.get(&building.id) {
        return Ok(state.version() as i8);
    }
    if let Some(revision) = world.payloads.state_revision(&block.reference()) {
        return Ok(revision);
    }
    if block.subclass.as_deref() == Some("ConstructBlock") {
        return Ok(1);
    }
    if block.legacy.is_some() {
        return Ok(0);
    }
    no_subclass_state(block)?;
    Ok(0)
}

fn decode_payload_content(
    blocks: &crate::world::BlockStore,
    header: &super::save_version::ContentHeader,
    registry: &crate::content::ContentRegistry,
    kind: ContentType,
    id: ContentId,
) -> Option<PayloadContent> {
    let id = header.map_id(registry, kind, id)?;
    Some(match kind {
        ContentType::Block => PayloadContent::Block(blocks.current_ref(id)),
        ContentType::Unit => PayloadContent::Unit(id),
        _ => PayloadContent::Other(crate::ctype::ContentKey {
            content_type: kind,
            id,
        }),
    })
}
