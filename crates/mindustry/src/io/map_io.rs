// Source: core/src/mindustry/io/MapIO.java
use super::{
    data::Reads,
    save_io,
    save_version::{self, ContentHeader, StoredMap},
};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentType,
    entities::{CombatWorld, UnitCombatAccess},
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
    installed_header: Option<&ContentHeader>,
) -> io::Result<(ContentHeader, StoredMap)> {
    let content = document
        .region("content")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing content region"))?;
    let header = if let Some(header) = installed_header {
        header.clone()
    } else {
        let mut header = save_version::read_content_header(&mut Reads::new(content))?;
        header.install_mapper(registry);
        header
    };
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
    header.map_id(registry, ContentType::Block, id).unwrap_or(0)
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
    let document = save_io::read_file(&map.file)?;
    let (header, stored) = map_content(&document, world, registry, None)?;
    let mut floors = RgbaImage::new(map.width as u32, map.height as u32);
    let mut walls = RgbaImage::new(map.width as u32, map.height as u32);
    let mut floor_ids = Vec::with_capacity(stored.tiles.array.len());
    let mut overlays = Vec::with_capacity(stored.tiles.array.len());
    map.spawns = 0;
    map.teams.clear();
    for tile in &stored.tiles {
        let floor = resolve_block(&header, registry, tile.floor);
        let floor = if floor == crate::content::Blocks::AIR {
            crate::content::Blocks::STONE
        } else {
            floor
        };
        let overlay = resolve_block(&header, registry, tile.overlay);
        floor_ids.push(floor);
        overlays.push(overlay != crate::content::Blocks::AIR);
        if overlay == crate::content::Blocks::SPAWN {
            map.spawns += 1;
        }
        floors.set_raw(
            tile.x as u32,
            floors.height - 1 - tile.y as u32,
            map_color_for(
                world,
                &world.block_ref(crate::content::Blocks::AIR),
                &world.block_ref(floor),
                &world.block_ref(overlay),
                crate::game::team::DERELICT,
            )
            .to_be_bytes(),
        );
    }
    // Original CachedTile is reused; only coordinates, block and present data
    // fields are changed while reading. Its floor remains the constructor air.
    let air = world.block_ref(crate::content::Blocks::AIR);
    let mut cached = crate::world::Tile::with_blocks(0, 0, air.clone(), air.clone(), air.clone());
    let mut team = crate::game::team::DERELICT;
    let set_block = |cached: &mut crate::world::Tile, block, team,
                     floors: &mut RgbaImage, walls: &mut RgbaImage| {
        cached.block = block;
        let x = cached.x as i32;
        let y = floors.height as i32 - 1 - cached.y as i32;
        let color = map_color_for(world, &cached.block, &air, &air, team);
        if color != 255 {
            preview_set(walls, x, y, color);
            preview_set(
                floors, x, y + 1,
                crate::arc::graphics::Color::new(0.0, 0.0, 0.0, 0.5).rgba(),
            );
        }
    };
    let mut index = 0;
    while index < stored.tiles.array.len() {
        let tile = &stored.tiles.array[index];
        cached.set_coordinates(tile.x as i32, tile.y as i32);
        let block = resolve_block(&header, registry, tile.block);
        let x = tile.x as i32;
        let y = floors.height as i32 - 1 - tile.y as i32;
        if !stored.linked_building_tiles.contains(&index) {
            set_block(&mut cached, world.block_ref(block), team, &mut floors, &mut walls);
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
        if let Some(building) = stored.buildings.get(&index) {
            if world.block(block).has_building() {
                let mut input = Reads::new(building.data.as_slice());
                team = if document.version <= 3 {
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
                let color = crate::game::Team::get(team as i32).color.rgba();
                let size = world.block(block).size;
                let offset = -(size - 1) / 2;
                for dx in 0..size {
                    for dy in 0..size {
                        preview_set(&mut walls, x + dx + offset, y - dy - offset, color);
                    }
                }
                if world.block(block).flags.contains(&BlockFlag::Core) {
                    map.teams.insert(team as i32);
                }
            }
        }
        if let Some(data) = tile.legacy_data {
            set_block(&mut cached, world.block_ref(block), team, &mut floors, &mut walls);
            cached.data = data;
        }
        let end = index + tile.block_run as usize + 1;
        if document.version > 3 || block != crate::content::Blocks::AIR {
            for next in &stored.tiles.array[index + 1..end] {
                cached.set_coordinates(next.x as i32, next.y as i32);
                set_block(&mut cached, world.block_ref(block), team, &mut floors, &mut walls);
            }
        }
        index = end;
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
    let mut image = crate::graphics::unit_icons::RgbaImage::new(
        world.width() as u32, world.height() as u32,
    );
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
                let team = tile.build.as_ref().map_or(crate::game::team::DERELICT, |reference| {
                    world.resolve_building_ref(units, reference, None).team
                });
                color = map_color_for(world, &tile.block, &tile.floor, &tile.overlay, team);
            }
            image.set_raw(x as u32, image.height - 1 - y as u32, color.to_be_bytes());
        }
    }
    image
}

/// MapIO.writeImage exports the environment palette, not a minimap preview.
/// Synthetic building data and overlays are deliberately not represented.
pub fn write_image(world: &World) -> crate::graphics::unit_icons::RgbaImage {
    let mut image = crate::graphics::unit_icons::RgbaImage::new(
        world.width() as u32, world.height() as u32,
    );
    for tile in &world.tiles {
        let block = world.resolve_block(&tile.block);
        let color = if block.has_color && !block.has_building() {
            block.map_color.rgba()
        } else {
            world.resolve_block(&tile.floor).map_color.rgba()
        };
        image.set_raw(tile.x as u32, image.height - 1 - tile.y as u32, color.to_be_bytes());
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

/// Inputs that remain available while a map host dispatches DataPatchLoadEvent.
pub struct MapPatchHost<'a> {
    pub state: &'a mut MapPatchState,
    pub cache: &'a mut crate::modding::data_asset_cache::DataAssetCache,
    pub headless: bool,
    pub random_uuid: &'a mut dyn FnMut() -> String,
    pub planet: Option<&'a str>,
    pub block_post_init: &'a mut crate::modding::data_patcher::BlockPostInit<'a>,
    pub sounds: crate::modding::declared_sounds::DeclaredSounds,
    pub runtime: Option<&'a mut dyn crate::modding::data_manager::DataAssetRuntime>,
    /// Runtime loads dispatch the original synchronous, mutable-asset event here.
    /// Standalone map tools have no event listeners.
    pub on_load: Option<&'a mut dyn FnMut(&crate::modding::data::AssetSeq) -> io::Result<()>>,
}

/// The simulation owners are lent just for patch application. A frame-based
/// loader can reborrow its owners after dispatch and resume with the same frame.
pub struct MapPatchContext<'frame, 'host> {
    pub host: MapPatchHost<'host>,
    pub units: &'frame mut crate::entities::UnitWorld,
    pub combat: &'frame mut crate::entities::CombatWorld,
    pub weather: &'frame mut crate::entities::WeatherWorld,
    pub effects: &'frame mut crate::entities::effect::EffectSystem,
    pub waves: &'frame mut crate::game::Waves,
}

/// Decodes and applies the original asset patch region before resolving world content.
pub fn load_map_patched(
    file: &Path,
    world: &mut World,
    registry: &mut ContentRegistry,
    host: MapPatchHost<'_>,
    waves: &mut crate::game::Waves,
    before_end: Option<&mut dyn FnMut(&Map, &mut World) -> io::Result<()>>,
    finish_load: bool,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<Map> {
    let document = save_io::read_file(file)?;
    let assets = read_document_assets(&document, host.cache, &mut *host.random_uuid)?;
    let mut event = crate::game::event_type::DataPatchLoadEvent::new(assets.clone());
    frame.fire_combat_event(world, access, combat, &mut event, None, None, None)?;
    apply_decoded_patches(world, registry, assets, MapPatchContext {
        host,
        units: &mut *access.world,
        combat,
        weather: &mut *frame.weather,
        effects: &mut *frame.effects,
        waves,
    })?;
    install_document(
        file,
        world,
        registry,
        &document,
        before_end,
        finish_load,
        true,
        None,
        combat,
        access,
        frame,
    )
}

/// Decode the source sequence before borrowing world owners for asset installation.
pub fn read_document_assets(
    document: &save_io::SaveDocument,
    cache: &mut crate::modding::data_asset_cache::DataAssetCache,
    random_uuid: impl FnMut() -> String,
) -> io::Result<crate::modding::data::AssetSeq> {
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
        Ok(crate::modding::data::AssetSeq::new(Vec::new()))
    }
}

/// Applies the patch phase separately so subsequent filters can borrow the same runtime.
pub fn apply_document_patches(
    world: &mut World,
    registry: &mut ContentRegistry,
    document: &save_io::SaveDocument,
    context: MapPatchContext<'_, '_>,
) -> io::Result<()> {
    let assets = read_document_assets(document, context.host.cache, &mut *context.host.random_uuid)?;
    apply_decoded_patches(world, registry, assets, context)
}

/// The event and this loader retain the same input sequence. DataManager retains
/// the asset objects in its own collection, leaving this sequence independently editable.
pub fn apply_decoded_patches(
    world: &mut World,
    registry: &mut ContentRegistry,
    assets: crate::modding::data::AssetSeq,
    context: MapPatchContext<'_, '_>,
) -> io::Result<()> {
    use crate::modding::data_patcher::PatchContext;
    let host = context.host;
    if let Some(on_load) = host.on_load {
        on_load(&assets)?;
    }
    let weather = std::cell::RefCell::new(&mut *context.weather);
    let effects = std::cell::RefCell::new(&mut *context.effects);
    let effect_reader = |value: &crate::io::json_reader::Jval, sounds: &crate::modding::declared_assets::EffectSoundContext<'_>, warnings: &mut Vec<String>| {
        crate::modding::content_parser::ContentParser::read_effect(
            value, &mut **effects.borrow_mut(), sounds, warnings, false,
        )
    };
    let mut patch_context = PatchContext {
        world,
        units: Some(context.units),
        combat: Some(context.combat),
        weather: &weather,
        effects: &effects,
        waves: context.waves,
        registry,
        headless: host.headless,
        editor: false,
        planet: host.planet,
        block_post_init: host.block_post_init,
        effect_reader: &effect_reader,
        sounds: host.sounds,
        world_lifecycle: None,
        content_array_fix: host.state.content_array_fix.clone(),
    };
    let mut runtime = host.runtime;
    let report = match runtime.as_mut() {
        Some(backend) => host.state.load(
            assets,
            &mut patch_context,
            host.cache,
            Some(&mut **backend),
        ),
        None => host
            .state
            .load(assets, &mut patch_context, host.cache, None),
    }
    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if !report.unimplemented.is_empty() {
        match runtime.as_mut() {
            Some(backend) => host
                .state
                .unload(&mut patch_context, Some(&mut **backend)),
            None => host.state.unload(&mut patch_context, None),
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
    pub combat: &'a mut CombatWorld,
    pub lifecycle: &'a mut dyn super::entity_save::EntityReadLifecycle,
    pub header: &'a ContentHeader,
    pub time: f32,
    pub read_buildings: Option<&'a mut Vec<crate::world::building_ref::BuildingRef>>,
}

/// SaveReadState's map-to-entities phase retains only mapper, clock and object
/// identities. Rules and unit content are borrowed through the actual frame after each synchronous created().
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
    let (header, stored) = map_content(
        &document,
        world,
        registry,
        entities.as_ref().map(|context| context.header),
    )?;
    let map = info(file, &document, &header, &stored, world, registry)?;
    if entities.is_none() {
        frame.state.rules = crate::game::RulesRef::new(super::json_io::read::<crate::game::Rules>(
            map.tags.get("rules").map_or("{}", String::as_str),
            registry,
            &crate::io::json_io::JsonReadContext { building: &|position| world.current_build_ref(position), marker_textures: frame.services.marker_textures, unit_internal: &|reference| access.world.resolve_unit_type(reference).internal },
        )
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?);
        access.world.rules = frame.state.rules.clone();
        world.processors.rules = frame.state.rules.clone();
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
    }
    world.resize(stored.tiles.width, stored.tiles.height);
    let result = (|| -> io::Result<()> {
        let stone = registry
            .id(ContentType::Block, "stone")
            .expect("official content registers stone");
        for (index, tile) in stored.tiles.iter().enumerate() {
            let floor = resolve_block(&header, registry, tile.floor);
            world.create_map_tile(
                index,
                if floor == 0 { stone } else { floor },
                resolve_block(&header, registry, tile.overlay),
            );
        }
        let mut index = 0;
        while index < stored.tiles.array.len() {
            let tile = &stored.tiles.array[index];
            let block = world.block_ref(resolve_block(&header, registry, tile.block));
            let original_tile = world.tiles.geti(index).object_ref();
            let building_id = if stored.linked_building_tiles.contains(&index) {
                None
            } else {
                // LegacySaveVersion skips placement on occupied proxies, not their saved read.
                let live = world.resolve_tile(&original_tile);
                let occupied = version <= 3 && live.build_id().is_some_and(|id| {
                    let building = &world.buildings[&id];
                    building.tile_ref() != &live.object_ref()
                        && (block == world.block_ref(0) || building.block == block)
                });
                if !occupied {
                    world.set_block_on_tile(
                        &original_tile,
                        block.clone(),
                        0,
                        0,
                        combat,
                        access,
                        frame,
                        None,
                    )?;
                    // created() and its synchronous listeners can replace tile.build.
                    // SaveVersion reads the tile's object after setBlock, not its return value.
                    if let Some(id) = world.resolve_tile(&original_tile).build_id() {
                        if let Some(context) = entities.as_mut() {
                            context
                                .read_buildings
                                .push(world.buildings[&id].object_ref());
                        }
                        world.buildings.get_mut(&id).unwrap().enabled = true;
                    }
                }
                world.resolve_tile(&original_tile).build_id()
            };
            // Restore each tile after setBlock and before readAll, including multiblock proxies.
            if stored.data_tiles.contains(&index) {
                let live = world.resolve_tile_mut(&original_tile);
                live.data = tile.data;
                live.floor_data = tile.floor_data;
                live.overlay_data = tile.overlay_data;
                live.extra_data = tile.extra_data;
            }
            if let (Some(id), Some(saved)) = (building_id, stored.buildings.get(&index)) {
                let mut input = Reads::new(saved.data.as_slice());
                let mut entity_context = MapEntityContext {
                    units: &mut *access.world,
                    combat: &mut *combat,
                    lifecycle: &mut *frame,
                    header,
                    time: entities.as_ref().map_or(world.time, |context| context.time),
                    read_buildings: None,
                };
                super::building_save::read_building_all(
                    &mut input,
                    world,
                    registry,
                    header,
                    id,
                    saved.revision,
                    version <= 3,
                    &mut entity_context,
                )?;
                if input.position() as usize != saved.data.len() {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!(
                            "block '{}' revision {} has {} unread state bytes",
                            world.resolve_block(&block).name,
                            saved.revision,
                            saved.data.len() - input.position() as usize
                        ),
                    ));
                }
            }
            if let Some(data) = tile.legacy_data {
                // ShortChunkSaveVersion performs this second placement after the
                // seven-byte assignment, without registering its new building.
                world.set_block_on_tile(
                    &original_tile, block.clone(), 0, 0, combat, access, frame, None,
                )?;
                world.resolve_tile_mut(&original_tile).data = data;
            }
            // Run tails only place blocks: no enabled assignment or allBuildings entry.
            // LegacySaveVersion skips air tails, but still processes the run head.
            let end = index + tile.block_run as usize + 1;
            if version > 3 || block != world.block_ref(0) {
                for next in index + 1..end {
                    let target = world.tiles.geti(next).object_ref();
                    world.set_block_on_tile(
                        &target, block.clone(), 0, 0, combat, access, frame, None,
                    )?;
                }
            }
            index = end;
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
            header.map_id(registry, ContentType::Item, id).map(|id| registry.item_reference(id))
        })?;
    }
    if let Some(power) = &mut building.power {
        power.read(input, true)?;
    }
    if let Some(liquids) = &mut building.liquids {
        liquids.read_mapped(input, true, |id| {
            header.map_id(registry, ContentType::Liquid, id).map(|id| registry.liquid_reference(id))
        })?;
    }
    input.read_u8()?;
    Ok(())
}
