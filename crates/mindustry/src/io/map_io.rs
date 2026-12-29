// Source: core/src/mindustry/io/MapIO.java
// Source: core/src/mindustry/io/SaveVersion.java (readMap)
// Source: core/src/mindustry/io/versions/LegacySaveVersion.java
// Source: core/src/mindustry/io/versions/ShortChunkSaveVersion.java
// Source: core/src/mindustry/editor/MapEditor.java (Context.create)
// Source: core/src/mindustry/mod/DataPatcher.java (warn)
use super::{
    data::Reads,
    save_io,
    save_version::{self, BlockRead, ContentHeader, MapContext, MapInput},
};
use crate::{
    ContentId,
    arc::util::strings::parse_int,
    content::{Blocks, ContentRegistry},
    core::{
        Logic, World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    ctype::{ContentRef, ContentType},
    entities::{CombatWorld, UnitCombatAccess},
    graphics::{
        minimap_renderer::{block_minimap_color, environment_minimap_color, map_color_for},
        unit_icons::RgbaImage,
    },
    maps::Map,
    world::{
        Building, CachedTile, Tile, TileKind, TileRef,
        blocks::{
            distribution::runtime::LogisticsBlock, logic::SwitchBlock, power::placement_callbacks,
        },
        modules::BlockModule,
    },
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
    let width = parse_int(tags.get("width").map_or("", String::as_str), 0);
    let height = parse_int(tags.get("height").map_or("", String::as_str), 0);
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

/// Read exact spawn and core-team information, without installing a grid
/// or running DataPatchLoadEvent in the active game.
pub fn read_map_info(file: &Path, world: &mut World, registry: &ContentRegistry) -> io::Result<Map> {
    let mut input = save_io::get_stream(file)?;
    save_io::read_preview(&mut input, |input, version, tags, mut header, width, height| {
        let build = parse_int(tags.get("build").map_or("", String::as_str), 0);
        let mut map = Map::new(
            file.to_owned(),
            width,
            height,
            tags.into_iter().collect(),
            true,
            version,
            build,
        );
        header.install_mapper(registry);
        MapInput { version, header: &header, registry }
            .read_tiles(input, width, height, &mut PreviewContext::begin(world, &mut map, None))?;
        Ok(map)
    })
}

/// MapIO.generatePreview(Map) uses a single CachedTile, separate wall and
/// floor pixmaps and a preview-only content mapper; no map is reinstalled.
pub fn generate_preview(
    map: &mut Map,
    world: &mut World,
    registry: &ContentRegistry,
) -> io::Result<RgbaImage> {
    map.spawns = 0;
    map.teams.clear();
    let mut input = save_io::get_stream(&map.file)?;
    save_io::read_preview(&mut input, |input, version, _, mut header, width, height| {
        header.install_mapper(registry);
        let mut pixels = PreviewPixels::new(map.width, map.height);
        MapInput { version, header: &header, registry }.read_tiles(
            input,
            width,
            height,
            &mut PreviewContext::begin(world, map, Some(&mut pixels)),
        )?;
        pixels.floors.draw(&pixels.walls, 0, 0, true);
        Ok(pixels.floors)
    })
}

struct PreviewPixels {
    floors: RgbaImage,
    walls: RgbaImage,
    floor_ids: Vec<ContentId>,
    overlays: Vec<bool>,
}

impl PreviewPixels {
    fn new(width: i32, height: i32) -> Self {
        let size = (width * height) as usize;
        Self {
            floors: RgbaImage::new(width as u32, height as u32),
            walls: RgbaImage::new(width as u32, height as u32),
            floor_ids: vec![Blocks::AIR; size],
            overlays: vec![false; size],
        }
    }
}

struct PreviewContext<'a> {
    world: &'a mut World,
    map: &'a mut Map,
    pixels: Option<&'a mut PreviewPixels>,
    cached: CachedTile,
}

impl<'a> PreviewContext<'a> {
    /// MapIO's context always reports isGenerating() == false. Its begin/end
    /// toggle only the live flag, not the WorldLoad event or active grid.
    fn begin(world: &'a mut World, map: &'a mut Map, pixels: Option<&'a mut PreviewPixels>) -> Self {
        let cached = CachedTile::new(world.block_ref(Blocks::AIR));
        world.set_generating(true);
        Self {
            world,
            map,
            pixels,
            cached,
        }
    }
}

impl Drop for PreviewContext<'_> {
    fn drop(&mut self) {
        // SaveVersion.readMap calls context.end() from finally.
        self.world.set_generating(false);
    }
}

impl MapContext for PreviewContext<'_> {
    fn world(&self) -> &World {
        self.world
    }

    fn create(
        &mut self,
        x: i32,
        y: i32,
        floor: ContentId,
        overlay: ContentId,
        has_overlay: bool,
    ) -> io::Result<()> {
        if overlay == Blocks::SPAWN {
            self.map.spawns += 1;
        }
        if let Some(pixels) = self.pixels.as_mut() {
            let index = (x + y * self.map.width) as usize;
            *pixels.floor_ids.get_mut(index).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "floor outside preview dimensions")
            })? = floor;
            pixels.overlays[index] = has_overlay;
            let color = map_color_for(
                self.world,
                &self.world.block_ref(Blocks::AIR),
                &self.world.block_ref(floor),
                &self.world.block_ref(overlay),
                crate::game::team::DERELICT,
            );
            preview_set(&mut pixels.floors, x, self.map.height - 1 - y, color);
        }
        Ok(())
    }

    fn tile(&mut self, index: usize) -> TileRef {
        self.cached.set_coordinates(index as i32 % self.map.width, index as i32 / self.map.width);
        self.cached.object_ref()
    }
    fn tile_mut(&mut self, _: &TileRef) -> &mut Tile {
        self.cached.as_tile_mut()
    }
    fn set_block(
        &mut self,
        tile: &TileRef,
        block: &ContentRef,
        _: BlockRead,
    ) -> io::Result<()> {
        let definition = self.world.blocks.resolve(block);
        let body = self.cached.set_preview_block(
            definition,
            (self.world.item_count, self.world.liquid_count),
        );
        body.logistics = self.world.logistics
            .create_payload_state(definition, self.world.item_count, &mut self.world.rng)
            .map(Box::new);
        body.production = self.world.production
            .create_payload_state(block, body.build.tile)
            .map(Box::new);
        body.cargo = self.world.cargo.create_state(block);
        if let Some(logic) = self.world.processors.definitions.get(&block.object_id()) {
            body.logic = Some(Box::new(logic.borrow().new_saved_state(
                body.build.object_ref(),
                definition.privileged,
                &self.world.processors.globals,
            )));
        }
        // PowerNode and Separator run created() even when shouldAdd is false.
        placement_callbacks::created(self.world, block);
        if let Some(state) = &mut body.production {
            state.state.created(body.build.tile);
        }
        if let Some(pixels) = self.pixels.as_mut() {
            let air = self.world.block_ref(Blocks::AIR);
            let color = map_color_for(self.world, block, &air, &air, self.cached.team());
            if color != 255 {
                let x = tile.x();
                let y = self.map.height - 1 - tile.y();
                preview_set(&mut pixels.walls, x, y, color);
                preview_set(
                    &mut pixels.floors,
                    x,
                    y + 1,
                    crate::arc::graphics::Color::new(0.0, 0.0, 0.0, 0.5).rgba(),
                );
            }
        }
        Ok(())
    }

    fn on_read_tile_data(&mut self) -> io::Result<()> {
        let Some(pixels) = self.pixels.as_mut() else {
            return Ok(());
        };
        let tile = &self.cached;
        let x = tile.x as i32;
        let y = self.map.height - 1 - tile.y as i32;
        let block = self.world.resolve_block(&tile.block);
        if !block.synthetic() && tile.block.id() != Blocks::AIR {
            if let Some(color) = environment_minimap_color(self.world, tile, &tile.block)
                && color != 0
            {
                preview_set(&mut pixels.walls, x, y, color);
            }
        } else {
            // MapIO indexes floor IDs by map.width and overlays by Tile.array().
            let overlay = pixels.overlays.get(tile.array(self.world.width())).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "overlay outside preview dimensions")
            })?;
            if !*overlay && tile.block.id() == Blocks::AIR {
                let floor = self.world.block_ref(pixels.floor_ids[tile.array(self.map.width)]);
                if let Some(color) = environment_minimap_color(self.world, tile, &floor)
                    && color != 0
                {
                    preview_set(&mut pixels.floors, x, y, color);
                }
            }
        }
        Ok(())
    }

    fn read_building<R: Read>(
        &mut self,
        _: &TileRef,
        input: &mut Reads<R>,
        map: &MapInput<'_>,
        length: i32,
        revision: i8,
    ) -> io::Result<()> {
        let body = self.cached.body_mut().unwrap();
        let build = &mut body.build;
        let block = self.world.resolve_block(&build.block);
        let counts = (self.world.item_count, self.world.liquid_count);
        let start = input.position();
        if map.version <= 3 {
            read_legacy_base(build, input, map.header, map.registry)?;
        } else {
            build.read_base_mapped(
                input,
                block,
                &self.world.tiles,
                counts,
                |id| map.header.map_id(map.registry, ContentType::Item, id),
                |id| map.header.map_id(map.registry, ContentType::Liquid, id),
            )?;
        }
        if let Some(legacy) = &block.legacy {
            return legacy.read_saved(input, revision as u8);
        }
        if let Some(state) = &mut body.logistics {
            state.read_saved(input, revision as u8)?;
            state.remap_item_ids(|id| map.header.map_id(map.registry, ContentType::Item, id));
            state.remap_liquid_ids(|id| map.header.map_id(map.registry, ContentType::Liquid, id));
            state.after_saved_read(build);
            return Ok(());
        }
        if let Some(state) = &mut body.production {
            return self.world.production.read_payload_state(&build.block, state, input, revision);
        }
        if let Some(state) = &body.cargo {
            return state.borrow_mut().read(input, &mut |id| {
                map.header.map_id(map.registry, ContentType::Item, id)
            });
        }
        if block.subclass.as_deref() == Some("SwitchBlock") {
            return SwitchBlock::read_saved(build, input, revision as u8);
        }
        if let Some(state) = &mut body.logic {
            let definition = self.world.processors.definitions[&build.block.object_id()].borrow();
            if state.read_without_objects(&definition, input, revision as u8)? {
                return Ok(());
            }
        }
        // Object, unit-frame and payload readers are not yet available here.
        let consumed = input.position() - start + 1;
        let remaining = i64::from(length) - consumed as i64;
        super::save_file_reader::skip(input, remaining.try_into().map_err(io::Error::other)?)
    }

    fn on_read_building(&mut self) {
        // Called even when a removed provider's entire chunk was skipped.
        let Some(build) = self.cached.building() else {
            return;
        };
        if let Some(pixels) = self.pixels.as_mut() {
            let block = self.world.resolve_block(&self.cached.block);
            let color = crate::game::Team::get(i32::from(build.team)).color.rgba();
            let offset = -(block.size - 1) / 2;
            let x = self.cached.x as i32;
            let y = self.map.height - 1 - self.cached.y as i32;
            for dx in 0..block.size {
                for dy in 0..block.size {
                    preview_set(&mut pixels.walls, x + dx + offset, y - dy - offset, color);
                }
            }
        }
        if matches!(
            self.world.logistics.definition(&build.block).as_deref(),
            Some(LogisticsBlock::Core(_))
        ) {
            self.map.teams.insert(i32::from(build.team));
        }
    }
}

/// MapIO.generatePreview(Tiles): the live editor grid, without minimap fog,
/// darkness or entity overlays. Tile and Building definitions remain original.
pub fn generate_preview_tiles(
    world: &World,
    units: &crate::entities::unit_world::UnitWorld,
) -> RgbaImage {
    let mut image = RgbaImage::new(world.width() as u32, world.height() as u32);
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
pub fn write_image(world: &World) -> RgbaImage {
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

/// Pixmap.set clips at image edges.
fn preview_set(image: &mut RgbaImage, x: i32, y: i32, rgba: u32) {
    if x >= 0 && y >= 0 && x < image.width as i32 && y < image.height as i32 {
        image.set_raw(x as u32, y as u32, rgba.to_be_bytes());
    }
}

pub(super) fn apply_loaded_patches(
    assets: Vec<crate::modding::data::Asset>,
    mut patch_context: crate::modding::data_patcher::PatchContext<'_>,
    state: &mut crate::modding::data_manager::DataManager,
    cache: &mut crate::modding::data_asset_cache::DataAssetCache,
    mut runtime: Option<&mut dyn crate::modding::data_manager::DataAssetRuntime>,
) -> io::Result<()> {
    let report = match runtime.as_mut() {
        Some(backend) => state.load(assets, &mut patch_context, cache, Some(&mut **backend)),
        None => state.load(assets, &mut patch_context, cache, None),
    }
    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    for warning in &report.warnings {
        crate::arc::util::log::warn!("[ContentPatcher] {warning}");
    }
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

/// SaveReadState holds the exact building objects created by the map pass.
/// After a successful begin(), the caller runs the matching context.end()
/// even if reading a floor, block or building subsequently fails.
#[derive(Default)]
pub(super) struct MapReadState {
    pub opened_load: bool,
    pub read_buildings: Vec<crate::world::BuildingRef>,
}

impl MapReadState {
    pub fn read<R: Read>(
        &mut self,
        input: &mut Reads<R>,
        version: i32,
        header: &ContentHeader,
        kind: TileKind,
        logic: &mut Logic,
        registry: &ContentRegistry,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        let (width, height) = save_version::read_map_dimensions(input)?;
        if !logic.world.is_generating() {
            begin_world_map(logic, services)?;
            self.opened_load = true;
        }
        let time = logic.time.time;
        logic.with_weather_frame(services, |world, units, combat, weather, frame| {
            world.resize(width, height);
            let mut context = LiveContext {
                world,
                access: UnitCombatAccess::new(units),
                combat,
                weathers: &weather.definitions,
                frame,
                kind,
                time,
                state: self,
            };
            MapInput { version, header, registry }
                .read_tiles(input, width, height, &mut context)
        })
    }
}

struct LiveContext<'a, 'frame, 'services> {
    world: &'a mut World,
    access: UnitCombatAccess<'a>,
    combat: &'a mut CombatWorld,
    weathers: &'a [crate::type_::Weather],
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    kind: TileKind,
    time: f32,
    state: &'a mut MapReadState,
}

impl MapContext for LiveContext<'_, '_, '_> {
    fn world(&self) -> &World {
        self.world
    }

    fn create(
        &mut self,
        x: i32,
        y: i32,
        floor: ContentId,
        overlay: ContentId,
        _has_overlay: bool,
    ) -> io::Result<()> {
        let index = (x + y * self.world.width()) as usize;
        self.world.create_map_tile(index, floor, overlay);
        self.world.tiles.geti_mut(index).kind = self.kind;
        Ok(())
    }

    fn tile(&mut self, index: usize) -> TileRef {
        self.world.tiles.geti(index).object_ref()
    }
    fn tile_mut(&mut self, tile: &TileRef) -> &mut Tile {
        self.world.resolve_tile_mut(tile)
    }
    fn set_block(
        &mut self,
        tile: &TileRef,
        block: &ContentRef,
        mode: BlockRead,
    ) -> io::Result<()> {
        if mode == BlockRead::LegacyCenter && self.world.tile_build_ref(tile).is_some_and(|reference| {
            let build = self.world.resolve_building_ref(self.access.world, &reference, None);
            build.tile_ref_opt() != Some(tile) && (&build.block == block || block.id() == Blocks::AIR)
        }) {
            return Ok(());
        }
        self.world.set_block(
            tile.x(), tile.y(), block.id(), 0, 0,
            self.combat, &mut self.access, self.frame,
        )?;
        // created() can synchronously replace this tile's building.
        if mode != BlockRead::SetOnly {
            if let Some(reference) = self.world.tile_build_ref(tile) {
                self.world.resolve_building_ref_mut(self.access.world, &reference, None).enabled = true;
                self.state.read_buildings.push(reference);
            }
        }
        Ok(())
    }

    fn read_building<R: Read>(
        &mut self,
        tile: &TileRef,
        input: &mut Reads<R>,
        map: &MapInput<'_>,
        _length: i32,
        revision: i8,
    ) -> io::Result<()> {
        let id = self.world.resolve_tile(tile).build_id().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "missing building")
        })?;
        let mut reader = super::entity_save::EntityReader {
            world: self.world,
            units: self.access.world,
            weathers: self.weathers,
            frame: self.frame,
            registry: map.registry,
            header: map.header,
            time: self.time,
        };
        super::building_save::read_building_all(input, &mut reader, id, revision, map.version <= 3)?;
        self.world.update_conveyor_after_read(id, self.combat, &mut self.access, self.frame)
    }
}

/// World.beginMapLoad listeners see the old grid with generating already set.
pub(super) fn begin_world_map(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    logic.with_frame(services, |world, units, _, frame| {
        world.begin_map_load();
        frame.fire_event(
            world,
            &mut UnitCombatAccess::new(units),
            &mut crate::game::event_type::WorldLoadBeginEvent,
            None,
            None,
        )
    })?;
    logic.flush_script_events(services)
}

pub(super) fn end_world_map(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    logic.with_frame(services, |world, units, _, frame| {
        world.fire_map_load_end(&mut UnitCombatAccess::new(units), frame)
    })?;
    // End is a separate synchronous event, before even the first legacy
    // removal or proximity update, and before darkness and WorldLoad.
    logic.flush_script_events(services)?;
    logic.with_frame(services, |world, units, combat, frame| {
        world.finish_map_load(combat, &mut UnitCombatAccess::new(units), frame)
    })?;
    logic.on_world_load();
    logic.dispatch_world_load(services)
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
    use super::{Reads, save_version::read_content_header};
    use crate::io::save_file_reader::read_region;

    #[test]
    fn content_region_must_be_consumed_exactly() {
        let mut exact = Reads::new([0, 0, 0, 1, 0].as_slice());
        let mut extra = Reads::new([0, 0, 0, 2, 0, 0].as_slice());
        assert!(read_region("content", &mut exact, read_content_header).is_ok());
        assert!(read_region("content", &mut extra, read_content_header).is_err());
    }
}
