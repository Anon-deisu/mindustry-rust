// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/versions/LegacySaveVersion.java
// Source: core/src/mindustry/io/versions/ShortChunkSaveVersion.java
use super::{
    data::{Reads, Writes},
    save_file_reader::{
        CustomChunk, map_fallback, read_chunk, skip_chunk, skip_legacy_short_chunk, write_chunk,
    },
    type_io,
};
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry},
    core::{Logic, World},
    ctype::{ContentRef, ContentType},
    game::{BlockPlan, team::SHARDED},
    world::{Tile, TileRef},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Write},
};

pub const MAX_MAP_SIZE: i32 = 8192;

#[derive(Clone, Debug)]
pub struct ContentHeader {
    pub entries: Vec<(ContentType, Vec<String>)>,
    pub mapped: Option<BTreeMap<ContentType, Vec<Option<ContentId>>>>,
}
impl ContentHeader {
    pub fn install_mapper(&mut self, registry: &ContentRegistry) {
        self.mapped = Some(self.resolve(registry));
    }
    /// TypeIO.readObject with the temporary mapper and box=true. Content
    /// binds now; only UnitBox and BuildingBox await the owner's afterReadAll.
    pub(crate) fn resolve_boxed_object(
        &self,
        content: &type_io::ObjectContent<'_>,
        units: &crate::entities::UnitWorld,
        mut object: type_io::WireObject,
    ) -> io::Result<type_io::Object> {
        type_io::map_wire_content(&mut object, &|kind, id| self.map_id(content.registry, kind, id))?;
        object.validate_block_tech_nodes(content.blocks)?;
        let mut object = object.resolve_blocks(content.blocks, Some);
        type_io::resolve_object_content(&mut object, content.registry, content.blocks, &|key| {
            content.tech_node_exists(units, key)
        })?;
        Ok(object)
    }
    /// ContentLoader.getByID with SaveVersion's temporary mapper installed.
    /// Missing mapped names resolve to live ID 0; negative references remain null.
    pub fn map_id(
        &self,
        registry: &ContentRegistry,
        kind: ContentType,
        id: ContentId,
    ) -> Option<ContentId> {
        if id < 0 {
            return None;
        }
        if let Some(mapped) = &self.mapped {
            if let Some(values) = mapped.get(&kind).filter(|values| !values.is_empty()) {
                return Some(values.get(id as usize).copied().flatten().unwrap_or(0));
            }
            return ((id as usize) < registry.count(kind)).then_some(id);
        }
        match self
            .entries
            .iter()
            .find(|(entry, names)| *entry == kind && !names.is_empty())
        {
            Some((_, names)) => {
                if let Some(mapped) = names.get(id as usize).and_then(|name| {
                    registry.id(
                        kind,
                        if kind == ContentType::Block {
                            map_fallback(name)
                        } else {
                            name
                        },
                    )
                }) {
                    return Some(mapped);
                }
                registry
                    .names(kind)
                    .first()
                    .expect("ContentLoader mapped-content default requires ID 0");
                Some(0)
            }
            None => ((id as usize) < registry.count(kind)).then_some(id),
        }
    }
    pub fn resolve(
        &self,
        registry: &ContentRegistry,
    ) -> BTreeMap<ContentType, Vec<Option<ContentId>>> {
        self.entries
            .iter()
            .map(|(kind, names)| {
                (
                    *kind,
                    names
                        .iter()
                        .map(|name| {
                            registry.id(
                                *kind,
                                if *kind == ContentType::Block {
                                    map_fallback(name)
                                } else {
                                    name
                                },
                            )
                        })
                        .collect(),
                )
            })
            .collect()
    }
    pub fn name(&self, kind: ContentType, id: ContentId) -> Option<&str> {
        self.entries
            .iter()
            .find(|(entry, _)| *entry == kind)?
            .1
            .get(id as usize)
            .map(String::as_str)
    }
}
pub fn read_content_header<R: Read>(input: &mut Reads<R>) -> io::Result<ContentHeader> {
    let mapped = input.read_u8()?;
    let mut entries = Vec::with_capacity(mapped as usize);
    for _ in 0..mapped {
        let ordinal = input.read_u8()?;
        let kind = ContentType::from_ordinal(ordinal).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unknown content type: {ordinal}"),
            )
        })?;
        let total = type_io::array_length(input.read_i16()? as i32)?;
        let names = (0..total)
            .map(|_| input.read_utf())
            .collect::<io::Result<_>>()?;
        entries.push((kind, names));
    }
    Ok(ContentHeader {
        entries,
        mapped: None,
    })
}
pub fn write_content_header<W: Write>(
    output: &mut Writes<W>,
    header: &ContentHeader,
) -> io::Result<()> {
    output.write_u8(header.entries.len() as u8)?;
    for (kind, names) in &header.entries {
        output.write_u8(*kind as u8)?;
        output.write_i16(names.len() as i16)?;
        for name in names {
            output.write_utf(name)?;
        }
    }
    Ok(())
}

/// Size rejection occurs before WorldContext.begin or any allocation.
pub(super) fn read_map_dimensions<R: Read>(input: &mut Reads<R>) -> io::Result<(i32, i32)> {
    let width = input.read_u16()? as i32;
    let height = input.read_u16()? as i32;
    if width > MAX_MAP_SIZE || height > MAX_MAP_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Map is too large: {width}x{height}"),
        ));
    }
    Ok((width, height))
}

/// Context operations from SaveVersion.readMap. The live world and MapIO's
/// reusable CachedTile consume the same runs, versions and chunk framing.
pub(super) trait MapContext {
    fn world(&self) -> &World;
    fn create(
        &mut self,
        x: i32,
        y: i32,
        floor: ContentId,
        overlay: ContentId,
        has_overlay: bool,
    ) -> io::Result<()>;
    fn tile(&mut self, index: usize) -> TileRef;
    fn tile_mut(&mut self, tile: &TileRef) -> &mut Tile;
    fn set_block(
        &mut self,
        tile: &TileRef,
        block: &ContentRef,
        mode: BlockRead,
    ) -> io::Result<()>;
    fn read_building<R: Read>(
        &mut self,
        tile: &TileRef,
        input: &mut Reads<R>,
        map: &MapInput<'_>,
        length: i32,
        revision: i8,
    ) -> io::Result<()>;
    fn on_read_tile_data(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn on_read_building(&mut self) {}
}

/// Only the first setBlock on a center enables and collects a building.
/// Legacy saves may already have filled this position from another center.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BlockRead {
    Center,
    LegacyCenter,
    SetOnly,
}

pub(super) struct MapInput<'a> {
    pub version: i32,
    pub header: &'a ContentHeader,
    pub registry: &'a ContentRegistry,
}

impl MapInput<'_> {
    fn block(&self, id: ContentId) -> ContentId {
        self.header.map_id(self.registry, ContentType::Block, id).unwrap_or(Blocks::AIR)
    }

    /// Dimensions have already been read before the context's begin/resize.
    pub fn read_tiles<R: Read>(
        &self,
        input: &mut Reads<R>,
        width: i32,
        height: i32,
        context: &mut impl MapContext,
    ) -> io::Result<()> {
        let size = (width * height) as usize;
        let mut index = 0;
        while index < size {
            let mut floor = self.block(input.read_i16()?);
            let overlay_id = input.read_i16()?;
            let overlay = self.block(overlay_id);
            let end = index + input.read_u8()? as usize + 1;
            if end > size {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "floor run exceeds world size"));
            }
            if floor == Blocks::AIR {
                // WorldContext.create applies the temporary mapper to stone.id again.
                floor = self.block(Blocks::STONE);
            }
            for i in index..end {
                context.create(i as i32 % width, i as i32 / width, floor, overlay, overlay_id != 0)?;
            }
            index = end;
        }

        let legacy = self.version <= 3;
        let mode = if legacy { BlockRead::LegacyCenter } else { BlockRead::Center };
        index = 0;
        while index < size {
            let block = context.world().block_ref(self.block(input.read_i16()?));
            let tile = context.tile(index);
            let flags = if legacy { 0 } else { input.read_u8()? };
            let has_building = if legacy {
                context.world().resolve_block(&block).has_building()
            } else {
                flags & 1 != 0
            };
            let old_data = self.version <= 9 && flags & 2 != 0;
            let has_data = flags & 4 != 0;
            let data = if has_data {
                Some((input.read_i8()?, input.read_i8()?, input.read_i8()?, input.read_i32()?))
            } else {
                None
            };
            let center = legacy || !has_building || input.read_bool()?;
            if center {
                context.set_block(&tile, &block, mode)?;
            }
            // setBlock can reset tile data, so this must happen afterwards.
            if let Some((block_data, floor, overlay, extra)) = data {
                let current = context.tile_mut(&tile);
                current.data = block_data;
                current.floor_data = floor;
                current.overlay_data = overlay;
                current.extra_data = extra;
                context.on_read_tile_data()?;
            }
            if has_building {
                if center {
                    if context.world().resolve_block(&block).has_building() {
                        let result = (|| {
                            let length = if self.version <= 9 {
                                i32::from(input.read_u16()?)
                            } else {
                                input.read_i32()?
                            };
                            let revision = input.read_i8()?;
                            context.read_building(&tile, input, self, length, revision)
                        })();
                        result.map_err(|error| {
                            io::Error::new(
                                error.kind(),
                                format!(
                                    "Failed to read tile entity of block: {}: {error}",
                                    context.world().resolve_block(&block).name
                                ),
                            )
                        })?;
                    } else if self.version <= 9 {
                        skip_legacy_short_chunk(input)?;
                    } else {
                        skip_chunk(input)?;
                    }
                    context.on_read_building();
                }
            } else if old_data {
                context.set_block(&tile, &block, BlockRead::SetOnly)?;
                context.tile_mut(&tile).data = input.read_i8()?;
            } else if !has_data {
                let end = index + input.read_u8()? as usize + 1;
                if end > size {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "block run exceeds world size"));
                }
                if !legacy || block.id() != Blocks::AIR {
                    for i in index + 1..end {
                        let next = context.tile(i);
                        context.set_block(&next, &block, BlockRead::SetOnly)?;
                    }
                }
                index = end;
                continue;
            }
            index += 1;
        }
        Ok(())
    }
}

/// SaveVersion.writeMap traverses the same grid for the floor and block
/// passes. Only center tiles call a building's version() and writeAll().
pub fn write_map<W: Write>(
    output: &mut Writes<W>,
    writer: &super::entity_save::EntityWriter<'_>,
) -> io::Result<()> {
    let world = writer.world;
    let tiles = &world.tiles.array;
    output.write_i16(world.width() as i16)?;
    output.write_i16(world.height() as i16)?;
    let mut index = 0;
    while index < tiles.len() {
        let tile = &tiles[index];
        output.write_i16(tile.floor.id())?;
        output.write_i16(tile.overlay.id())?;
        let mut run = 0;
        while index + run + 1 < tiles.len() && run < 255 {
            let next = &tiles[index + run + 1];
            if next.floor.id() != tile.floor.id() || next.overlay.id() != tile.overlay.id() {
                break;
            }
            run += 1;
        }
        output.write_u8(run as u8)?;
        index += run + 1;
    }

    let should_save_data = |tile: &crate::world::Tile| {
        world.resolve_block(&tile.floor).save_data
            || world.resolve_block(&tile.overlay).save_data
            || world.resolve_block(&tile.block).save_data
    };
    index = 0;
    while index < tiles.len() {
        let tile = &tiles[index];
        output.write_i16(tile.block.id())?;
        let has_data = should_save_data(tile);
        output.write_u8(tile.build.is_some() as u8 | ((has_data as u8) << 2))?;
        if has_data {
            output.write_i8(tile.data)?;
            output.write_i8(tile.floor_data)?;
            output.write_i8(tile.overlay_data)?;
            output.write_i32(tile.extra_data)?;
        }
        if let Some(reference) = &tile.build {
            let center = tile.is_center();
            output.write_bool(center)?;
            if center {
                let building = writer.units.building(world, reference);
                write_chunk(output, |chunk| {
                    chunk.write_i8(super::building_save::building_revision(world, building)?)?;
                    super::building_save::write_building_all(writer, building, chunk)
                })?;
            }
        } else if !has_data {
            let mut run = 0;
            while index + run + 1 < tiles.len() && run < 255 {
                let next = &tiles[index + run + 1];
                if next.block.id() != tile.block.id() || should_save_data(next) {
                    break;
                }
                run += 1;
            }
            output.write_u8(run as u8)?;
            index += run;
        }
        index += 1;
    }
    Ok(())
}

/// Save3 appends every position and stores integer configs; later versions
/// clear each team's queue first and keep its first plan per packed point.
pub fn read_team_blocks<R: Read>(
    input: &mut Reads<R>,
    logic: &mut Logic,
    registry: &ContentRegistry,
    header: &ContentHeader,
    legacy: bool,
    services: &crate::core::runtime_context::RuntimeServices<'_>,
) -> io::Result<()> {
    let content = type_io::ObjectContent::new(
        &logic.world, registry, &logic.weather.definitions, services,
    );
    for _ in 0..input.read_i32()? {
        let team = input.read_i32()? as u8;
        let data = logic.state.teams.get_mut(team);
        let amount = input.read_i32()?;
        let target = data.plans.get_mut();
        if !legacy {
            target.clear();
        }
        let mut used = BTreeSet::new();
        for _ in 0..amount {
            let x = input.read_i16()?;
            let y = input.read_i16()?;
            let rotation = input.read_i16()?;
            let block = input.read_i16()?;
            let config = if legacy {
                type_io::Object::Integer(input.read_i32()?)
            } else {
                let config = header.resolve_boxed_object(
                    &content,
                    &logic.units,
                    type_io::read_object(input)?,
                )?;
                let config = type_io::resolve_object_entities(
                    config,
                    &|position| logic.world.current_build_ref(position),
                    &|id| logic.units.unit_ref(id),
                );
                if !used.insert((x, y)) {
                    continue;
                }
                config
            };
            let block = header.map_id(registry, ContentType::Block, block).unwrap_or(0);
            target.push_back(
                BlockPlan::new(
                    x as i32,
                    y as i32,
                    rotation,
                    logic.world.block_ref(block),
                    config,
                )
                .into(),
            );
        }
    }
    Ok(())
}

pub fn write_team_blocks<W: Write>(
    out: &mut Writes<W>,
    logic: &mut Logic,
) -> io::Result<()> {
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
            type_io::write_object(
                out,
                plan.config
                    .as_deref()
                    .unwrap_or(&type_io::Object::Null),
                &|reference| {
                    logic
                        .world
                        .resolve_building_ref(&logic.units, reference, None)
                        .pos()
                },
            )?;
        }
    }
    Ok(())
}
pub fn read_entity_mapping<R: Read>(input: &mut Reads<R>) -> io::Result<BTreeMap<i16, String>> {
    let amount = input.read_i16()?;
    let mut mapping = BTreeMap::new();
    for _ in 0..amount {
        mapping.insert(input.read_i16()?, input.read_utf()?);
    }
    Ok(mapping)
}
pub fn write_entity_mapping<W: Write>(
    output: &mut Writes<W>,
    mapping: &BTreeMap<i16, String>,
) -> io::Result<()> {
    output.write_i16(mapping.len() as i16)?;
    for (id, name) in mapping {
        output.write_i16(*id)?;
        output.write_utf(name)?;
    }
    Ok(())
}
pub fn read_custom_chunks<R: Read>(
    input: &mut Reads<R>,
    chunks: &mut [(String, Box<dyn CustomChunk>)],
    logic: &mut crate::core::Logic,
) -> io::Result<()> {
    let amount = input.read_i32()?;
    for _ in 0..amount {
        let name = input.read_utf()?;
        if let Some((_, chunk)) = chunks.iter_mut().find(|(key, _)| *key == name) {
            read_chunk(input, |input, length| {
                chunk.read_with_length(input, length, logic)
            })?;
        } else {
            skip_chunk(input)?;
        }
    }
    Ok(())
}
pub fn write_custom_chunks<W: Write>(
    output: &mut Writes<W>,
    chunks: &mut [(String, Box<dyn CustomChunk>)],
    logic: &crate::core::Logic,
    network: bool,
) -> io::Result<()> {
    // OrderedMap.select evaluates all predicates before the first write hook.
    let selected: Vec<_> = chunks
        .iter_mut()
        .filter(|(_, chunk)| chunk.should_write(logic) && (!network || chunk.write_net()))
        .collect();
    output.write_i32(selected.len() as i32)?;
    for (name, chunk) in selected {
        output.write_utf(name)?;
        write_chunk(output, |output| chunk.write(output, logic))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::read_map_dimensions;
    use crate::io::data::Reads;

    #[test]
    fn map_dimensions_use_the_original_size_limit() {
        let mut input = Reads::new([0x20, 0x00, 0x00, 0x00].as_slice());
        let (width, _) = read_map_dimensions(&mut input).unwrap();
        assert_eq!(width, 8192);
        let mut input = Reads::new([0x00, 0x01, 0x20, 0x01].as_slice());
        assert_eq!(
            read_map_dimensions(&mut input).unwrap_err().to_string(),
            "Map is too large: 1x8193"
        );
    }
}
