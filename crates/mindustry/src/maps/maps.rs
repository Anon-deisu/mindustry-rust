// Source: core/src/mindustry/maps/Maps.java
use super::{
    Map,
    filters::{Filter, FilterKind, OreFilter, ScatterFilter},
};
use crate::{
    content::{Blocks, ContentRegistry},
    core::World,
    io::data::{Reads, Writes},
    world::blocks::distribution::runtime::LogisticsBlock,
};
use std::io::{self, Read, Write};

pub const DEFAULT_MAP_NAMES: [&str; 18] = [
    "maze",
    "fortress",
    "labyrinth",
    "islands",
    "tendrils",
    "caldera",
    "wasteland",
    "shattered",
    "fork",
    "triad",
    "mudFlats",
    "moltenLake",
    "archipelago",
    "debrisField",
    "domain",
    "veins",
    "glacier",
    "passage",
];
pub const PVP_MAPS: [&str; 3] = ["veins", "glacier", "passage"];

pub fn read_filters(
    serialized: &str,
    world: &World,
    registry: &ContentRegistry,
) -> Result<Vec<Filter>, String> {
    if serialized.is_empty() {
        let mut filters = Vec::new();
        for block in world.blocks.active() {
            if block.is_floor() && block.in_editor {
                if let Some(decoration) =
                    world.floor(&block.reference()).unwrap().decoration.clone()
                {
                    if decoration != world.block_ref(Blocks::AIR) {
                        let mut filter = ScatterFilter::new(world.block_ref(Blocks::AIR));
                        filter.floor_onto = block.reference();
                        filter.block = decoration;
                        filters.push(Filter::new(FilterKind::Scatter(filter)));
                    }
                }
            }
        }
        add_default_ores(&mut filters, world);
        Ok(filters)
    } else {
        // Both the map loader and MapInfoDialog use Maps.readFilters. Pasting
        // through JsonIO directly instead reports the error to the editor.
        decode_filters(serialized, registry).or_else(|error| {
            crate::arc::util::log::error!("[Maps] {error}");
            read_filters("", world, registry)
        })
    }
}

pub fn decode_filters(serialized: &str, registry: &ContentRegistry) -> Result<Vec<Filter>, String> {
    let value = crate::io::json_reader::parse(&serialized.replace("io.anuke.", ""))
        .map_err(|error| error.to_string())?;
    value
        .as_array()
        .ok_or("Generation filters must be an array")?
        .iter()
        .map(|value| Filter::from_json(value, registry))
        .collect()
}

pub fn add_default_ores(filters: &mut Vec<Filter>, world: &World) {
    for block in world.blocks.active() {
        if block.is_overlay() && world.floor(&block.reference()).unwrap().ore_default {
            let floor = world.floor(&block.reference()).unwrap();
            let mut filter = OreFilter::new(
                world.block_ref(Blocks::ORE_COPPER),
                world.block_ref(Blocks::AIR),
            );
            filter.threshold = floor.ore_threshold;
            filter.scale = floor.ore_scale;
            filter.ore = block.reference();
            filters.push(Filter::new(FilterKind::Ore(filter)));
        }
    }
}

pub fn write_filters(
    filters: &[Filter],
    registry: &ContentRegistry,
    blocks: &crate::world::BlockStore,
) -> Result<String, String> {
    let values = filters
        .iter()
        .map(|filter| filter.to_json(registry, blocks))
        .collect::<Result<Vec<_>, _>>()?;
    serde_json::to_string(&serde_json::Value::Array(values)).map_err(|error| error.to_string())
}

pub fn write_cache(map: &Map, output: &mut impl Write) -> io::Result<()> {
    let mut output = Writes::new(output);
    output.write_u8(0)?;
    output.write_i32(map.spawns)?;
    output.write_u8(map.teams.len() as u8)?;
    for team in &map.teams {
        output.write_u8(*team as u8)?;
    }
    Ok(())
}

pub fn read_cache(map: &mut Map, input: &mut impl Read) -> io::Result<()> {
    let mut input = Reads::new(input);
    let _version = input.read_u8()?;
    map.spawns = input.read_i32()?;
    let teams = input.read_i8()?;
    for _ in 0..teams {
        map.teams.insert(input.read_u8()? as i32);
    }
    Ok(())
}

/// Prepare Maps.saveMap metadata before borrowing the SaveRuntime. The UI owns
/// the source checks for blank display names and overwriting built-in maps.
pub fn prepare_save(
    maps: &[Map],
    base_tags: &std::collections::HashMap<String, String>,
    world: &World,
    custom_map_directory: &std::path::Path,
) -> io::Result<Map> {
    let name = base_tags.get("name").ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Can't save a map with no name. How did this happen?",
        )
    })?;
    let file = if let Some(other) = maps.iter().find(|map| map.name() == name) {
        other.file.clone()
    } else {
        find_file(custom_map_directory, name)
    };
    Ok(Map::new(
        file,
        world.width(),
        world.height(),
        base_tags.clone(),
        true,
        -1,
        -1,
    ))
}

/// Arc Fi's parent creation and MapIO.writeMap's SaveOptions, backed by the live
/// SaveIO writer. This writes the canonical entities and block runtime data.
pub fn write_map<H: crate::io::save_runtime::SaveRuntimeHooks>(
    runtime: &mut crate::io::save_runtime::SaveRuntime<'_, H>,
    map: &mut Map,
    embed_assets: bool,
) -> io::Result<()> {
    use crate::game::saves::SaveBackend;
    std::fs::create_dir_all(map.file.parent().unwrap())?;
    runtime.logic.fog.reset_fog();
    runtime.write(
        &map.file,
        &crate::io::SaveOptions {
            embed_assets,
            extra_tags: Some(
                map.tags
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            ),
        },
    )?;
    // Maps.saveMap only refreshes preview metadata on a non-headless client;
    // headless saves retain the newly-created map's empty teams/spawn cache.
    if runtime.client.is_some() {
        refresh_attributes(map, &runtime.logic.world);
    }
    Ok(())
}

/// Complete the collection update only after the runtime writer has finished.
/// Client preview/texture replacement is owned by the UI's actual renderer.
pub fn finish_save(maps: &mut Vec<Map>, map: Map) {
    if let Some(index) = maps.iter().position(|other| other.name() == map.name()) {
        maps.remove(index);
    }
    maps.push(map);
    maps.sort_by(Map::compare_to);
}

/// The synchronous part of Maps.importMap / createNewPreview. The application
/// installs this exact preview in its renderer and queues the PNG/cache writes.
pub struct ImportedMap {
    pub map: Map,
    pub preview: crate::graphics::unit_icons::RgbaImage,
}

pub fn import_map(
    maps: &mut Vec<Map>,
    source: &std::path::Path,
    custom_map_directory: &std::path::Path,
    world: &World,
    registry: &ContentRegistry,
    current_build: i32,
) -> io::Result<ImportedMap> {
    // The source passes file.name(), including its existing extension, to
    // findFile. Do not replace it with the display name or file stem.
    let destination = find_file(
        custom_map_directory,
        &source.file_name().unwrap().to_string_lossy(),
    );
    std::fs::create_dir_all(custom_map_directory)?;
    std::fs::copy(source, &destination)?;
    let map = crate::io::map_io::create_map(&destination, true, current_build)?;
    let reference = map.reference();
    maps.push(map);
    maps.sort_by(Map::compare_to);
    let index = maps
        .iter()
        .position(|map| map.reference() == reference)
        .unwrap();
    // Preview decoding refreshes spawns/teams on the registered map itself.
    // Original loadMap sorts before createNewPreview changes those attributes.
    match crate::io::map_io::generate_preview(&mut maps[index], world, registry) {
        Ok(preview) => Ok(ImportedMap {
            map: maps[index].clone(),
            preview,
        }),
        Err(error) => {
            remove_map(maps, &reference)?;
            Err(error)
        }
    }
}

/// Maps.removeMap removes the map file, not its cached PNG or metadata file.
/// The renderer owner disposes the map texture before invoking this function.
pub fn remove_map(maps: &mut Vec<Map>, target: &super::map::MapRef) -> io::Result<()> {
    // Seq.remove(object) is permitted to return false: another confirmation
    // may already have removed this captured object. A new Map at the same
    // path remains a different member of the directory.
    if let Some(index) = maps.iter().position(|map| map.reference() == *target) {
        maps.remove(index);
    }
    match std::fs::remove_file(target.file()) {
        Ok(()) => Ok(()),
        // Fi.delete returns false when the captured file no longer exists.
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn refresh_attributes(map: &mut Map, world: &World) {
    map.teams.clear();
    map.spawns = 0;
    for x in 0..map.width {
        for y in 0..map.height {
            let tile = world.tiles.getn(x, y);
            if world.logistics.definitions.get(&tile.block.object_id())
                .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)))
            {
                map.teams.insert(world.build(x, y).unwrap().team as i32);
            }
            if tile.overlay == world.block_ref(Blocks::SPAWN) {
                map.spawns += 1;
            }
        }
    }
}

/// Original Maps.findFile sanitization and collision suffix order.
pub fn find_file(directory: &std::path::Path, unsanitized_name: &str) -> std::path::PathBuf {
    let name = crate::ui::file_chooser::sanitize_filename(unsanitized_name);
    let name = if name.is_empty() { "blank" } else { &name };
    let mut index = 0;
    loop {
        let filename = if index == 0 {
            format!("{name}.msav")
        } else {
            format!("{name}_{index}.msav")
        };
        let file = directory.join(filename);
        if !file.exists() {
            return file;
        }
        index += 1;
    }
}
