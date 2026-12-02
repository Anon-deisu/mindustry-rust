// Source: core/src/mindustry/io/MapIO.java
use super::{
    data::Reads,
    save_io,
    save_version::{self, ContentHeader, StoredMap},
};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentType,
    maps::Map,
    world::{Building, meta::BlockFlag, modules::BlockModule},
};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

const PNG_HEADER: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

pub fn is_image(file: &Path) -> bool {
    let mut header = [0; 8];
    match File::open(file).and_then(|mut file| file.read_exact(&mut header)) {
        Ok(()) => header == PNG_HEADER,
        Err(_) => false,
    }
}
pub fn create_map(file: &Path, custom: bool, current_build: i32) -> io::Result<Map> {
    let (version, tags) = save_io::read_metadata(&mut save_io::get_stream(file)?)?;
    // Arc StringMap.getInt returns zero when absent or malformed.
    let width = tags.get("width").and_then(|s| s.parse().ok()).unwrap_or(0);
    let height = tags.get("height").and_then(|s| s.parse().ok()).unwrap_or(0);
    Ok(Map::new(
        file.to_owned(),
        width,
        height,
        tags.into_iter().collect(),
        custom,
        version,
        current_build,
    ))
}

fn map_content(
    document: &save_io::SaveDocument,
    world: &World,
    registry: &ContentRegistry,
) -> io::Result<(ContentHeader, StoredMap)> {
    let content = document
        .region("content")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing content region"))?;
    let header = save_version::read_content_header(&mut Reads::new(content))?;
    let bytes = document
        .region("map")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing map region"))?;
    let mut input = Reads::new(bytes);
    let map = match document.version {
        1..=3 => save_version::read_legacy_map(&mut input, |id| {
            world.blocks[resolve_block(&header, registry, id) as usize].synthetic()
        })?,
        4..=9 => save_version::read_short_chunk_map(&mut input)?,
        10..=13 => save_version::read_map(&mut input)?,
        _ => unreachable!(),
    };
    if input.position() as usize != bytes.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "map region read length mismatch: {} / {}",
                input.position(),
                bytes.len()
            ),
        ));
    }
    Ok((header, map))
}
fn resolve_block(header: &ContentHeader, registry: &ContentRegistry, id: ContentId) -> ContentId {
    // SaveVersion maps removed blocks to air; old official names use its migration table.
    header
        .name(ContentType::Block, id)
        .and_then(|name| {
            registry.id(
                ContentType::Block,
                super::save_file_reader::map_fallback(name),
            )
        })
        .unwrap_or(0)
}
fn info(
    file: &Path,
    document: &save_io::SaveDocument,
    header: &ContentHeader,
    stored: &StoredMap,
    world: &World,
    registry: &ContentRegistry,
) -> io::Result<Map> {
    let tags = document.metadata()?;
    let build = tags.get("build").and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut map = Map::new(
        file.to_owned(),
        stored.tiles.width,
        stored.tiles.height,
        tags.into_iter().collect(),
        true,
        document.version,
        build,
    );
    for tile in &stored.tiles {
        if header.name(ContentType::Block, tile.overlay) == Some("spawn") {
            map.spawns += 1;
        }
    }
    for (&index, building) in &stored.buildings {
        let id = resolve_block(header, registry, stored.tiles.array[index].block);
        if world.blocks[id as usize].flags.contains(&BlockFlag::Core) {
            let mut input = Reads::new(building.data.as_slice());
            let team = if document.version <= 3 {
                input.read_u16()?;
                let packed = input.read_u8()?;
                if packed >> 4 == 8 {
                    input.read_u8()?
                } else {
                    packed >> 4
                }
            } else {
                input.read_f32()?;
                input.read_u8()?;
                input.read_u8()?
            };
            map.teams.insert(team as i32);
        }
    }
    Ok(map)
}

/// Reads exact spawn and core-team information without mutating the active world.
pub fn read_map_info(file: &Path, world: &World, registry: &ContentRegistry) -> io::Result<Map> {
    let document = save_io::read_file(file)?;
    let (header, stored) = map_content(&document, world, registry)?;
    info(file, &document, &header, &stored, world, registry)
}

/// Installs the map region into the authoritative world and restores implemented block state.
/// Campaign/entity/rule regions are handled by their respective game loaders.
pub fn load_map(file: &Path, world: &mut World, registry: &ContentRegistry) -> io::Result<Map> {
    load_map_with(file, world, registry, None)
}
/// FilterContext supplies its post-load work here; editor loads pass no hook.
pub fn load_map_with(
    file: &Path,
    world: &mut World,
    registry: &ContentRegistry,
    before_end: Option<&mut dyn FnMut(&Map, &mut World) -> io::Result<()>>,
) -> io::Result<Map> {
    let document = save_io::read_file(file)?;
    let (header, stored) = map_content(&document, world, registry)?;
    let map = info(file, &document, &header, &stored, world, registry)?;
    let rules = super::json_io::read::<crate::game::Rules>(
        map.tags.get("rules").map_or("{}", String::as_str),
        registry,
    )
    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if let Some(bytes) = document.region("patches") {
        let mut input = Reads::new(bytes);
        let amount = if document.version == 11 {
            input.read_u8()? as i32
        } else {
            input.read_i32()?;
            input.read_i32()?
        };
        if amount != 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "map contains content patches; apply DataPatcher before loading this world",
            ));
        }
    }
    world.begin_map_load();
    world.resize(stored.tiles.width, stored.tiles.height);
    let result = (|| -> io::Result<()> {
        let stone = registry
            .id(ContentType::Block, "stone")
            .expect("official content registers stone");
        for (index, tile) in stored.tiles.iter().enumerate() {
            let floor = resolve_block(&header, registry, tile.floor);
            let live = world.tiles.geti_mut(index);
            live.floor = if floor == 0 { stone } else { floor };
            live.overlay = resolve_block(&header, registry, tile.overlay);
            live.block = 0;
            live.build = None;
            live.data = 0;
            live.floor_data = 0;
            live.overlay_data = 0;
            live.extra_data = 0;
        }
        for (index, tile) in stored.tiles.iter().enumerate() {
            if stored.linked_building_tiles.contains(&index) {
                continue;
            }
            let block = resolve_block(&header, registry, tile.block);
            // Legacy air entries do not overwrite cells already occupied by a multiblock.
            if document.version <= 3
                && world.tiles.geti(index).build.is_some()
                && (block == 0 || world.tiles.geti(index).block == block)
            {
                continue;
            }
            let building_id = world.set_block(tile.x as i32, tile.y as i32, block, 0, 0);
            if let (Some(id), Some(saved)) = (building_id, stored.buildings.get(&index)) {
                let mut input = Reads::new(saved.data.as_slice());
                let building = world.buildings.get_mut(&id).unwrap();
                if document.version <= 3 {
                    read_legacy_base(building, &mut input, &header, registry)?;
                } else {
                    building.read_base_mapped(
                        &mut input,
                        &world.blocks[block as usize],
                        (world.item_count, world.liquid_count),
                        |id| {
                            header
                                .name(ContentType::Item, id)
                                .and_then(|name| registry.id(ContentType::Item, name))
                        },
                        |id| {
                            header
                                .name(ContentType::Liquid, id)
                                .and_then(|name| registry.id(ContentType::Liquid, name))
                        },
                    )?;
                }
                let position = building.tile;
                if !world
                    .logistics
                    .read_state(position, block, &mut input, saved.revision)?
                    && !world
                        .production
                        .read_state(id, block, &mut input, saved.revision)?
                    && !world.defense.read_state(
                        id,
                        block,
                        &mut input,
                        saved.revision,
                        &mut world.rng,
                    )?
                {
                    let handled = world.processors.read_state(
                        building,
                        &world.blocks[block as usize],
                        &mut input,
                        saved.revision,
                    )?;
                    if !handled
                        && world.blocks[block as usize].subclass.as_deref()
                            == Some("ConstructBlock")
                    {
                        let mut state =
                            crate::world::blocks::construct_block::ConstructState::default();
                        state.read_state_mapped(
                            &mut input,
                            saved.revision,
                            &world.blocks,
                            &rules,
                            |id| {
                                header.name(ContentType::Block, id).and_then(|name| {
                                    registry.id(
                                        ContentType::Block,
                                        super::save_file_reader::map_fallback(name),
                                    )
                                })
                            },
                        )?;
                        world.construction.states.insert(id, state);
                    }
                }
                if input.position() as usize != saved.data.len() {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!(
                            "block '{}' revision {} has {} unread state bytes",
                            world.blocks[block as usize].name,
                            saved.revision,
                            saved.data.len() - input.position() as usize
                        ),
                    ));
                }
                world.logistics.remap_item_ids(position, |id| {
                    header
                        .name(ContentType::Item, id)
                        .and_then(|name| registry.id(ContentType::Item, name))
                });
                world.finish_logistics_read(position);
            }
        }
        // Setting blocks may reset packed data, so apply it after all multiblocks exist.
        for (index, tile) in stored.tiles.iter().enumerate() {
            if stored.data_tiles.contains(&index) {
                let live = world.tiles.geti_mut(index);
                live.data = tile.data;
                live.floor_data = tile.floor_data;
                live.overlay_data = tile.overlay_data;
                live.extra_data = tile.extra_data;
            }
        }
        let mut processors = std::mem::take(&mut world.processors);
        let finish = processors.after_read_all(
            world,
            &rules,
            &|kind, id| {
                header
                    .name(kind, id)
                    .and_then(|name| registry.id(kind, name))
            },
            &|_| false,
        );
        world.processors = processors;
        finish?;
        if let Some(before_end) = before_end {
            before_end(&map, world)?;
        }
        Ok(())
    })();
    world.end_map_load();
    result?;
    Ok(map)
}
fn read_legacy_base<R: Read>(
    building: &mut Building,
    input: &mut Reads<R>,
    header: &ContentHeader,
    registry: &ContentRegistry,
) -> io::Result<()> {
    building.health = input.read_u16()? as f32;
    let rotation = input.read_u8()?;
    building.team = if rotation >> 4 == 8 {
        input.read_u8()?
    } else {
        rotation >> 4
    };
    building.rotation = (rotation & 15) as i32;
    if let Some(items) = &mut building.items {
        items.read_mapped(input, true, |id| {
            header
                .name(ContentType::Item, id)
                .and_then(|name| registry.id(ContentType::Item, name))
        })?;
    }
    if let Some(power) = &mut building.power {
        power.read(input, true)?;
    }
    if let Some(liquids) = &mut building.liquids {
        liquids.read_mapped(input, true, |id| {
            header
                .name(ContentType::Liquid, id)
                .and_then(|name| registry.id(ContentType::Liquid, name))
        })?;
    }
    input.read_u8()?;
    Ok(())
}
