// Source: core/src/mindustry/maps/Maps.java
use super::{
    Map,
    filters::{Filter, FilterKind, OreFilter, ScatterFilter},
};
use crate::{
    arc::{files::name_without_extension, math::Rand},
    content::{Blocks, ContentRegistry},
    core::World,
    entities::UnitWorld,
    game::{Gamemode, SpawnGroup},
    io::data::{Reads, Writes},
    io::json_io::write_value,
    io::map_io::create_map,
    modding::{Mods, mod_source::files_recursive},
    world::blocks::distribution::runtime::LogisticsBlock,
};
use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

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

pub type MapProvider = dyn FnMut(Gamemode, Option<&Map>) -> Option<Map>;

/// The override and provider belong to Maps, not the catalogue rebuilt by reload.
#[derive(Default)]
pub struct MapRotation {
    pub shuffle: ShuffleMode,
    pub next_override: Option<Map>,
    provider: Option<Box<MapProvider>>,
}

impl MapRotation {
    pub fn new(shuffle: ShuffleMode) -> Self {
        Self {
            shuffle,
            ..Self::default()
        }
    }

    pub fn set_map_provider(&mut self, provider: Option<Box<MapProvider>>) {
        self.provider = provider;
    }

    pub fn next(
        &mut self,
        mode: Gamemode,
        previous: Option<&Map>,
        all: &[Map],
        random: &mut Rand,
    ) -> Option<Map> {
        if let Some(map) = self.next_override.take() {
            return Some(map);
        }
        // None from a provider ends the rotation, even when shuffle is enabled.
        match &mut self.provider {
            Some(provider) => provider(mode, previous),
            None => self.shuffle.next(mode, previous, all, random),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShuffleMode {
    None,
    #[default]
    All,
    Custom,
    Builtin,
}
impl ShuffleMode {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "none" => Ok(Self::None),
            "all" => Ok(Self::All),
            "custom" => Ok(Self::Custom),
            "builtin" => Ok(Self::Builtin),
            _ => Err("Invalid shuffle mode.".into()),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::All => "all",
            Self::Custom => "custom",
            Self::Builtin => "builtin",
        }
    }

    pub fn next(
        self,
        mode: Gamemode,
        previous: Option<&Map>,
        all: &[Map],
        random: &mut Rand,
    ) -> Option<Map> {
        let defaults = all.iter().filter(|map| map.is_default());
        let custom = all.iter().filter(|map| map.custom);
        let mut maps: Vec<&Map> = match self {
            Self::None => return None,
            Self::All => defaults.chain(custom).collect(),
            Self::Custom if all.iter().any(|map| map.custom) => custom.collect(),
            Self::Custom | Self::Builtin => defaults.collect(),
        };
        // Seq.shuffle also consumes one random draw at index zero. Filtering
        // before the shuffle would change both the winner and the next draw.
        for index in (0..maps.len()).rev() {
            let other = random.random_int_max(index as i32) as usize;
            maps.swap(index, other);
        }
        let single = maps.len() == 1;
        let previous = previous.map(Map::reference);
        maps.into_iter()
            .find(|map| {
                (single
                    || previous
                        .as_ref()
                        .is_none_or(|prev| *prev != map.reference()))
                    && Self::valid(mode, map)
            })
            .cloned()
    }

    fn valid(mode: Gamemode, map: &Map) -> bool {
        let pvp = !map.custom && PVP_MAPS.contains(&name_without_extension(&map.file).as_str());
        match mode {
            Gamemode::Survival | Gamemode::Attack | Gamemode::Sandbox => !pvp,
            Gamemode::Pvp => map.custom || pvp,
            Gamemode::Editor => true,
        }
    }
}

/// Maps.load reads just the save metadata. The client fills in teams and
/// spawns later, while loading the preview cache or generating its texture.
pub fn load(
    builtin_directory: &Path,
    custom_directory: &Path,
    workshop: &[PathBuf],
    mods: &Mods,
    build: i32,
    report: impl FnMut(String),
) -> io::Result<Vec<Map>> {
    load_with_builtins(
        &default_map_files(builtin_directory),
        custom_directory,
        workshop,
        mods,
        build,
        report,
    )
}

pub fn default_map_files(directory: &Path) -> Vec<PathBuf> {
    DEFAULT_MAP_NAMES
        .into_iter()
        .map(|name| directory.join(format!("{name}.msav")))
        .collect()
}

/// MapFixer supplies maps/** instead of the usual maps/default catalogue.
pub fn load_with_builtins(
    builtin_files: &[PathBuf],
    custom_directory: &Path,
    workshop: &[PathBuf],
    mods: &Mods,
    build: i32,
    mut report: impl FnMut(String),
) -> io::Result<Vec<Map>> {
    let mut maps = Vec::new();
    for file in builtin_files {
        maps.push(create_map(file, false, build)?);
    }
    let mut load = |file: &Path, custom: bool, source: &str| match create_map(file, custom, build) {
        Ok(map) => Some(map),
        Err(error) => {
            report(format!(
                "Failed to load {source} map file '{}': {error}",
                file.display()
            ));
            None
        }
    };
    for file in files_recursive(custom_directory)? {
        if file
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("msav"))
        {
            if let Some(map) = load(&file, true, "custom") {
                maps.push(map);
            }
        }
    }
    for file in workshop {
        if let Some(mut map) = load(file, false, "workshop") {
            map.workshop = true;
            let id = file
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy();
            map.tags.insert("steamid".into(), id.into_owned());
            maps.push(map);
        }
    }
    // Mods.listFiles visits the immediate files only, with no extension filter.
    for loaded in mods.ordered_mods() {
        let directory = loaded.root.join("maps");
        if !directory.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(directory)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                continue;
            }
            if let Some(mut map) = load(&entry.path(), false, "mod") {
                map.source_mod = Some(super::map::MapMod {
                    name: loaded.name.clone(),
                    display_name: loaded.meta.display_name.clone().unwrap(),
                });
                maps.push(map);
            }
        }
    }
    maps.sort_by(Map::compare_to);
    Ok(maps)
}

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
    // SectorGenerateDialog explicitly saves "{}": Json.readFields constructs
    // an empty Seq and leaves it untouched, suppressing the default ore pass.
    if value.as_object().is_some_and(|object| object.is_empty()) {
        return Ok(Vec::new());
    }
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
    Ok(write_value(&serde_json::Value::Array(values)))
}

pub fn write_waves(groups: &[SpawnGroup], registry: &ContentRegistry) -> Result<String, String> {
    let values = groups
        .iter()
        .map(|group| group.to_json(registry))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(write_value(&serde_json::Value::Array(values)))
}

/// Maps.readWaves calls Json.fromJson directly, not JsonIO.read. In particular
/// a unit or effect name containing "io.anuke." is not rewritten on paste.
pub fn read_waves(
    text: &str,
    registry: &ContentRegistry,
    units: &UnitWorld,
) -> Result<Vec<SpawnGroup>, String> {
    let value = crate::io::json_reader::parse(text).map_err(|error| error.to_string())?;
    value
        .as_array()
        .ok_or("wave array expected")?
        .iter()
        .map(|group| SpawnGroup::from_json_runtime(group, registry, units))
        .collect()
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
    maps: &mut Vec<Map>,
    base_tags: &std::collections::HashMap<String, String>,
    world: &World,
    custom_map_directory: &std::path::Path,
) -> io::Result<(Map, Option<super::map::MapRef>)> {
    let name = base_tags.get("name").ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Can't save a map with no name. How did this happen?",
        )
    })?;
    let previous = maps
        .iter()
        .position(|map| map.name() == name)
        .map(|index| maps.remove(index).reference());
    let file = previous.as_ref().map_or_else(
        || find_file(custom_map_directory, name),
        |previous| previous.file().to_owned(),
    );
    let map = Map::new(
        file,
        world.width(),
        world.height(),
        base_tags.clone(),
        true,
        -1,
        -1,
    );
    Ok((map, previous))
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

/// The editor applies the retained workshop flag to the returned map only
/// after Maps.saveMap has published the local preview and sorted the list.
pub fn finish_save(maps: &mut Vec<Map>, map: Map) -> &mut Map {
    let reference = map.reference();
    maps.push(map);
    maps.sort_by(Map::compare_to);
    maps.iter_mut()
        .find(|saved| saved.reference() == reference)
        .unwrap()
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
    world: &mut World,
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
            if world
                .logistics
                .definitions
                .get(&tile.block.object_id())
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
