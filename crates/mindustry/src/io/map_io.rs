// Source: core/src/mindustry/io/MapIO.java
// Source: core/src/mindustry/io/SaveIO.java, SaveVersion.java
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
    world::{Building, Tile, TileKind, meta::BlockFlag, modules::BlockModule},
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
    let map = read_stored_map(&mut input, document.version, &header, world, registry)?;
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
    let mut header = save_version::read_content_header(&mut Reads::new(content))?;
    header.install_mapper(registry);
    Ok(header)
}

fn read_stored_map<R: Read>(
    input: &mut Reads<R>,
    version: i32,
    header: &ContentHeader,
    world: &World,
    registry: &ContentRegistry,
) -> io::Result<StoredMap> {
    match version {
        1..=3 => save_version::read_legacy_map(input, |id| {
            world
                .block(resolve_block(header, registry, id))
                .has_building()
        }),
        4..=9 => save_version::read_short_chunk_map(input),
        10..=13 => save_version::read_map(input),
        _ => unreachable!(),
    }
}

fn resolve_block(header: &ContentHeader, registry: &ContentRegistry, id: ContentId) -> ContentId {
    // SaveVersion maps removed blocks to air; old official names use its migration table.
    header.map_id(registry, ContentType::Block, id).unwrap_or(0)
}

// SaveVersion.readMap replaces the wire ID before WorldContext.create maps it.
fn resolve_floor(header: &ContentHeader, registry: &ContentRegistry, id: ContentId) -> ContentId {
    use crate::content::Blocks;
    match resolve_block(header, registry, id) {
        Blocks::AIR => resolve_block(header, registry, Blocks::STONE),
        floor => floor,
    }
}

fn stored_team(building: &save_version::StoredBuilding, version: i32) -> io::Result<crate::TeamId> {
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
        if header.name(ContentType::Block, tile.overlay) == Some("spawn") {
            map.spawns += 1;
        }
    }
    for (&index, building) in &stored.buildings {
        let id = resolve_block(header, registry, stored.tiles.array[index].block);
        if world.blocks[id as usize].flags.contains(&BlockFlag::Core) {
            map.teams
                .insert(stored_team(building, document.version)? as i32);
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

fn preview_region<R: Read, T>(
    name: &str,
    input: &mut Reads<R>,
    read: impl FnOnce(&mut Reads<R>) -> io::Result<T>,
) -> io::Result<T> {
    let mut value = None;
    super::save_file_reader::read_region(name, input, |input| {
        value = Some(read(input)?);
        Ok(())
    })?;
    Ok(value.unwrap())
}

// MapIO.generatePreview(Map) uses one CachedTile for the entire block pass.
// Only the desktop host owns the simulation services needed by virtual created/read.
enum Preview<'a, 'services> {
    Catalog {
        world: &'a World,
        tile: crate::world::CachedTile,
        building: Option<Building>,
    },
    Desktop {
        world: &'a mut World,
        tile: crate::world::TileRef,
        units: &'a mut crate::entities::UnitWorld,
        combat: &'a mut CombatWorld,
        frame: UnitFrameContext<'a, 'services>,
        time: f32,
        delta: f32,
    },
}

impl Preview<'_, '_> {
    fn world(&self) -> &World {
        match self {
            Self::Catalog { world, .. } => world,
            Self::Desktop { world, .. } => world,
        }
    }

    fn tile(&self) -> &Tile {
        match self {
            Self::Catalog { tile, .. } => tile.tile(),
            Self::Desktop { world, tile, .. } => world.resolve_tile(tile),
        }
    }

    fn tile_mut(&mut self) -> &mut Tile {
        match self {
            Self::Catalog { tile, .. } => tile.tile_mut(),
            Self::Desktop { world, tile, .. } => world.resolve_tile_mut(tile),
        }
    }

    fn team(&self) -> crate::TeamId {
        let building = match self {
            Self::Catalog { building, .. } => building.as_ref(),
            Self::Desktop { world, tile, .. } => world
                .resolve_tile(tile)
                .build_id()
                .map(|id| &world.buildings[&id]),
        };
        building.map_or(crate::game::team::DERELICT, |building| building.team)
    }

    // No remove callbacks: the previous receiver was never added to a group.
    fn release_building(&mut self) {
        let Self::Desktop {
            world, tile, units, ..
        } = self
        else {
            return;
        };
        let Some(reference) = world.resolve_tile_mut(tile).build.take() else {
            return;
        };
        let (state, _) = world.take_building_owned_state(&reference);
        if let Some(power) = &state.build.power {
            world.logistics.graphs.remove(&power.graph);
        }
        if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(turret)) =
            state
                .defense
                .as_ref()
                .and_then(|state| state.defense.as_ref())
        {
            units.block_units.remove(&turret.unit.id());
        }
        if state.cargo.is_some() {
            world
                .cargo
                .state_refs
                .borrow_mut()
                .remove(&reference.object_id());
        }
        // A CoreChangeEvent listener may still own the original receiver.
        if reference.reference_count() > 2 {
            world.retain_removed_building(state);
        }
    }

    fn set_block(&mut self, block: ContentId) -> io::Result<()> {
        use crate::world::blocks::{
            defense::block_unit_world,
            distribution::runtime::LogisticsBlock,
            payloads::{BuildingOwnedState, building_owned_state::BuildingOwnedLocation},
            power::{PowerGraph, placement_callbacks},
            storage::core_lifecycle,
        };

        let team = self.team();
        let block = self.world().block_ref(block);
        crate::world::CachedTile::set_block_reference(self.tile_mut(), block.clone());
        let world = self.world();
        let definition = world.resolve_block(&block);
        // newBuilding() also constructs a real receiver for air and static walls.
        let mut state = BuildingOwnedState::new(
            definition,
            team,
            (world.item_count, world.liquid_count),
            0,
            self.tile().object_ref(),
            &world.liquids,
        );
        state.build.set_tile(self.tile(), definition, 0);
        if let Self::Desktop { world, units, .. } = self {
            state.initialize_state(world, units);
        }
        let graph = state.build.power.is_some().then(|| {
            // PowerModule constructs PowerGraphUpdater.create() after the block
            // subclass constructor. Rust stores the updater on the graph itself.
            let _updater_id = crate::entities::entity_group::next_id();
            let mut graph = PowerGraph::new();
            graph.add_building(&mut state.build, self.world().resolve_block(&block));
            graph
        });
        let reference = state.build.object_ref();
        let id = state.build.id;
        match self {
            Self::Catalog {
                world,
                tile,
                building,
            } => {
                placement_callbacks::created(world, &block);
                tile.tile_mut().build = Some(reference);
                *building = Some(state.build);
            }
            Self::Desktop {
                world,
                tile,
                units,
                combat,
                frame,
                ..
            } => {
                // Give readAll its normal receiver and subtype stores, without
                // binding any active grid position, updater or entity group.
                world.restore_building_owned_state(state, BuildingOwnedLocation::Live { key: id });
                if let Some(graph) = graph {
                    world.logistics.graphs.insert(graph.id(), graph);
                }
                let mut access = UnitCombatAccess::new(units);
                block_unit_world::check_allow_update(
                    world,
                    &mut access,
                    frame,
                    &reference,
                    None,
                    None,
                );
                placement_callbacks::created(world, &block);
                world.production.created(id, &block, tile.pos());
                world.defense.created(&world.buildings[&id]);
                world.payloads.created(
                    id,
                    &block,
                    crate::world::BuildingCreateContext {
                        state: frame.state,
                        unit_types: &access.world.unit_types,
                        network_client: frame.services.net.client(),
                    },
                );
                let core = matches!(
                    world.logistics.definition(&block).as_deref(),
                    Some(LogisticsBlock::Core(_))
                );
                let result = if core {
                    core_lifecycle::created(
                        world,
                        &mut access,
                        combat,
                        frame,
                        &reference,
                        None,
                        None,
                    )
                } else {
                    Ok(())
                };
                // The previous tile.build remains visible during init/created.
                self.release_building();
                self.tile_mut().build = Some(reference);
                result?;
            }
        }
        Ok(())
    }

    fn read_building(
        &mut self,
        saved: &save_version::StoredBuilding,
        version: i32,
        header: &ContentHeader,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        match self {
            Self::Desktop {
                world,
                tile,
                units,
                combat,
                frame,
                time,
                delta,
            } => {
                let id = world.resolve_tile(tile).build_id().unwrap();
                let mut entities = MapEntityContext {
                    units,
                    combat,
                    lifecycle: frame,
                    header,
                    time: *time,
                    delta: *delta,
                    read_buildings: None,
                };
                read_stored_building(world, registry, id, saved, version, &mut entities)
            }
            Self::Catalog {
                world, building, ..
            } => {
                let building = building.as_mut().unwrap();
                let mut input = Reads::new(saved.data.as_slice());
                if version <= 3 {
                    read_legacy_base(building, &mut input, header, registry)
                } else {
                    building.read_base_mapped(
                        &mut input,
                        world.resolve_block(&building.block),
                        (world.item_count, world.liquid_count),
                        &world.liquids,
                        |id| {
                            header
                                .map_id(registry, ContentType::Item, id)
                                .map(|id| registry.item_reference(id))
                        },
                        |id| {
                            header
                                .map_id(registry, ContentType::Liquid, id)
                                .map(|id| registry.liquid_reference(id))
                        },
                    )
                }
            }
        }
    }
}

/// Standalone catalog tools have read-only definitions and no event host.
pub fn generate_preview(
    map: &mut Map,
    world: &World,
    registry: &ContentRegistry,
) -> io::Result<crate::graphics::unit_icons::RgbaImage> {
    let tile = crate::world::CachedTile::new(world.block_ref(crate::content::Blocks::AIR));
    generate_preview_map(
        map,
        &mut Preview::Catalog {
            world,
            tile,
            building: None,
        },
        registry,
    )
}

/// MapIO.generatePreview(Map) on the desktop, including Building.init(false).
pub fn generate_preview_runtime(
    map: &mut Map,
    logic: &mut crate::core::Logic,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
) -> io::Result<crate::graphics::unit_icons::RgbaImage> {
    let registry = services.registry;
    let world = &mut logic.world;
    let cached = crate::world::CachedTile::new(world.block_ref(crate::content::Blocks::AIR)).into_tile();
    let tile = cached.object_ref();
    // Retained tile storage lets callbacks resolve this exact object while
    // world.tile(x, y) keeps returning the original live-world tile.
    world.tiles.retired.insert(tile.object_id(), cached);
    let mut preview = Preview::Desktop {
        world,
        tile: tile.clone(),
        units: &mut logic.units,
        combat: &mut logic.combat,
        time: logic.time.time,
        delta: logic.time.delta,
        frame: UnitFrameContext {
            event_owners: crate::core::simulation_events::EventOwners::default(),
            weather: &mut logic.weather,
            detached_turrets: Vec::new(),
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services,
        },
    };
    let result = generate_preview_map(map, &mut preview, registry);
    preview.release_building();
    drop(preview);
    if world.resolve_tile(&tile).reference_count() == 2 {
        world.tiles.retired.remove(&tile.object_id());
    }
    result
}

/// The preview content header resolves names but skips the patch region.
fn generate_preview_map(
    map: &mut Map,
    preview: &mut Preview<'_, '_>,
    registry: &ContentRegistry,
) -> io::Result<crate::graphics::unit_icons::RgbaImage> {
    use super::save_file_reader::skip_chunk;

    map.spawns = 0;
    map.teams.clear();
    // MapIO stops at the map region, before entities, markers and custom chunks.
    let stream = save_io::get_stream(&map.file)?.into_inner();
    let mut input = Reads::new(io::BufReader::new(stream));
    let (version, _) = save_io::read_metadata(&mut input)?;
    if version >= 12 {
        skip_chunk(&mut input)?;
    }
    let mut header = preview_region("content", &mut input, save_version::read_content_header)?;
    header.install_mapper(registry);
    if version == 11 {
        skip_chunk(&mut input)?;
    }
    if let Preview::Desktop { world, .. } = preview {
        world.set_generating(true);
    }
    let result = preview_region("preview_map", &mut input, |input| {
        let stored = read_stored_map(input, version, &header, preview.world(), registry)?;
        render_preview(map, preview, registry, &header, version, &stored)
    });
    if let Preview::Desktop { world, .. } = preview {
        world.set_generating(false);
    }
    result
}

fn render_preview(
    map: &mut Map,
    preview: &mut Preview<'_, '_>,
    registry: &ContentRegistry,
    header: &ContentHeader,
    version: i32,
    stored: &StoredMap,
) -> io::Result<crate::graphics::unit_icons::RgbaImage> {
    use crate::{
        content::Blocks,
        game::team::DERELICT,
        graphics::{
            minimap_renderer::{block_minimap_color, map_color_for},
            unit_icons::RgbaImage,
        },
        world::blocks::distribution::runtime::LogisticsBlock,
    };
    let world = preview.world();

    let mut floors = RgbaImage::new(map.width as u32, map.height as u32);
    let mut walls = RgbaImage::new(map.width as u32, map.height as u32);
    let air = world.block_ref(Blocks::AIR);
    let mut terrain = vec![(Blocks::AIR, false); (map.width * map.height) as usize];
    let index_error =
        || io::Error::new(io::ErrorKind::InvalidData, "tile index outside map preview");
    for tile in &stored.tiles {
        let floor = resolve_floor(header, registry, tile.floor);
        let overlay = resolve_block(header, registry, tile.overlay);
        let x = tile.x as i32;
        let y = tile.y as i32;
        let color = map_color_for(
            world,
            &air,
            &world.block_ref(floor),
            &world.block_ref(overlay),
            DERELICT,
        );
        preview_set(&mut floors, x, map.height - 1 - y, color);
        if overlay == Blocks::SPAWN {
            map.spawns += 1;
        }
        let cell = (x + y * map.width) as usize;
        *terrain.get_mut(cell).ok_or_else(index_error)? = (floor, tile.overlay != 0);
    }

    // Original CachedTile is reused. Only coordinates, block and present data
    // fields are changed while reading. Its floor remains the constructor air.
    // WorldContext.tile also uses the preview width for every block-run tail.
    let set_position = |tile: &mut crate::world::Tile, index: usize| {
        tile.set_coordinates(index as i32 % map.width, index as i32 / map.width);
    };
    let set_block = |preview: &mut Preview<'_, '_>,
                     block,
                     floors: &mut RgbaImage,
                     walls: &mut RgbaImage|
     -> io::Result<()> {
        preview.set_block(block)?;
        let cached = preview.tile();
        let x = cached.x as i32;
        let y = floors.height as i32 - 1 - cached.y as i32;
        let color = map_color_for(preview.world(), &cached.block, &air, &air, preview.team());
        if color != 255 {
            preview_set(walls, x, y, color);
            preview_set(
                floors,
                x,
                y + 1,
                crate::arc::graphics::Color::new(0.0, 0.0, 0.0, 0.5).rgba(),
            );
        }
        Ok(())
    };
    let mut index = 0;
    while index < stored.tiles.array.len() {
        let tile = &stored.tiles.array[index];
        set_position(preview.tile_mut(), index);
        let block = resolve_block(header, registry, tile.block);
        let x = preview.tile().x as i32;
        let y = map.height - 1 - preview.tile().y as i32;
        if !stored.linked_building_tiles.contains(&index) {
            set_block(preview, block, &mut floors, &mut walls)?;
            if let Preview::Desktop { world, tile, .. } = preview {
                let id = world.resolve_tile(tile).build_id().unwrap();
                world.buildings.get_mut(&id).unwrap().enabled = true;
            }
        }
        if stored.data_tiles.contains(&index) {
            let cached = preview.tile_mut();
            cached.data = tile.data;
            cached.floor_data = tile.floor_data;
            cached.overlay_data = tile.overlay_data;
            cached.extra_data = tile.extra_data;
            let cached = preview.tile();
            let world = preview.world();
            let &(floor, _) = terrain.get(index).ok_or_else(index_error)?;
            if !world.resolve_block(&cached.block).synthetic() && cached.block != air {
                let color = block_minimap_color(world, cached, &cached.block);
                if color != 0 {
                    preview_set(&mut walls, x, y, color);
                }
            } else {
                // MapIO uses Tile.array() (the current world's stride) for the
                // raw overlay flag, but the preview's stride for floorIds.
                let &(_, has_overlay) = terrain
                    .get(cached.array(world.width()))
                    .ok_or_else(index_error)?;
                if !has_overlay && cached.block == air {
                    let color = block_minimap_color(world, cached, &world.block_ref(floor));
                    if color != 0 {
                        preview_set(&mut floors, x, y, color);
                    }
                }
            }
        }
        if let Some(building) = stored.buildings.get(&index) {
            // CachedTile.setBlock initializes a building with the previous team.
            // SaveVersion still calls onReadBuilding when it skips a removed type.
            if preview.world().block(block).has_building() {
                preview.read_building(building, version, header, registry)?;
            }
            let team = preview.team();
            let world = preview.world();
            let cached = preview.tile();
            let definition = world.resolve_block(&cached.block);
            let color = crate::game::Team::get(team as i32).color.rgba();
            let size = definition.size;
            let offset = -(size - 1) / 2;
            for dx in 0..size {
                for dy in 0..size {
                    preview_set(&mut walls, x + dx + offset, y - dy - offset, color);
                }
            }
            if matches!(
                world.logistics.definition(&cached.block).as_deref(),
                Some(LogisticsBlock::Core(_))
            ) {
                map.teams.insert(team as i32);
            }
        }
        if let Some(data) = tile.legacy_data {
            set_block(preview, block, &mut floors, &mut walls)?;
            preview.tile_mut().data = data;
        }
        let end = index + tile.block_run as usize + 1;
        if version > 3 || block != Blocks::AIR {
            for next in index + 1..end {
                set_position(preview.tile_mut(), next);
                set_block(preview, block, &mut floors, &mut walls)?;
            }
        }
        index = end;
    }
    floors.draw(&walls, 0, 0, true);
    Ok(floors)
}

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

/// MapIO.writeImage exports the environment palette, not a minimap preview.
/// Synthetic building data and overlays are deliberately not represented.
pub fn write_image(world: &World) -> crate::graphics::unit_icons::RgbaImage {
    let mut image =
        crate::graphics::unit_icons::RgbaImage::new(world.width() as u32, world.height() as u32);
    for tile in &world.tiles {
        let block = world.resolve_block(&tile.block);
        let color = if block.has_color && !block.has_building() {
            block.map_color.rgba()
        } else {
            world.resolve_block(&tile.floor).map_color.rgba()
        };
        image.set_raw(
            tile.x as u32,
            image.height - 1 - tile.y as u32,
            color.to_be_bytes(),
        );
    }
    image
}

/// Arc Pixmap.set clips coordinates at the image edge.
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
/// FilterContext supplies its post-load work here.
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
    pub planets: &'frame mut crate::content::Planets,
    pub sector_presets: &'frame mut crate::content::SectorPresets,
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
    planets: &mut crate::content::Planets,
    sector_presets: &mut crate::content::SectorPresets,
    waves: &mut crate::game::Waves,
    before_end: Option<&mut dyn FnMut(&Map, &mut World) -> io::Result<()>>,
    finish_load: bool,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<Map> {
    let document = save_io::read_file(file)?;
    // Save11 and earlier install the content mapper before the patch-load event.
    let early_header = if document.version <= 11 {
        Some(read_installed_header(&document, registry)?)
    } else {
        None
    };
    let assets = read_document_assets(&document, host.cache, &mut *host.random_uuid)?;
    let mut event = crate::game::event_type::DataPatchLoadEvent::new(assets.clone());
    frame.fire_combat_event(world, access, combat, &mut event, None, None, None)?;
    apply_decoded_patches(
        world,
        registry,
        assets,
        MapPatchContext {
            host,
            planets,
            sector_presets,
            units: &mut *access.world,
            combat,
            weather: &mut *frame.weather,
            effects: &mut *frame.effects,
            waves,
        },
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
    let assets =
        read_document_assets(document, context.host.cache, &mut *context.host.random_uuid)?;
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
    let effect_reader = |value: &crate::io::json_reader::Jval,
                         sounds: &crate::modding::declared_assets::EffectSoundContext<'_>,
                         warnings: &mut Vec<String>| {
        crate::modding::content_parser::ContentParser::read_effect(
            value,
            &mut **effects.borrow_mut(),
            sounds,
            warnings,
            false,
        )
    };
    let mut block_post_init =
        |block: &mut crate::world::Block,
         items: &crate::type_::ItemStore,
         planets: &mut crate::content::Planets| {
            block.post_init(items, &planets.all, crate::content::Planets::SUN);
        };
    let mut patch_context = PatchContext {
        world,
        units: Some(context.units),
        combat: Some(context.combat),
        planets: context.planets,
        sector_presets: context.sector_presets,
        weather: &weather,
        effects: &effects,
        waves: context.waves,
        registry,
        headless: host.headless,
        editor: false,
        planet: host.planet,
        block_post_init: &mut block_post_init,
        effect_reader: &effect_reader,
        sounds: host.sounds,
        world_lifecycle: None,
        content_array_fix: host.state.content_array_fix.clone(),
    };
    let mut runtime = host.runtime;
    let report = match runtime.as_mut() {
        Some(backend) => {
            host.state
                .load(assets, &mut patch_context, host.cache, Some(&mut **backend))
        }
        None => host
            .state
            .load(assets, &mut patch_context, host.cache, None),
    }
    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if !report.unimplemented.is_empty() {
        match runtime.as_mut() {
            Some(backend) => host.state.unload(&mut patch_context, Some(&mut **backend)),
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
    pub delta: f32,
    pub read_buildings: Option<&'a mut Vec<crate::world::building_ref::BuildingRef>>,
}

/// SaveReadState's map-to-entities phase retains only mapper, clock and object
/// identities. Rules and unit content are borrowed through the actual frame after each synchronous created().
pub struct MapReadState<'a> {
    pub header: &'a ContentHeader,
    pub time: f32,
    pub delta: f32,
    pub read_buildings: &'a mut Vec<crate::world::building_ref::BuildingRef>,
}

/// MapEditor.beginEdit and MapIO.loadMap borrow the same selection. SaveIO
/// resolves the runtime state's map independently from its saved mapname.
#[derive(Clone, Copy)]
pub struct EditorMap<'a> {
    pub selected: &'a Map,
    pub steam: bool,
}

/// The WorldContext belongs to one SaveIO.load call, including its backup attempt.
#[derive(Clone, Copy)]
pub(super) struct WorldContext {
    pub sector: Option<crate::type_::SectorId>,
    pub is_map: bool,
    pub finish_load: bool,
    pub tile_kind: TileKind,
}

impl WorldContext {
    fn create(self, world: &mut World, index: usize, floor: ContentId, overlay: ContentId) {
        match self.tile_kind {
            TileKind::Normal | TileKind::Cached => world.create_map_tile(index, floor, overlay),
            TileKind::Editor => {
                let tile = Tile::with_editor_blocks(
                    index as i32 % world.width(),
                    index as i32 / world.width(),
                    world.block_ref(floor),
                    world.block_ref(overlay),
                    world.block_ref(crate::content::Blocks::AIR),
                );
                world.tiles.seti(index, tile);
            }
        }
    }
}

/// MapIO.loadMap(map, MapEditor.Context) -> SaveIO.load(Fi, WorldContext).
/// This context has isMap() == false and no sector. There is no SaveSlot.getMeta.
pub fn read_editor_map<H: super::save_runtime::SaveRuntimeHooks>(
    source: EditorMap<'_>,
    runtime: &mut super::save_runtime::SaveRuntime<'_, H>,
) -> io::Result<()> {
    runtime.load_file(
        &source.selected.file,
        WorldContext {
            sector: None,
            is_map: false,
            finish_load: true,
            tile_kind: TileKind::Editor,
        },
    )
}

/// SaveVersion.readMap streams each run into the live grid. A subsequent
/// malformed record still leaves the preceding created/readAll calls observable.
pub(super) fn read_world_tiles<R: Read>(
    input: &mut Reads<R>,
    world: &mut World,
    registry: &ContentRegistry,
    version: i32,
    context: WorldContext,
    state: MapReadState<'_>,
    mut filter_map: Option<&mut Map>,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<()> {
    use super::save_file_reader::{skip_chunk, skip_legacy_short_chunk};

    let header = state.header;
    let count = world.tiles.array.len();
    let mut index = 0;
    while index < count {
        let floor = resolve_floor(header, registry, input.read_i16()?);
        let overlay = resolve_block(header, registry, input.read_i16()?);
        let end = index + 1 + usize::from(input.read_u8()?);
        if end > count {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "floor run exceeds world size",
            ));
        }
        if let Some(map) = filter_map.as_mut() {
            if overlay == crate::content::Blocks::SPAWN {
                map.spawns += (end - index) as i32;
            }
        }
        for cell in index..end {
            context.create(world, cell, floor, overlay);
        }
        index = end;
    }

    index = 0;
    while index < count {
        let block = world.block_ref(resolve_block(header, registry, input.read_i16()?));
        let tile = world.tiles.geti(index).object_ref();
        let legacy = version <= 3;
        let flags = if legacy {
            u8::from(world.resolve_block(&block).has_building())
        } else {
            input.read_u8()?
        };
        let has_building = flags & 1 != 0;
        let old_data = version <= 9 && flags & 2 != 0;
        let data = if flags & 4 != 0 {
            Some((
                input.read_i8()?,
                input.read_i8()?,
                input.read_i8()?,
                input.read_i32()?,
            ))
        } else {
            None
        };
        let center = legacy || !has_building || input.read_bool()?;
        if center {
            place_run_head(
                world,
                &tile,
                &block,
                legacy,
                Some(&mut *state.read_buildings),
                combat,
                access,
                frame,
            )?;
        }
        // setBlock may reset data. Proxies also have their own tile data.
        if let Some((data, floor, overlay, extra)) = data {
            let live = world.resolve_tile_mut(&tile);
            live.data = data;
            live.floor_data = floor;
            live.overlay_data = overlay;
            live.extra_data = extra;
        }
        if has_building {
            if center {
                if world.resolve_block(&block).has_building() {
                    // SaveFileReader reads the chunk length but lets the
                    // building consume its fields from the running stream.
                    if version <= 9 {
                        input.read_u16()?;
                    } else {
                        input.read_i32()?;
                    }
                    let revision = input.read_i8()?;
                    let id = world.resolve_tile(&tile).build_id().ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "missing tile building after placement",
                        )
                    })?;
                    let mut entities = MapEntityContext {
                        units: &mut *access.world,
                        combat: &mut *combat,
                        lifecycle: &mut *frame,
                        header,
                        time: state.time,
                        delta: state.delta,
                        read_buildings: None,
                    };
                    super::building_save::read_building_all(
                        input,
                        world,
                        registry,
                        header,
                        id,
                        revision,
                        legacy,
                        &mut entities,
                    )?;
                    if let Some(map) = filter_map.as_mut() {
                        if world.resolve_block(&block).flags.contains(&BlockFlag::Core) {
                            map.teams.insert(i32::from(world.buildings[&id].team));
                        }
                    }
                } else if version <= 9 {
                    skip_legacy_short_chunk(input)?;
                } else {
                    skip_chunk(input)?;
                }
            }
        } else if old_data {
            world.set_block_on_tile(&tile, block, 0, 0, combat, access, frame, None)?;
            world.resolve_tile_mut(&tile).data = input.read_i8()?;
        } else if data.is_none() {
            let end = index + 1 + usize::from(input.read_u8()?);
            if end > count {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "block run exceeds world size",
                ));
            }
            if !legacy || block != world.block_ref(0) {
                for next in index + 1..end {
                    let target = world.tiles.geti(next).object_ref();
                    world.set_block_on_tile(
                        &target,
                        block.clone(),
                        0,
                        0,
                        combat,
                        access,
                        frame,
                        None,
                    )?;
                }
            }
            index = end;
            continue;
        }
        index += 1;
    }
    Ok(())
}

fn place_run_head(
    world: &mut World,
    tile: &crate::world::TileRef,
    block: &crate::ctype::ContentRef,
    legacy: bool,
    read_buildings: Option<&mut Vec<crate::world::BuildingRef>>,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<()> {
    // LegacySaveVersion leaves an existing multiblock proxy in place.
    let occupied = legacy
        && world.resolve_tile(tile).build_id().is_some_and(|id| {
            let building = &world.buildings[&id];
            building.tile_ref() != tile
                && (*block == world.block_ref(0) || building.block == *block)
        });
    if !occupied {
        world.set_block_on_tile(tile, block.clone(), 0, 0, combat, access, frame, None)?;
        // created() may have replaced the original tile's building.
        if let Some(id) = world.resolve_tile(tile).build_id() {
            let building = world.buildings.get_mut(&id).unwrap();
            if let Some(all) = read_buildings {
                all.push(building.object_ref());
            }
            building.enabled = true;
        }
    }
    Ok(())
}

fn require_unpatched(document: &save_io::SaveDocument) -> io::Result<()> {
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
        if document.version == 12 && input.read_i32()? != 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "map contains image assets; use the asset-aware map loader",
            ));
        }
    }
    Ok(())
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
    let map = info(file, document, &header, &stored, world, registry)?;
    if entities.is_none() {
        frame.state.rules = crate::game::RulesRef::new(
            super::json_io::read::<crate::game::Rules>(
                map.tags.get("rules").map_or("{}", String::as_str),
                registry,
                &crate::io::json_io::JsonReadContext {
                    building: &|position| world.current_build_ref(position),
                    marker_textures: frame.services.marker_textures,
                    unit_internal: &|reference| access.world.resolve_unit_type(reference).internal,
                },
            )
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
        );
        access.world.rules = frame.state.rules.clone();
        world.processors.rules = frame.state.rules.clone();
    }
    if !patches_applied {
        require_unpatched(document)?;
    }
    let selected = &map;
    let mut filter = before_end.map(|callback| move |world: &mut World| callback(selected, world));
    install_stored_map(
        world,
        registry,
        &header,
        &stored,
        document.version,
        filter
            .as_mut()
            .map(|f| f as &mut dyn FnMut(&mut World) -> io::Result<()>),
        finish_load,
        entities,
        combat,
        access,
        frame,
    )?;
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
        for (index, tile) in stored.tiles.iter().enumerate() {
            world.create_map_tile(
                index,
                resolve_floor(header, registry, tile.floor),
                resolve_block(header, registry, tile.overlay),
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
                place_run_head(
                    world,
                    &original_tile,
                    &block,
                    version <= 3,
                    entities.as_mut().map(|state| &mut *state.read_buildings),
                    combat,
                    access,
                    frame,
                )?;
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
                let mut entity_context = MapEntityContext {
                    units: &mut *access.world,
                    combat: &mut *combat,
                    lifecycle: &mut *frame,
                    header,
                    time: entities.as_ref().map_or(world.time, |context| context.time),
                    delta: entities.as_ref().map_or(1.0, |context| context.delta),
                    read_buildings: None,
                };
                read_stored_building(world, registry, id, saved, version, &mut entity_context)?;
            }
            if let Some(data) = tile.legacy_data {
                // ShortChunkSaveVersion performs this second placement after the
                // seven-byte assignment, without registering its new building.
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
                world.resolve_tile_mut(&original_tile).data = data;
            }
            // Run tails only place blocks: no enabled assignment or allBuildings entry.
            // LegacySaveVersion skips air tails, but still processes the run head.
            let end = index + tile.block_run as usize + 1;
            if version > 3 || block != world.block_ref(0) {
                for next in index + 1..end {
                    let target = world.tiles.geti(next).object_ref();
                    world.set_block_on_tile(
                        &target,
                        block.clone(),
                        0,
                        0,
                        combat,
                        access,
                        frame,
                        None,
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

fn read_stored_building(
    world: &mut World,
    registry: &ContentRegistry,
    id: crate::EntityId,
    saved: &save_version::StoredBuilding,
    version: i32,
    entities: &mut MapEntityContext<'_>,
) -> io::Result<()> {
    let mut input = Reads::new(saved.data.as_slice());
    super::building_save::read_building_all(
        &mut input,
        world,
        registry,
        entities.header,
        id,
        saved.revision,
        version <= 3,
        entities,
    )?;
    if input.position() as usize != saved.data.len() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!(
                "block '{}' revision {} has {} unread state bytes",
                world.resolve_block(&world.buildings[&id].block).name,
                saved.revision,
                saved.data.len() - input.position() as usize
            ),
        ));
    }
    Ok(())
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
            header
                .map_id(registry, ContentType::Item, id)
                .map(|id| registry.item_reference(id))
        })?;
    }
    if let Some(power) = &mut building.power {
        power.read(input, true)?;
    }
    if let Some(liquids) = &mut building.liquids {
        liquids.read_mapped(input, true, |id| {
            header
                .map_id(registry, ContentType::Liquid, id)
                .map(|id| registry.liquid_reference(id))
        })?;
    }
    input.read_u8()?;
    Ok(())
}
