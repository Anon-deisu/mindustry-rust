// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/payloads/Payload.java
// Source: core/src/mindustry/world/blocks/ConstructBlock.java (ConstructBuild)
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
        Block, BlockClass, Building,
        blocks::{
            logic::SwitchBlock,
            payloads::{BuildPayload, PayloadContent, PayloadSlot, PayloadState},
        },
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Write},
};

// Block.initBuilding chooses a plain Building for PowerBlock, PowerDistributor
// and for environment definitions made updateable by a mod.
fn no_subclass_state(world: &crate::core::World, block: &Block) -> io::Result<()> {
    let reference = block.reference();
    if world.environment.definitions.contains_key(&reference.object_id())
        || matches!(
            world.blocks.class(&reference),
            BlockClass::PowerBlock | BlockClass::PowerDistributor
        )
    {
        return Ok(());
    }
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
    state.write_state(
        output,
        writer.units.unit(writer.world, &state.unit),
        |output, plans| {
            let plans: Vec<_> = plans.iter().cloned().collect();
            super::type_io::write_plans(&mut Writes::new(output), Some(&plans), position)
        },
    )
}

fn read_build_turret(
    state: &mut crate::world::blocks::defense::build_turret::BuildTurretBuild,
    input: &mut impl Read,
    world: &crate::core::World,
    units: &mut crate::entities::UnitWorld,
    header: &super::save_version::ContentHeader,
    registry: &crate::content::ContentRegistry,
) -> io::Result<()> {
    let id = units
        .block_units
        .iter()
        .find_map(|(&id, proxy)| (proxy.unit.reference == state.unit).then_some(id))
        .unwrap();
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
            if building.tile_ref_opt() == Some(&tile.object_ref()) {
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
    building.write_base(&mut data, writer.fog, world, |reference| {
        writer.units.building(world, reference)
    })?;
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
    } else if let Some(revision) = world.processors.write_state(
        building,
        block,
        &mut Writes::new(&mut data),
        &|reference| writer.units.building(world, reference).pos(),
    )? {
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
        no_subclass_state(world, block)?;
        0
    };
    Ok(StoredBuilding { revision, data })
}
pub fn write_payload(
    writer: &EntityWriter<'_>,
    output: &mut dyn Write,
    payload: &BuildPayload,
) -> io::Result<()> {
    write_payload_scoped(
        writer,
        output,
        payload,
        EntityWriteScope::BuildPayload(payload),
    )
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
    payload.build.write_base(&mut data, writer.fog, world, |reference| {
        writer.building_in_scope(reference, scope)
    })?;
    let revision = if let Some(state) = &payload.logistics {
        state.write_saved(&mut data)? as i8
    } else if let Some(state) = &payload.production {
        world
            .production
            .write_payload_state(&payload.build.block, state, &mut data)?;
        world.production.state_revision(&block.reference()).unwrap()
    } else if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state)) =
        payload
            .defense
            .as_ref()
            .and_then(|state| state.defense.as_ref())
    {
        write_build_turret(writer, state, &mut data, &|reference| {
            writer.building_position(reference, scope)
        })?;
        0
    } else if let Some(state) = payload.defense.as_deref().filter(|state| {
        state.defense.is_some() || state.base_turret().is_some()
    }) {
        world.defense.write_payload_state(&payload.build.block, state, &mut data)?;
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
    } else if let Some(state) = &payload.construction {
        state.write_state(&mut data)?;
        1
    } else if block.subclass.as_deref() == Some("SwitchBlock") {
        SwitchBlock::write_saved(&payload.build, &mut Writes::new(&mut data))?;
        1
    } else if let Some(legacy) = block.legacy.as_ref() {
        legacy.write_saved(&mut data)?;
        0
    } else {
        no_subclass_state(world, block)?;
        0
    };
    output.write_all(&[revision as u8])?;
    output.write_all(&data)
}
pub fn read_payload(
    reader: &mut EntityReader<'_, '_, '_>,
    input: &mut dyn Read,
    block_id: ContentId,
) -> io::Result<BuildPayload> {
    let world = &mut *reader.world;
    let block_reference = world.block_ref(block_id);
    let mut payload = BuildPayload::create(
        world,
        reader.units,
        &block_reference,
        crate::game::team::DERELICT,
    );
    let block = world.resolve_block(&block_reference);
    let header = reader.header;
    let registry = reader.registry;
    let mut input = Reads::new(input);
    let revision = input.read_i8()?;
    payload.build.read_base_mapped(
        &mut input,
        block,
        &world.tiles,
        (world.item_count, world.liquid_count),
        |id| header.map_id(registry, ContentType::Item, id),
        |id| header.map_id(registry, ContentType::Liquid, id),
    )?;
    if let Some(state) = payload.logistics.as_mut() {
        state.read_saved(&mut input, revision as u8)?;
        state.remap_item_ids(|id| header.map_id(registry, ContentType::Item, id));
        state.remap_liquid_ids(|id| header.map_id(registry, ContentType::Liquid, id));
        state.after_saved_read(&mut payload.build);
        if let crate::world::blocks::distribution::runtime::LogisticsState::Conveyor(conveyor) =
            state.as_mut()
        {
            conveyor.after_payload_read(world, &mut payload.build, reader.units.last_delta);
        }
    } else if let Some(state) = payload.production.as_mut() {
        world.production.read_payload_state(&block_reference, state, &mut input, revision)?;
    } else if let Some(state) = payload.defense.as_mut() {
        if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state)) =
            &mut state.defense
        {
            read_build_turret(state, &mut input, world, reader.units, header, registry)?;
        } else {
            world.defense.read_payload_state_into(
                &block_reference,
                state,
                &mut input,
                revision,
                |id| header.map_id(registry, ContentType::Item, id),
                |kind, id| decode_payload_content(header, registry, kind, id),
            )?;
        }
    } else if let Some(state) = &payload.cargo {
        state.borrow_mut().read(&mut input, &mut |id| {
            header.map_id(registry, ContentType::Item, id)
        })?;
    } else if let Some(state) = payload.logic.as_mut() {
        let definition = world.processors.definitions[&block_reference.object_id()].borrow();
        state.read_saved(&definition, block, &mut input, revision as u8, &|object| {
            header.resolve_boxed_object(registry, &world.blocks, object)
        })?;
    } else if block.subclass.as_deref() == Some("SwitchBlock") {
        SwitchBlock::read_saved(&mut payload.build, &mut input, revision as u8)?;
    } else if let Some(state) = payload.payloads.as_mut() {
        read_payload_fields(reader, state, &block_reference, &mut input, revision)?;
    } else if let Some(state) = payload.construction.as_mut() {
        state.read_state_mapped(
            &mut input,
            revision,
            &world.blocks,
            &reader.frame.state.rules,
            |id| header.map_id(registry, ContentType::Block, id),
        )?;
    } else if let Some(legacy) = block.legacy.as_ref() {
        legacy.read_saved(&mut input, revision as u8)?;
    } else {
        no_subclass_state(world, block)?;
    }
    payload.build.bind_tile_ref(reader.world.empty_tile_ref());
    Ok(payload)
}

fn read_payload_fields(
    reader: &mut EntityReader<'_, '_, '_>,
    state: &mut PayloadState,
    block: &crate::ctype::ContentRef,
    input: &mut dyn Read,
    revision: i8,
) -> io::Result<()> {
    let definition = reader.world.payloads.definitions[&block.object_id()].clone();
    let header = reader.header;
    let registry = reader.registry;
    // Player.unit and other references can still point into the old payload
    // while the incoming payload calls UnitComp.afterRead.
    for slot in [PayloadSlot::Main, PayloadSlot::Deconstructing] {
        if let Some(previous) = state.take_slot(slot) {
            reader.units.retire_payload(reader.world, previous);
        }
    }
    state.read_fields(
        &definition,
        input,
        revision,
        &mut |input| reader.read_payload(input),
        &mut |kind, id| decode_payload_content(header, registry, kind, id),
    )
}

/// BuildingComp.readAll, shared by map loads and block network snapshots.
/// The existing canonical building has already completed create/init/created.
pub fn read_building_all(
    input: &mut dyn Read,
    reader: &mut EntityReader<'_, '_, '_>,
    id: crate::EntityId,
    revision: i8,
    legacy: bool,
) -> io::Result<()> {
    let world = &mut *reader.world;
    let registry = reader.registry;
    let header = reader.header;
    let reference = world.buildings[&id].object_ref();
    let block = world.buildings[&id].block.clone();
    let mut input = Reads::new(input);
    let building = world.buildings.get_mut(&id).unwrap();
    if legacy {
        super::map_io::read_legacy_base(building, &mut input, header, registry)?;
    } else {
        building.read_base_mapped(
            &mut input,
            world.blocks.resolve(&block),
            &world.tiles,
            (world.item_count, world.liquid_count),
            |id| header.map_id(registry, ContentType::Item, id),
            |id| header.map_id(registry, ContentType::Liquid, id),
        )?;
    }
    if matches!(
        world.defense.states.get(&id),
        Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(_))
    ) {
        let mut state = world.defense.states.remove(&id).unwrap();
        let crate::world::blocks::defense::runtime::DefenseState::BuildTurret(turret) = &mut state
        else {
            unreachable!()
        };
        let result = read_build_turret(turret, &mut input, world, reader.units, header, registry);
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
            |kind, id| decode_payload_content(header, registry, kind, id),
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
            &|object| header.resolve_boxed_object(registry, &world.blocks, object),
        )?;
        if !handled && world.payloads.definitions.contains_key(&block.object_id()) {
            let mut state = world.payloads.states.remove(&id).unwrap();
            let result = read_payload_fields(reader, &mut state, &block, &mut input, revision);
            reader.world.payloads.states.insert(id, state);
            result?;
        } else if !handled && world.blocks.resolve(&block).subclass.as_deref() == Some("ConstructBlock") {
            // ConstructBuild.read updates the existing instance, including
            // retaining previous/current and accumulators for -1 sentinels.
            world.construction.states.get_mut(&id).unwrap().read_state_mapped(
                &mut input,
                revision,
                &world.blocks,
                &reader.frame.state.rules,
                |id| header.map_id(registry, ContentType::Block, id),
            )?;
        }
    }
    if let Some(state) = reader.world.logistics.states.get_ref_mut(&reference) {
        state.remap_item_ids(|id| header.map_id(registry, ContentType::Item, id));
        state.remap_liquid_ids(|id| header.map_id(registry, ContentType::Liquid, id));
    }
    reader.world.finish_logistics_read_for(&reference);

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
    no_subclass_state(world, block)?;
    Ok(0)
}

fn decode_payload_content(
    header: &super::save_version::ContentHeader,
    registry: &crate::content::ContentRegistry,
    kind: ContentType,
    id: ContentId,
) -> Option<PayloadContent> {
    let id = header.map_id(registry, kind, id)?;
    Some(match kind {
        ContentType::Block => PayloadContent::Block(registry.block_reference(id)),
        ContentType::Unit => PayloadContent::Unit(id),
        _ => PayloadContent::Other(crate::ctype::ContentKey {
            content_type: kind,
            id,
        }),
    })
}
