// Source: core/src/mindustry/io/MapIO.java
// Source: core/src/mindustry/io/SaveVersion.java (readMap)
// Source: core/src/mindustry/io/versions/LegacySaveVersion.java
// Source: core/src/mindustry/io/versions/ShortChunkSaveVersion.java
use super::{
    data::Reads,
    save_io,
    save_version::{self, ContentHeader, StoredMap},
};
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry},
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentType,
    entities::{CombatWorld, UnitCombatAccess},
    maps::Map,
    world::{Building, modules::BlockModule},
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
    installed_header: Option<&ContentHeader>,
) -> io::Result<(ContentHeader, StoredMap)> {
    let content = document
        .region("content")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing content region"))?;
    let header = if let Some(header) = installed_header {
        header.clone()
    } else {
        let mut header = read_content_header_region(content)?;
        header.install_mapper(registry);
        header
    };
    let bytes = document
        .region("map")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing map region"))?;
    let mut input = Reads::new(bytes);
    let map = match document.version {
        1..=3 => save_version::read_legacy_map(&mut input, |id| {
            world.block(resolve_block(&header, registry, id)).has_building()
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
fn read_installed_header(
    document: &save_io::SaveDocument,
    registry: &ContentRegistry,
) -> io::Result<ContentHeader> {
    let content = document
        .region("content")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing content region"))?;
    let mut header = read_content_header_region(content)?;
    header.install_mapper(registry);
    Ok(header)
}
fn read_content_header_region(bytes: &[u8]) -> io::Result<ContentHeader> {
    let mut input = Reads::new(bytes);
    let header = save_version::read_content_header(&mut input)?;
    if input.position() as usize != bytes.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "content region read length mismatch: {} / {}",
                input.position(),
                bytes.len()
            ),
        ));
    }
    Ok(header)
}
fn resolve_block(header: &ContentHeader, registry: &ContentRegistry, id: ContentId) -> ContentId {
    // SaveVersion maps removed blocks to air; old official names use its migration table.
    header.map_id(registry, ContentType::Block, id).unwrap_or(0)
}
fn resolve_floor(header: &ContentHeader, registry: &ContentRegistry, id: ContentId) -> ContentId {
    let floor = resolve_block(header, registry, id);
    if floor == Blocks::AIR {
        // readMap passes Blocks.stone.id through WorldContext.create's mapper.
        resolve_block(header, registry, Blocks::STONE)
    } else {
        floor
    }
}
fn preview_team(building: &save_version::StoredBuilding, version: i32) -> io::Result<crate::TeamId> {
    let mut input = Reads::new(building.data.as_slice());
    if version <= 3 {
        input.read_u16()?;
        let team = input.read_u8()? >> 4;
        if team == 8 { input.read_u8() } else { Ok(team) }
    } else {
        input.read_f32()?;
        input.read_u8()?;
        input.read_u8()
    }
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
        if resolve_block(header, registry, tile.overlay) == Blocks::SPAWN {
            map.spawns += 1;
        }
    }
    for (&index, building) in &stored.buildings {
        let id = resolve_block(header, registry, stored.tiles.array[index].block);
        if world.block(id).subclass.as_deref() == Some("CoreBlock") {
            map.teams
                .insert(preview_team(building, document.version)? as i32);
        }
    }
    Ok(map)
}

/// Reads exact spawn and core-team information without mutating the active world.
pub fn read_map_info(file: &Path, world: &World, registry: &ContentRegistry) -> io::Result<Map> {
    let document = save_io::read_map_file(file)?;
    let (header, stored) = map_content(&document, world, registry, None)?;
    info(file, &document, &header, &stored, world, registry)
}

/// MapIO.generatePreview(Map): separate floor/wall pixmaps, never a live-world load.
/// The preview content header resolves names but does not apply the map patch region.
pub fn generate_preview(
    map: &mut Map,
    world: &World,
    registry: &ContentRegistry,
) -> io::Result<crate::graphics::unit_icons::RgbaImage> {
    use crate::graphics::{
        minimap_renderer::{block_minimap_color, map_color_for},
        unit_icons::RgbaImage,
    };
    map.spawns = 0;
    map.teams.clear();
    let document = save_io::read_map_file(&map.file)?;
    document.metadata()?;
    let (header, stored) = map_content(&document, world, registry, None)?;
    let mut floors = RgbaImage::new(map.width as u32, map.height as u32);
    let mut walls = RgbaImage::new(map.width as u32, map.height as u32);
    let mut floor_ids = Vec::with_capacity(stored.tiles.array.len());
    let mut overlays = Vec::with_capacity(stored.tiles.array.len());
    for tile in &stored.tiles {
        let floor = resolve_floor(&header, registry, tile.floor);
        let overlay = resolve_block(&header, registry, tile.overlay);
        floor_ids.push(floor);
        overlays.push(tile.overlay != 0);
        if overlay == Blocks::SPAWN {
            map.spawns += 1;
        }
        floors.set_raw(
            tile.x as u32,
            floors.height - 1 - tile.y as u32,
            map_color_for(
                world,
                &world.block_ref(Blocks::AIR),
                &world.block_ref(floor),
                &world.block_ref(overlay),
                crate::game::team::DERELICT,
            )
            .to_be_bytes(),
        );
    }
    // Original CachedTile is reused; only coordinates, block and present data
    // fields are changed while reading. Its floor remains the constructor air.
    let air = world.block_ref(Blocks::AIR);
    let mut cached = crate::world::CachedTile::new(air.clone());
    // MapIO's setBlock override initializes the next preview building with
    // this.team() before assigning this.build, including for static blocks.
    let mut team = crate::game::team::DERELICT;
    for (index, tile) in stored.tiles.array.iter().enumerate() {
        cached.set_coordinates(tile.x as i32, tile.y as i32);
        let block = resolve_block(&header, registry, tile.block);
        if document.version <= 3 && tile.block_run_continuation && block == Blocks::AIR {
            continue;
        }
        let x = tile.x as i32;
        let y = floors.height as i32 - 1 - tile.y as i32;
        let set_block = |cached: &mut crate::world::CachedTile,
                         floors: &mut RgbaImage,
                         walls: &mut RgbaImage| {
            cached.block = world.block_ref(block);
            let color = map_color_for(world, &cached.block, &air, &air, team);
            if color != 255 {
                preview_set(walls, x, y, color);
                preview_set(
                    floors,
                    x,
                    y + 1,
                    crate::arc::graphics::Color::new(0.0, 0.0, 0.0, 0.5).rgba(),
                );
            }
        };
        if !stored.linked_building_tiles.contains(&index) {
            set_block(&mut cached, &mut floors, &mut walls);
        }
        if stored.data_tiles.contains(&index) {
            cached.data = tile.data;
            cached.floor_data = tile.floor_data;
            cached.overlay_data = tile.overlay_data;
            cached.extra_data = tile.extra_data;
            if !world.resolve_block(&cached.block).synthetic() && cached.block != air {
                let color = block_minimap_color(world, &cached, &cached.block);
                if color != 0 {
                    preview_set(&mut walls, x, y, color);
                }
            } else if !overlays[index] && cached.block == air {
                let color = block_minimap_color(world, &cached, &world.block_ref(floor_ids[index]));
                if color != 0 {
                    preview_set(&mut floors, x, y, color);
                }
            }
        }
        if let Some(data) = tile.legacy_data {
            set_block(&mut cached, &mut floors, &mut walls);
            cached.data = data;
        }
        if let Some(building) = stored.buildings.get(&index) {
            if world.block(block).has_building() {
                team = preview_team(building, document.version)?;
            }
            // onReadBuilding runs even when a removed block's chunk was skipped.
            let color = crate::game::Team::get(team as i32).color.rgba();
            let size = world.block(block).size;
            let offset = -(size - 1) / 2;
            for dx in 0..size {
                for dy in 0..size {
                    preview_set(&mut walls, x + dx + offset, y - dy - offset, color);
                }
            }
            if world.block(block).subclass.as_deref() == Some("CoreBlock") {
                map.teams.insert(team as i32);
            }
        }
    }
    floors.draw(&walls, 0, 0, true);
    Ok(floors)
}

/// Pixmap.set clips at the image edge; setRaw is used only for known floor cells.
/// MapIO.generatePreview(Tiles): the live editor grid, without minimap fog,
/// darkness or entity overlays. Tile and Building definitions remain original.
pub fn generate_preview_tiles(
    world: &World,
    units: &crate::entities::unit_world::UnitWorld,
) -> crate::graphics::unit_icons::RgbaImage {
    use crate::graphics::minimap_renderer::{block_minimap_color, map_color_for};
    let mut image =
        crate::graphics::unit_icons::RgbaImage::new(world.width() as u32, world.height() as u32);
    let air = world.block_ref(crate::content::Blocks::AIR);
    for x in 0..world.width() {
        for y in 0..world.height() {
            let tile = world.tiles.getn(x, y);
            let mut color = 0;
            if !world.resolve_block(&tile.block).synthetic() && tile.block != air {
                color = block_minimap_color(world, tile, &tile.block);
            } else if tile.overlay == air && tile.block == air {
                color = block_minimap_color(world, tile, &tile.floor);
            }
            if color == 0 {
                let team = tile
                    .build
                    .as_ref()
                    .map_or(crate::game::team::DERELICT, |reference| {
                        world.resolve_building_ref(units, reference, None).team
                    });
                color = map_color_for(world, &tile.block, &tile.floor, &tile.overlay, team);
            }
            image.set_raw(x as u32, image.height - 1 - y as u32, color.to_be_bytes());
        }
    }
    image
}

/// Builds the editor's PNG export from the live tile grid.
///
/// This is the direct equivalent of `MapIO.writeImage(Tiles)`: blocks that
/// provide a map colour and have no building are emitted with that colour;
/// every other tile uses its floor colour.  Arc's Pixmap rows are top to
/// bottom while Mindustry tile coordinates are bottom to top, so the Y axis
/// is inverted here.
pub fn write_image(world: &World) -> crate::graphics::unit_icons::RgbaImage {
    use crate::graphics::unit_icons::RgbaImage;

    let mut image = RgbaImage::new(world.width() as u32, world.height() as u32);
    for tile in world.tiles.iter() {
        let block = world.resolve_block(&tile.block);
        let floor = world.resolve_block(&tile.floor);
        let color = if block.has_color && !block.has_building() {
            block.map_color.rgba()
        } else {
            floor.map_color.rgba()
        };
        image.set_raw(
            tile.x as u32,
            image.height - 1 - tile.y as u32,
            color.to_be_bytes(),
        );
    }
    image
}

fn preview_set(image: &mut crate::graphics::unit_icons::RgbaImage, x: i32, y: i32, rgba: u32) {
    if x >= 0 && y >= 0 && x < image.width as i32 && y < image.height as i32 {
        image.set_raw(x as u32, y as u32, rgba.to_be_bytes());
    }
}

/// Installs the map region into the authoritative world and restores implemented block state.
/// Campaign/entity/rule regions are handled by their respective game loaders.
pub fn load_map(
    file: &Path,
    world: &mut World,
    registry: &ContentRegistry,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<Map> {
    load_map_with(file, world, registry, None, combat, access, frame)
}
/// FilterContext supplies its post-load work here; editor loads pass no hook.
pub fn load_map_with(
    file: &Path,
    world: &mut World,
    registry: &ContentRegistry,
    before_end: Option<&mut dyn FnMut(&Map, &mut World) -> io::Result<()>>,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<Map> {
    load_map_context(
        file, world, registry, before_end, true, combat, access, frame,
    )
}

/// FileMapGenerator keeps the outer world's generation lifecycle open after filters.
pub fn load_map_context(
    file: &Path,
    world: &mut World,
    registry: &ContentRegistry,
    before_end: Option<&mut dyn FnMut(&Map, &mut World) -> io::Result<()>>,
    finish_load: bool,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<Map> {
    let document = save_io::read_file(file)?;
    install_document(
        file,
        world,
        registry,
        &document,
        before_end,
        finish_load,
        false,
        None,
        combat,
        access,
        frame,
    )
}

/// Persistent owner: switching maps must restore definitions changed by the last map.
pub type MapPatchState = crate::modding::data_manager::DataManager;

pub struct MapPatchContext<'a> {
    pub state: &'a mut MapPatchState,
    pub cache: &'a mut crate::modding::data_asset_cache::DataAssetCache,
    pub units: Option<&'a mut crate::entities::UnitWorld>,
    pub combat: Option<&'a mut crate::entities::CombatWorld>,
    pub weather: Option<&'a mut crate::entities::WeatherWorld>,
    pub planets: &'a mut crate::content::Planets,
    pub sector_presets: &'a mut crate::content::SectorPresets,
    pub headless: bool,
    pub random_uuid: &'a mut dyn FnMut() -> String,
    pub planet: Option<ContentId>,
    pub runtime: Option<&'a mut dyn crate::modding::data_manager::DataAssetRuntime>,
    /// Runtime loads dispatch the original synchronous, mutable-asset event here.
    /// Standalone map tools have no event listeners.
    pub on_load: Option<&'a mut dyn FnMut(&mut Vec<crate::modding::data::Asset>) -> io::Result<()>>,
}

/// Decodes and applies the original asset patch region before resolving world content.
pub fn load_map_patched(
    file: &Path,
    world: &mut World,
    registry: &mut ContentRegistry,
    context: MapPatchContext<'_>,
    before_end: Option<&mut dyn FnMut(&Map, &mut World) -> io::Result<()>>,
    finish_load: bool,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<Map> {
    let document = save_io::read_file(file)?;
    // Save11 and earlier install the temporary content mapper before firing
    // DataPatchLoadEvent. Preserve that ID mapping while the callback applies
    // its assets; v12 moved the patch region ahead of the content header.
    let early_header = if document.version <= 11 {
        Some(read_installed_header(&document, registry)?)
    } else {
        None
    };
    // Both phases must use the same simulation. A caller cannot also lend
    // these owners through MapPatchContext while install holds their borrows.
    apply_document_patches_with_owners(
        world,
        registry,
        &document,
        context,
        Some(&mut *access.world),
        Some(combat),
    )?;
    install_document_with_header(
        file,
        world,
        registry,
        &document,
        early_header.as_ref(),
        before_end,
        finish_load,
        true,
        None,
        combat,
        access,
        frame,
    )
}

/// Applies the patch phase separately so subsequent filters can borrow the same runtime.
pub fn apply_document_patches(
    world: &mut World,
    registry: &mut ContentRegistry,
    document: &save_io::SaveDocument,
    mut context: MapPatchContext<'_>,
) -> io::Result<()> {
    let units = context.units.take();
    let combat = context.combat.take();
    apply_document_patches_with_owners(world, registry, document, context, units, combat)
}

fn apply_document_patches_with_owners(
    world: &mut World,
    registry: &mut ContentRegistry,
    document: &save_io::SaveDocument,
    context: MapPatchContext<'_>,
    units: Option<&mut crate::entities::UnitWorld>,
    combat: Option<&mut CombatWorld>,
) -> io::Result<()> {
    let mut assets = read_document_patches(document, context.cache, context.random_uuid)?;
    if let Some(on_load) = context.on_load {
        on_load(&mut assets)?;
    }
    let patch_context = crate::modding::data_patcher::PatchContext {
        world,
        units,
        combat,
        weather: context.weather,
        registry,
        planets: context.planets,
        sector_presets: context.sector_presets,
        headless: context.headless,
        editor: false,
        planet: context.planet,
        world_lifecycle: None,
        content_array_fix: context.state.content_array_fix.clone(),
    };
    apply_loaded_patches(
        assets,
        patch_context,
        context.state,
        context.cache,
        context.runtime,
    )
}

pub(super) fn read_document_patches(
    document: &save_io::SaveDocument,
    cache: &mut crate::modding::data_asset_cache::DataAssetCache,
    random_uuid: &mut dyn FnMut() -> String,
) -> io::Result<Vec<crate::modding::data::Asset>> {
    if let Some(bytes) = document.region("patches") {
        let mut input = Reads::new(bytes);
        let assets = super::data_patches::read_data_patches(
            &mut input,
            document.version,
            cache,
            random_uuid,
        )?;
        if input.position() as usize != bytes.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "patch region read length mismatch",
            ));
        }
        Ok(assets)
    } else {
        Ok(Vec::new())
    }
}

pub(super) fn apply_loaded_patches(
    assets: Vec<crate::modding::data::Asset>,
    mut patch_context: crate::modding::data_patcher::PatchContext<'_>,
    state: &mut MapPatchState,
    cache: &mut crate::modding::data_asset_cache::DataAssetCache,
    mut runtime: Option<&mut dyn crate::modding::data_manager::DataAssetRuntime>,
) -> io::Result<()> {
    let report = match runtime.as_mut() {
        Some(backend) => state.load(assets, &mut patch_context, cache, Some(&mut **backend)),
        None => state.load(assets, &mut patch_context, cache, None),
    }
    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if !report.unimplemented.is_empty() {
        match runtime.as_mut() {
            Some(backend) => state.unload(&mut patch_context, Some(&mut **backend)),
            None => state.unload(&mut patch_context, None),
        }
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            report.unimplemented.join("; "),
        ));
    }
    Ok(())
}

pub struct MapEntityContext<'a> {
    pub units: &'a mut crate::entities::UnitWorld,
    pub rules: &'a crate::game::Rules,
    pub header: &'a ContentHeader,
    pub time: f32,
    pub read_buildings: Option<&'a mut Vec<crate::world::building_ref::BuildingRef>>,
}

/// SaveReadState's map-to-entities phase retains only mapper, clock and object
/// identities. Rules and unit content are borrowed after each synchronous created().
pub struct MapReadState<'a> {
    pub header: &'a ContentHeader,
    pub time: f32,
    pub read_buildings: &'a mut Vec<crate::world::building_ref::BuildingRef>,
}

pub fn install_document(
    file: &Path,
    world: &mut World,
    registry: &ContentRegistry,
    document: &save_io::SaveDocument,
    before_end: Option<&mut dyn FnMut(&Map, &mut World) -> io::Result<()>>,
    finish_load: bool,
    patches_applied: bool,
    entities: Option<MapReadState<'_>>,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<Map> {
    install_document_with_header(
        file,
        world,
        registry,
        document,
        None,
        before_end,
        finish_load,
        patches_applied,
        entities,
        combat,
        access,
        frame,
    )
}

fn install_document_with_header(
    file: &Path,
    world: &mut World,
    registry: &ContentRegistry,
    document: &save_io::SaveDocument,
    installed_header: Option<&ContentHeader>,
    before_end: Option<&mut dyn FnMut(&Map, &mut World) -> io::Result<()>>,
    finish_load: bool,
    patches_applied: bool,
    entities: Option<MapReadState<'_>>,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<Map> {
    let installed_header = entities
        .as_ref()
        .map(|context| context.header)
        .or(installed_header);
    let (header, stored) = map_content(&document, world, registry, installed_header)?;
    let map = info(file, &document, &header, &stored, world, registry)?;
    if entities.is_none() {
        frame.state.rules = super::json_io::read::<crate::game::Rules>(
            map.tags.get("rules").map_or("{}", String::as_str),
            registry,
        )
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    }
    if let Some(bytes) = document.region("patches").filter(|_| !patches_applied) {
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
        if document.version == 12 && input.read_i32()? != 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "map contains image assets; use the asset-aware map loader",
            ));
        }
    }
    match before_end {
        Some(before_end) => install_stored_map(
            world,
            registry,
            &header,
            &stored,
            document.version,
            Some(&mut |world| before_end(&map, world)),
            finish_load,
            entities,
            combat,
            access,
            frame,
        )?,
        None => install_stored_map(
            world,
            registry,
            &header,
            &stored,
            document.version,
            None,
            finish_load,
            entities,
            combat,
            access,
            frame,
        )?,
    }
    Ok(map)
}

/// Shared SaveVersion/NetworkIO map installation. The caller owns the surrounding
/// region stream and lifecycle; no metadata or synthetic document is fabricated.
pub fn install_stored_map(
    world: &mut World,
    registry: &ContentRegistry,
    header: &ContentHeader,
    stored: &StoredMap,
    version: i32,
    before_end: Option<&mut dyn FnMut(&mut World) -> io::Result<()>>,
    finish_load: bool,
    mut entities: Option<MapReadState<'_>>,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<()> {
    let opened_load = !world.is_generating();
    if opened_load {
        world.begin_map_load();
        frame.fire_event(
            world,
            access,
            &mut crate::game::event_type::WorldLoadBeginEvent,
            None,
            None,
        )?;
    }
    world.resize(stored.tiles.width, stored.tiles.height);
    let result = (|| -> io::Result<()> {
        for (index, tile) in stored.tiles.iter().enumerate() {
            world.create_map_tile(
                index,
                resolve_floor(header, registry, tile.floor),
                resolve_block(header, registry, tile.overlay),
            );
        }
        for (index, tile) in stored.tiles.iter().enumerate() {
            let block = resolve_block(header, registry, tile.block);
            if version <= 3 && tile.block_run_continuation && block == Blocks::AIR {
                continue;
            }
            let live = world.tiles.geti(index);
            let occupied = version <= 3
                && !tile.block_run_continuation
                && world.build_at(live.pos()).is_some_and(|building| {
                    building.tile_ref_opt() != Some(&live.object_ref())
                        && (block == Blocks::AIR || building.block == world.block_ref(block))
                });
            if !occupied && !stored.linked_building_tiles.contains(&index) {
                world.set_block(
                    tile.x as i32,
                    tile.y as i32,
                    block,
                    0,
                    0,
                    combat,
                    access,
                    frame,
                )?;
                if tile.block_run_continuation {
                    continue;
                }
                // Synchronous created() listeners can replace tile.build.
                if let Some(id) = world.tiles.geti(index).build_id() {
                    if let Some(context) = entities.as_mut() {
                        context.read_buildings.push(world.buildings[&id].object_ref());
                    }
                    world.buildings.get_mut(&id).unwrap().enabled = true;
                }
            }
            // Restore immediately after setBlock, even for a proxy cell. A
            // subsequent readAll or setBlock may itself modify these fields.
            if stored.data_tiles.contains(&index) {
                let live = world.tiles.geti_mut(index);
                live.data = tile.data;
                live.floor_data = tile.floor_data;
                live.overlay_data = tile.overlay_data;
                live.extra_data = tile.extra_data;
            }
            if let Some(data) = tile.legacy_data {
                world.set_block(
                    tile.x as i32,
                    tile.y as i32,
                    block,
                    0,
                    0,
                    combat,
                    access,
                    frame,
                )?;
                world.tiles.geti_mut(index).data = data;
            }
            if let Some(saved) = stored
                .buildings
                .get(&index)
                .filter(|_| world.block(block).has_building())
            {
                // Legacy occupied cells still consume the subclass state of
                // the existing building; only the placement was suppressed.
                let id = world.tiles.geti(index).build_id().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "Failed to read tile entity of block: {}",
                            world.block(block).name
                        ),
                    )
                })?;
                let mut input = Reads::new(saved.data.as_slice());
                let mut entity_context = MapEntityContext {
                    units: &mut *access.world,
                    rules: &frame.state.rules,
                    header,
                    time: entities.as_ref().map_or(world.time, |context| context.time),
                    read_buildings: None,
                };
                super::building_save::read_building_all(
                    &mut input,
                    world,
                    registry,
                    header,
                    &frame.state.rules,
                    id,
                    saved.revision,
                    version <= 3,
                    Some(&mut entity_context),
                )?;
                // ConveyorBuild.read performs one updateTile before the map
                // loader rebuilds proximity. Only the owning tile reads data.
                let building = &world.buildings[&id];
                if matches!(
                    world.logistics.states.get_ref(&building.reference),
                    Some(crate::world::blocks::distribution::runtime::LogisticsState::Conveyor(_))
                ) {
                    world.update_logistics_building(
                        building.tile,
                        access.world.last_delta,
                        combat,
                        access,
                        frame,
                    )?;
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
            }
        }
        if entities.is_none() {
            let mut processors = std::mem::take(&mut world.processors);
            let finish = processors.after_read_all(
                world,
                &frame.state.rules,
                &|kind, id| header.map_id(registry, kind, id),
                &|id| access.world.unit_ref(id),
            );
            world.processors = processors;
            finish?;
        }
        if let Some(before_end) = before_end {
            before_end(world)?;
        }
        Ok(())
    })();
    if finish_load && opened_load {
        world.end_map_load(combat, access, frame)?;
    }
    result
}
pub(super) fn read_legacy_base<R: Read>(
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
            header.map_id(registry, ContentType::Item, id)
        })?;
    }
    if let Some(power) = &mut building.power {
        power.read(input, true)?;
    }
    if let Some(liquids) = &mut building.liquids {
        liquids.read_mapped(input, true, |id| {
            header.map_id(registry, ContentType::Liquid, id)
        })?;
    }
    input.read_u8()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::read_content_header_region;

    #[test]
    fn content_region_must_be_consumed_exactly() {
        assert!(read_content_header_region(&[0]).is_ok());
        assert!(read_content_header_region(&[0, 0]).is_err());
    }
}
