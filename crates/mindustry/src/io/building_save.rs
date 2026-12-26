// Source: BuildingComp.writeAll/readAll; Payload.write/read; SaveVersion.writeMap.
use super::{
    data::{Reads, Writes},
    entity_save::{EntityReader, EntityWriter},
    save_version::{StoredBuilding, StoredMap},
};
use crate::{
    ContentId,
    ctype::ContentType,
    world::{
        Block, Building,
        blocks::{logic::SwitchBlock, payloads::BuildPayload},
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
/// Produces fresh region bytes from live tiles/buildings; never copies a previous SaveDocument.
pub fn capture_map(writer: &EntityWriter<'_>) -> io::Result<StoredMap> {
    let world = writer.world;
    let mut buildings = BTreeMap::new();
    let mut linked_building_tiles = BTreeSet::new();
    let mut data_tiles = BTreeSet::new();
    for (index, tile) in world.tiles.iter().enumerate() {
        if [tile.floor, tile.overlay, tile.block]
            .iter()
            .any(|id| world.blocks[*id as usize].save_data)
        {
            data_tiles.insert(index);
        }
        if let Some(id) = tile.build {
            let building = &world.buildings[&id];
            if building.tile == tile.pos() {
                buildings.insert(index, capture_building(writer, building)?);
            } else {
                linked_building_tiles.insert(index);
            }
        }
    }
    Ok(StoredMap {
        tiles: world.tiles.clone(),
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
    let block = world.block(building.block);
    let mut data = Vec::new();
    building.write_base(&mut data, writer.fog)?;
    let revision = if let Some(revision) = world.logistics.write_state(building.tile, &mut data)? {
        revision as i8
    } else if world
        .production
        .write_state(building.id, building.block, &mut data)?
    {
        world.production.state_revision(building.block).unwrap()
    } else if world.defense.write_state(building.id, &mut data)? {
        world.defense.state_revision(building.block).unwrap()
    } else if let Some(revision) =
        world
            .processors
            .write_state(building, block, world, &mut Writes::new(&mut data))?
    {
        revision as i8
    } else if world.payloads.write_state(
        building.id,
        building.block,
        &mut data,
        &mut |out, payload| writer.write_payload(out, payload),
    )? {
        world.payloads.state_revision(building.block).unwrap()
    } else if block.subclass.as_deref() == Some("ConstructBlock") {
        world.construction.states[&building.id].write_state(&mut data)?;
        1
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
    let world = writer.world;
    let block = world.block(payload.build.block);
    let mut data = Vec::new();
    payload.build.write_base(&mut data, writer.fog)?;
    let revision = if let Some(state) = &payload.logistics {
        state.write_saved(&mut data)? as i8
    } else if let Some(state) = &payload.production {
        world
            .production
            .write_payload_state(block.id, state, &mut data)?;
        world.production.state_revision(block.id).unwrap()
    } else if payload.defense.as_deref().is_some_and(|state| {
        state.defense.is_some() || state.turret.is_some() || state.point.is_some()
    }) {
        world.defense.write_payload_state(
            block.id,
            payload.defense.as_deref().unwrap(),
            &mut data,
        )?;
        world.defense.state_revision(block.id).unwrap()
    } else if let Some(state) = &payload.logic {
        state.write_saved(
            &world.processors.definitions[&block.id],
            block.privileged,
            &mut Writes::new(&mut data),
            &|id| world.buildings.get(&id).map(|b| b.tile),
        )?;
        state.version() as i8
    } else if let Some(state) = &payload.payloads {
        world
            .payloads
            .write_payload_state(block.id, state, &mut data, &mut |out, payload| {
                writer.write_payload(out, payload)
            })?;
        world.payloads.state_revision(block.id).unwrap()
    } else if block.subclass.as_deref() == Some("SwitchBlock") {
        SwitchBlock::write_saved(&payload.build, &mut Writes::new(&mut data))?;
        1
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
    let block = world.block(block_id);
    let mut input = Reads::new(input);
    let revision = input.read_i8()?;
    let graph = crate::world::blocks::power::PowerGraph::without_updater();
    let mut payload =
        BuildPayload::new(block, 0, (world.item_count, world.liquid_count), graph.id());
    payload.build.read_base_mapped(
        &mut input,
        block,
        (world.item_count, world.liquid_count),
        |id| reader.map(ContentType::Item, id),
        |id| reader.map(ContentType::Liquid, id),
    )?;
    if let Some(definition) = world.logistics.definitions.get(&block_id) {
        let mut state = definition.state(world.item_count);
        state.read_saved(&mut input, revision as u8)?;
        state.remap_item_ids(|id| reader.map(ContentType::Item, id));
        state.after_saved_read(&mut payload.build);
        payload.logistics = Some(Box::new(state));
    } else if let Some(state) =
        world
            .production
            .read_payload_state(block_id, payload.build.tile, &mut input, revision)?
    {
        payload.production = Some(Box::new(state));
    } else {
        let header = reader.header;
        let registry = reader.registry;
        if let Some(state) = world.defense.read_payload_state(
            block_id,
            &mut input,
            revision,
            reader.random,
            |id| header.map_id(registry, ContentType::Item, id),
        )? {
            payload.defense = Some(Box::new(state));
        } else if let Some(definition) = world.processors.definitions.get(&block_id) {
            let mut state = definition.new_saved_state(
                payload.build.id,
                block.privileged,
                &world.processors.globals,
            );
            state.read_saved(definition, block, &mut input, revision as u8)?;
            payload.logic = Some(Box::new(state));
        } else if block.subclass.as_deref() == Some("SwitchBlock") {
            SwitchBlock::read_saved(&mut payload.build, &mut input, revision as u8)?;
        } else if let Some(state) = world.payloads.read_payload_state(
            block_id,
            payload.build.rotation,
            &mut input,
            revision,
            &mut |input| reader.read_payload(input),
            &mut |kind, id| header.map_id(registry, kind, id),
        )? {
            payload.payloads = Some(Box::new(state));
        } else {
            no_subclass_state(block)?;
        }
    }
    Ok(payload)
}
