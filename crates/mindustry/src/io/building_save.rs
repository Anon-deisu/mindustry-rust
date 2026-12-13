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
            payloads::{BuildPayload, BuildingOwnedState, PayloadContent},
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
    lifecycle: &dyn super::entity_save::EntityReadLifecycle,
) -> io::Result<()> {
    let id = units.block_units.iter()
        .find_map(|(&id, proxy)| (proxy.unit.reference == state.unit).then_some(id)).unwrap();
    let mut proxy = units.block_units.remove(&id).unwrap();
    let result = state.read_state(input, &mut proxy.unit, |input| {
        super::type_io::read_plans(
            &mut Reads::new(input), world, units, header, registry,
            &|key| lifecycle.tech_node(
                &world.blocks, &world.team_entries, &world.items, &world.liquids,
                units, key,
            ),
        )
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
    write_payload_scoped(writer, output, &payload.build, EntityWriteScope::Canonical)
}
pub(crate) fn write_payload_scoped(
    writer: &EntityWriter<'_>,
    output: &mut dyn Write,
    reference: &crate::world::BuildingRef,
    scope: EntityWriteScope<'_>,
) -> io::Result<()> {
    let owned = match scope {
        EntityWriteScope::BuildingOwnedState(state) if state.build.reference == *reference => Some(state),
        _ => writer.units.building_owned_state(writer.world, reference),
    };
    if let Some(owned) = owned {
        write_owned_payload_scoped(writer, output, owned, EntityWriteScope::BuildingOwnedState(owned))
    } else {
        let building = writer.units.building(writer.world, reference);
        let stored = capture_building(writer, building)?;
        output.write_all(&[stored.revision as u8])?;
        output.write_all(&stored.data)
    }
}
fn write_owned_payload_scoped(
    writer: &EntityWriter<'_>,
    output: &mut dyn Write,
    payload: &BuildingOwnedState,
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
    let block_reference = reader.world.block_ref(block_id);
    let mut input = Reads::new(input);
    let graph_id = if reader.world.blocks.resolve(&block_reference).has_power {
        let graph = crate::world::blocks::power::PowerGraph::new();
        let id = graph.id();
        reader.power_graphs.push(graph);
        id
    } else { 0 };
    let mut payload = BuildingOwnedState::new(
        reader.world.blocks.resolve(&block_reference), 0,
        (reader.world.item_count, reader.world.liquid_count),
        graph_id, reader.world.empty_tile_ref(), &reader.world.liquids,
    );
    payload.defense = reader.world.defense.create_payload_state(
        &mut payload.build, reader.world.blocks.resolve(&block_reference),
        reader.time, &mut reader.world.rng, reader.units, &reader.registry.item_builtin_reference(crate::content::Items::COPPER), &reader.world.declared_sounds,
    ).map(Box::new);
    payload.logistics = reader.world.logistics.create_payload_state(
        reader.world.blocks.resolve(&block_reference), reader.world.item_count, &mut reader.world.rng,
    ).map(Box::new);
    let revision = input.read_i8()?;
    let header = reader.header;
    let registry = reader.registry;
    payload.build.read_base_mapped(
        &mut input, reader.world.blocks.resolve(&block_reference),
        (reader.world.item_count, reader.world.liquid_count), &reader.world.liquids,
        |id| header.map_id(registry, ContentType::Item, id).map(|id| registry.item_reference(id)),
        |id| header.map_id(registry, ContentType::Liquid, id).map(|id| registry.liquid_reference(id)),
    )?;
    if let Some(state) = payload.logistics.as_mut() {
        state.read_saved(&mut input, revision as u8,
            &mut |id| header.map_id(registry, ContentType::Item, id).map(|id| registry.item_reference(id)),
            &mut |id| header.map_id(registry, ContentType::Liquid, id).map(|id| registry.liquid_reference(id)))?;
        state.remap_item_ids(|id| reader.map(ContentType::Item, id));
        state.after_saved_read(&mut payload.build, &reader.world.items);
    } else if let Some(state) = reader.world.production.read_payload_state(
        &block_reference, payload.build.tile, &mut input, revision,
    )? {
        payload.production = Some(Box::new(state));
    } else if let Some(state) = payload.defense.as_mut() {
        if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state)) = &mut state.defense {
            read_build_turret(
                state, &mut input, reader.world, reader.units, header, registry,
                &*reader.lifecycle,
            )?;
        } else {
            reader.world.defense.read_payload_state_into(
                &block_reference, state, &mut input, revision,
                |id| header.map_id(registry, ContentType::Item, id).map(|id| registry.item_reference(id)),
                |kind, id| decode_payload_content(&reader.world.blocks, header, registry, kind, id),
            )?;
        }
    } else if let Some(state) = reader.world.cargo.create_state(&block_reference) {
        state.borrow_mut().read(&mut input, &mut |id| reader.map(ContentType::Item, id).map(|id| registry.item_reference(id)))?;
        reader.world.cargo.register_state_ref(&payload.build.object_ref(), &state);
        payload.cargo = Some(state);
    } else if let Some(handle) = reader.world.processors.definitions.get(&block_reference.object_id()) {
        let definition = handle.borrow();
        let block = reader.world.blocks.resolve(&block_reference);
        let mut state = definition.new_saved_state(payload.build.object_ref(), block.privileged, &reader.world.processors.globals);
        let blocks = &reader.world.blocks;
        let team_entries = &reader.world.team_entries;
        let items = &reader.world.items;
        let liquids = &reader.world.liquids;
        let units = &*reader.units;
        let lifecycle = &*reader.lifecycle;
        state.read_saved(
            &definition, &payload.build, reader.world, &lifecycle.rules().borrow(),
            &mut input, revision as u8, registry,
            &|kind, id| header.map_id(registry, kind, id),
            &|key| {
                let Some(id) = header.map_id(registry, key.content_type, key.id) else {
                    return Ok(None);
                };
                lifecycle.tech_node(
                    blocks, team_entries, items, liquids, units,
                    crate::ctype::ContentKey { id, ..key },
                )
            },
        )?;
        payload.logic = Some(Box::new(state));
    } else if reader.world.blocks.resolve(&block_reference).subclass.as_deref() == Some("SwitchBlock") {
        SwitchBlock::read_saved(&mut payload.build, &mut input, revision as u8)?;
    } else if let Some(handle) = reader.world.payloads.definitions.get(&block_reference.object_id()).cloned() {
        let state = reader.world.payloads.create_payload_state(&block_reference, payload.build.rotation).unwrap();
        payload.payloads = Some(Box::new(crate::world::blocks::payloads::PayloadRuntime::read_payload_state_fields(
            &handle, state, &mut input, revision, reader,
        )?));
    } else {
        let block = reader.world.blocks.resolve(&block_reference);
        if let Some(legacy) = block.legacy.as_ref() {
            legacy.read_saved(&mut input, revision as u8)?;
        } else { no_subclass_state(block)?; }
    }
    let reference = payload.build.object_ref();
    reader.world.retain_removed_building(payload);
    reader.lifecycle.update_conveyor_after_read(
        reader.world, reader.units, reader.combat, &reference, reader.delta,
    )?;
    Ok(BuildPayload::new(reference))
}

/// BuildingComp.readAll, shared by map loads and block network snapshots.
/// The existing canonical building has already completed create/init/created.
/// Reads fields into the same Building's actual payload-state owner. No state
/// borrow spans nested Payload.read, which may synchronously move this receiver.
struct LivePayloadStateReader<'reader, 'world> {
    reader: &'reader mut EntityReader<'world>,
    receiver: crate::world::BuildingRef,
}
impl crate::world::blocks::payloads::state_io::PayloadReadContext
    for LivePayloadStateReader<'_, '_>
{
    fn read_payload(&mut self, input: &mut dyn Read) -> io::Result<Option<crate::world::blocks::payloads::PayloadRef>> {
        self.reader.read_payload(input)
    }
    fn map_content(&mut self, kind: ContentType, id: ContentId) -> Option<PayloadContent> {
        decode_payload_content(&self.reader.world.blocks, self.reader.header, self.reader.registry, kind, id)
    }
    fn payload_content(&mut self, payload: &crate::world::blocks::payloads::PayloadRef) -> PayloadContent {
        crate::world::blocks::payloads::state_io::PayloadReadContext::payload_content(self.reader, payload)
    }
}
impl crate::world::blocks::payloads::state_io::PayloadStateReadContext
    for LivePayloadStateReader<'_, '_>
{
    fn with_state<R>(
        &mut self,
        op: impl FnOnce(&mut crate::world::blocks::payloads::PayloadState) -> R,
    ) -> R {
        crate::world::building_ref::with_building_ref(
            self.reader.world,
            self.reader.units,
            &self.receiver,
            |target, world, _| match target {
                crate::world::building_ref::BuildingRefTarget::Live(id) => {
                    op(world.payloads.states.get_mut(&id).unwrap())
                }
                crate::world::building_ref::BuildingRefTarget::Payload(payload) => {
                    op(payload.payloads.as_deref_mut().unwrap())
                }
            },
        )
    }
}

pub fn read_building_all(
    input: &mut dyn Read,
    world: &mut crate::core::World,
    registry: &crate::content::ContentRegistry,
    header: &super::save_version::ContentHeader,
    id: crate::EntityId,
    revision: i8,
    legacy: bool,
    entities: &mut super::map_io::MapEntityContext<'_>,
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
            (world.item_count, world.liquid_count), &world.liquids,
            |id| header.map_id(registry, ContentType::Item, id).map(|id| registry.item_reference(id)),
            |id| header.map_id(registry, ContentType::Liquid, id).map(|id| registry.liquid_reference(id)),
        )?;
    }
    if matches!(world.defense.states.get(&id), Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(_))) {
        let mut state = world.defense.states.remove(&id).unwrap();
        let crate::world::blocks::defense::runtime::DefenseState::BuildTurret(turret) = &mut state else { unreachable!() };
        let units = &mut *entities.units;
        let result = read_build_turret(
            turret, &mut input, world, units, header, registry,
            &*entities.lifecycle,
        );
        world.defense.states.insert(id, state);
        result?;
    } else if let Some(legacy) = world.blocks.resolve(&block).legacy.as_ref() {
        legacy.read_saved(&mut input, revision as u8)?;
    } else if !world
        .logistics
        .read_state_for(&reference, &block, &mut input, revision,
            &mut |id| header.map_id(registry, ContentType::Item, id).map(|id| registry.item_reference(id)),
            &mut |id| header.map_id(registry, ContentType::Liquid, id).map(|id| registry.liquid_reference(id)))?
        && !world
            .production
            .read_state(id, &block, &mut input, revision)?
        && !world.defense.read_state_mapped(
            id,
            world.blocks.resolve(&block),
            &mut input,
            revision,
            &mut world.rng,
            |id| header.map_id(registry, ContentType::Item, id).map(|id| registry.item_reference(id)),
            |kind, id| decode_payload_content(&world.blocks, header, registry, kind, id),
        )?
        && !world.cargo.read_state(building, &mut input, &mut |id| {
            header.map_id(registry, ContentType::Item, id).map(|id| registry.item_reference(id))
        })?
    {
        let units = &*entities.units;
        let lifecycle = &*entities.lifecycle;
        let handled = crate::world::blocks::logic::runtime::LogicRuntime::read_state(
            world,
            id,
            &mut input,
            revision,
            &lifecycle.rules().borrow(),
            registry,
            &|kind, id| header.map_id(registry, kind, id),
            &|world, key| {
                let Some(id) = header.map_id(registry, key.content_type, key.id) else {
                    return Ok(None);
                };
                lifecycle.tech_node(
                    &world.blocks, &world.team_entries, &world.items, &world.liquids, units,
                    crate::ctype::ContentKey { id, ..key },
                )
            },
        )?;
        if !handled && world.payloads.definitions.contains_key(&block.object_id()) {
            let handle = world.payloads.definitions[&block.object_id()].clone();
            let mut power_graphs = Vec::new();
            let result = {
                let mut reader = super::entity_save::EntityReader {
                    world: &mut *world,
                    lifecycle: &mut *entities.lifecycle,
                    power_graphs: &mut power_graphs,
                    units: &mut *entities.units,
                    combat: &mut *entities.combat,
                    registry,
                    header,
                    time: entities.time,
                    delta: entities.delta,
                };
                let mut cursor = LivePayloadStateReader {
                    reader: &mut reader,
                    receiver: reference.clone(),
                };
                crate::world::blocks::payloads::PayloadRuntime::read_payload_state_in_place(
                    &handle, &mut input, revision, &mut cursor,
                )
            };
            for graph in power_graphs { world.logistics.graphs.insert(graph.id(), graph); }
            result?;
        }
        if !handled && world.blocks.resolve(&block).subclass.as_deref() == Some("ConstructBlock") {
            // ConstructBuild.read updates the existing receiver on readSync. Only
            // a fresh map load needs a new state; prevBuild and mode are not on the wire.
            let blocks = &world.blocks;
            let state = world.construction.states.entry(id).or_insert_with(|| {
                crate::world::blocks::construct_block::ConstructState::new(
                    blocks.current_ref(crate::content::Blocks::AIR),
                )
            });
            state.read_state_mapped(
                &mut input, revision, blocks, &entities.lifecycle.rules().borrow(),
                |id| header.map_id(registry, ContentType::Block, id),
            )?;
        }
    }
    if let Some(state) = world.logistics.states.get_ref_mut(&reference) {
        state.remap_item_ids(|id| header.map_id(registry, ContentType::Item, id));
    }
    world.finish_logistics_read_for(&reference);
    if matches!(
        world.logistics.states.get_ref(&reference),
        Some(crate::world::blocks::distribution::runtime::LogisticsState::Conveyor(_))
    ) {
        entities.lifecycle.update_conveyor_after_read(
            world, entities.units, entities.combat, &reference, entities.delta,
        )?;
    }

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

pub(crate) fn decode_payload_content(
    blocks: &crate::world::BlockStore,
    header: &super::save_version::ContentHeader,
    registry: &crate::content::ContentRegistry,
    kind: ContentType,
    id: ContentId,
) -> Option<PayloadContent> {
    let id = header.map_id(registry, kind, id)?;
    Some(match kind {
        ContentType::Block => PayloadContent::Block(blocks.current_ref(id)),
        ContentType::Unit => PayloadContent::Unit(registry.unit_reference(id)),
        _ => PayloadContent::Other(crate::ctype::ContentKey {
            content_type: kind,
            id,
        }),
    })
}
