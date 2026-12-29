// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/versions/LegacySaveVersion.java
// Source: core/src/mindustry/io/versions/ShortChunkSaveVersion.java
use super::{
    data::{Reads, Writes},
    save_file_reader::{CustomChunk, map_fallback, read_chunk, skip_chunk, write_chunk},
    type_io,
};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::Logic,
    ctype::ContentType,
    game::{BlockPlan, team::SHARDED},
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
    pub fn map_object(&self, registry: &ContentRegistry, object: &mut type_io::WireObject) {
        type_io::map_wire_content(object, &|kind, id| self.map_id(registry, kind, id));
    }
    /// TypeIO.readObject with the temporary mapper and box=true. UnitBox and
    /// BuildingBox remain objects until the owning class calls afterReadAll.
    pub(crate) fn resolve_boxed_object(
        &self,
        registry: &ContentRegistry,
        blocks: &crate::world::BlockStore,
        mut object: type_io::WireObject,
    ) -> type_io::Object {
        self.map_object(registry, &mut object);
        object.resolve_blocks(blocks, Some)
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

/// SaveVersion's undecoded scalar tile values. These are not live Tile objects.
#[derive(Clone, Debug)]
pub struct StoredTile {
    pub x: i16,
    pub y: i16,
    pub block: ContentId,
    pub floor: ContentId,
    pub overlay: ContentId,
    pub data: i8,
    pub floor_data: i8,
    pub overlay_data: i8,
    pub extra_data: i32,
    /// ShortChunkSaveVersion's second setBlock and one-byte data assignment.
    pub legacy_data: Option<i8>,
    /// Consecutive blocks call setBlock only, without registering a building.
    pub block_run_continuation: bool,
}
#[derive(Clone, Debug)]
pub struct StoredTiles {
    pub width: i32,
    pub height: i32,
    pub array: Vec<StoredTile>,
}
impl StoredTiles {
    pub fn new(width: i32, height: i32) -> Self {
        let count = width
            .checked_mul(height)
            .expect("stored map dimensions exceed the save format size");
        Self {
            width,
            height,
            array: (0..count)
                .map(|index| StoredTile {
                    x: (index % width) as i16,
                    y: (index / width) as i16,
                    block: 0,
                    floor: 0,
                    overlay: 0,
                    data: 0,
                    floor_data: 0,
                    overlay_data: 0,
                    extra_data: 0,
                    legacy_data: None,
                    block_run_continuation: false,
                })
                .collect(),
        }
    }
    pub fn iter(&self) -> std::slice::Iter<'_, StoredTile> {
        self.array.iter()
    }
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, StoredTile> {
        self.array.iter_mut()
    }
}

fn checked_tile_count(width: i32, height: i32) -> io::Result<usize> {
    if width < 0 || height < 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("negative map dimensions: {width}x{height}"),
        ));
    }
    width
        .checked_mul(height)
        .and_then(|count| usize::try_from(count).ok())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("map dimensions overflow tile storage: {width}x{height}"),
            )
        })
}
impl<'a> IntoIterator for &'a StoredTiles {
    type Item = &'a StoredTile;
    type IntoIter = std::slice::Iter<'a, StoredTile>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Building chunks are handed to the corresponding block's readAll implementation.
#[derive(Clone, Debug)]
pub struct StoredBuilding {
    pub revision: i8,
    pub data: Vec<u8>,
}
#[derive(Debug)]
pub struct StoredMap {
    pub tiles: StoredTiles,
    pub buildings: BTreeMap<usize, StoredBuilding>,
    pub linked_building_tiles: BTreeSet<usize>,
    /// Tiles whose floor, overlay, or block declares saveData, even when all data is zero.
    pub data_tiles: BTreeSet<usize>,
}

/// Decodes v10+ tile runs without resolving IDs or mutating a live world.
pub fn read_map<R: Read>(input: &mut Reads<R>) -> io::Result<StoredMap> {
    read_map_format(input, false)
}
/// v4-v9 use short building chunks and also permit the one-byte tile-data format.
pub fn read_short_chunk_map<R: Read>(input: &mut Reads<R>) -> io::Result<StoredMap> {
    read_map_format(input, true)
}

/// LegacySaveVersion, ShortChunkSaveVersion and SaveVersion share the floor pass.
fn read_floors<R: Read>(input: &mut Reads<R>) -> io::Result<StoredTiles> {
    let width = input.read_u16()? as i32;
    let height = input.read_u16()? as i32;
    if width > MAX_MAP_SIZE || height > MAX_MAP_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Map is too large: {width}x{height}"),
        ));
    }
    let mut tiles = StoredTiles::new(width, height);
    let mut index = 0;
    while index < tiles.array.len() {
        let floor = input.read_i16()?;
        let overlay = input.read_i16()?;
        let run = input.read_u8()? as usize + 1;
        let end = index + run;
        let slice = tiles.array.get_mut(index..end).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "floor run exceeds world size")
        })?;
        for tile in slice {
            tile.floor = floor;
            tile.overlay = overlay;
        }
        index = end;
    }
    Ok(tiles)
}

/// v1-v3 have no flags byte; the content definition determines building presence.
pub fn read_legacy_map<R: Read>(
    input: &mut Reads<R>,
    mut has_building: impl FnMut(ContentId) -> bool,
) -> io::Result<StoredMap> {
    let mut tiles = read_floors(input)?;
    let mut buildings = BTreeMap::new();
    let mut index = 0;
    while index < tiles.array.len() {
        let block = input.read_i16()?;
        tiles.array[index].block = block;
        if has_building(block) {
            let length = input.read_u16()? as usize;
            let bytes = input.read_bytes(length)?;
            let mut chunk = Reads::new(bytes.as_slice());
            let revision = chunk.read_i8()?;
            let data = chunk.read_bytes(length - 1)?;
            buildings.insert(index, StoredBuilding { revision, data });
        } else {
            let run = input.read_u8()? as usize;
            let end = index + run + 1;
            let slice = tiles.array.get_mut(index + 1..end).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "block run exceeds world size")
            })?;
            for tile in slice {
                tile.block = block;
                tile.block_run_continuation = true;
            }
            index += run;
        }
        index += 1;
    }
    Ok(StoredMap {
        tiles,
        buildings,
        linked_building_tiles: BTreeSet::new(),
        data_tiles: BTreeSet::new(),
    })
}
fn read_map_format<R: Read>(input: &mut Reads<R>, legacy_short: bool) -> io::Result<StoredMap> {
    let mut tiles = read_floors(input)?;
    let mut buildings = BTreeMap::new();
    let mut linked_building_tiles = BTreeSet::new();
    let mut data_tiles = BTreeSet::new();
    let mut index = 0;
    while index < tiles.array.len() {
        let block = input.read_i16()?;
        let flags = input.read_u8()?;
        let had_building = flags & 1 != 0;
        let old_data = legacy_short && flags & 2 != 0;
        let data = flags & 4 != 0;
        let tile = &mut tiles.array[index];
        tile.block = block;
        if data {
            data_tiles.insert(index);
            tile.data = input.read_i8()?;
            tile.floor_data = input.read_i8()?;
            tile.overlay_data = input.read_i8()?;
            tile.extra_data = input.read_i32()?;
        }
        if had_building {
            if input.read_bool()? {
                let length = if legacy_short {
                    input.read_u16()? as usize
                } else {
                    type_io::array_length(input.read_i32()?)?
                };
                let bytes = input.read_bytes(length)?;
                let mut chunk = Reads::new(bytes.as_slice());
                let revision = chunk.read_i8()?;
                let data = chunk.read_bytes(length - 1)?;
                buildings.insert(index, StoredBuilding { revision, data });
            } else {
                linked_building_tiles.insert(index);
            }
        } else if old_data {
            tile.legacy_data = Some(input.read_i8()?);
        } else if !data {
            let run = input.read_u8()? as usize;
            let end = index + run + 1;
            let slice = tiles.array.get_mut(index + 1..end).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "block run exceeds world size")
            })?;
            for tile in slice {
                tile.block = block;
                tile.block_run_continuation = true;
            }
            index += run;
        }
        index += 1;
    }
    Ok(StoredMap {
        tiles,
        buildings,
        linked_building_tiles,
        data_tiles,
    })
}

/// Emits the current seven-byte tile-data and 32-bit building-chunk format.
pub fn write_map<W: Write>(output: &mut Writes<W>, map: &StoredMap) -> io::Result<()> {
    let width = u16::try_from(map.tiles.width).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "map width is outside the u16 save range: {}",
                map.tiles.width
            ),
        )
    })?;
    let height = u16::try_from(map.tiles.height).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "map height is outside the u16 save range: {}",
                map.tiles.height
            ),
        )
    })?;
    let expected = checked_tile_count(map.tiles.width, map.tiles.height)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.to_string()))?;
    if map.tiles.array.len() != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "map tile count does not match dimensions: {} != {expected}",
                map.tiles.array.len()
            ),
        ));
    }
    let tiles = &map.tiles.array;
    output.write_u16(width)?;
    output.write_u16(height)?;
    let mut index = 0;
    while index < tiles.len() {
        let tile = &tiles[index];
        output.write_i16(tile.floor)?;
        output.write_i16(tile.overlay)?;
        let mut run = 0;
        while index + run + 1 < tiles.len() && run < 255 {
            let next = &tiles[index + run + 1];
            if next.floor != tile.floor || next.overlay != tile.overlay {
                break;
            }
            run += 1;
        }
        output.write_u8(run as u8)?;
        index += run + 1;
    }
    index = 0;
    while index < tiles.len() {
        let tile = &tiles[index];
        let building = map.buildings.get(&index);
        let has_building = building.is_some() || map.linked_building_tiles.contains(&index);
        let has_data = map.data_tiles.contains(&index) || tile.legacy_data.is_some();
        output.write_i16(tile.block)?;
        output.write_u8(has_building as u8 | ((has_data as u8) << 2))?;
        if has_data {
            output.write_i8(tile.legacy_data.unwrap_or(tile.data))?;
            output.write_i8(tile.floor_data)?;
            output.write_i8(tile.overlay_data)?;
            output.write_i32(tile.extra_data)?;
        }
        if has_building {
            output.write_bool(building.is_some())?;
            if let Some(building) = building {
                write_chunk(output, |output| {
                    output.write_i8(building.revision)?;
                    output.write_all(&building.data)
                })?;
            }
        } else if !has_data {
            let mut run = 0;
            while index + run + 1 < tiles.len() && run < 255 {
                let next = &tiles[index + run + 1];
                if next.block != tile.block
                    || map.data_tiles.contains(&(index + run + 1))
                    || next.legacy_data.is_some()
                {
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
) -> io::Result<()> {
    for _ in 0..input.read_i32()? {
        let team = input.read_i32()? as u8;
        let data = logic.state.teams.get_mut(team);
        let amount = input.read_i32()?;
        let mut target = data.plans.borrow_mut();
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
                let config = type_io::read_object(input)?;
                let config = type_io::resolve_object_entities(
                    header.resolve_boxed_object(registry, &logic.world.blocks, config),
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
    use super::read_map;
    use crate::io::data::Reads;

    #[test]
    fn map_dimensions_use_the_original_size_limit() {
        let mut input = Reads::new([0x20, 0x00, 0x00, 0x00].as_slice());
        let map = read_map(&mut input).unwrap();
        assert_eq!(map.tiles.width, 8192);
        let mut input = Reads::new([0x00, 0x01, 0x20, 0x01].as_slice());
        assert_eq!(
            read_map(&mut input).unwrap_err().to_string(),
            "Map is too large: 1x8193"
        );
    }
}
