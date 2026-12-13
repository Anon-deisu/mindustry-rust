// Source: core/src/mindustry/io/SaveIO.java and SaveVersion.java (current version 13).
// Runtime regions are generated from canonical state. No prior save document is retained.
use super::{
    SaveMeta, SaveOptions,
    data::{Reads, Writes},
    entity_save::EntityWriter,
    map_io::{self, MapPatchContext, MapReadState, WorldContext},
    save_file_reader,
    save_io::{self, SaveDocument, SaveRegion},
    save_runtime_meta::{
        self, MetaReadClient, MetaReadContext, MetaWriteContext, MetaWriteControl, MetaWriteHooks,
    },
    save_version::{self, ContentHeader},
};
use crate::{
    EntityId,
    arc::math::Vec2,
    content::ContentRegistry,
    core::{
        Logic,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    ctype::{ContentRef, ContentType},
    entities::UnitCombatAccess,
    game::{MapMarkers, Rules, Waves, saves::SaveBackend},
    graphics::draw::RegionSource,
    maps::Map,
    modding::{
        data::AssetSeq, data_asset_cache::DataAssetCache, data_manager::DataAssetRuntime,
        data_patcher::PatchContext,
    },
    type_::SectorId,
};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub struct SaveClient<'a> {
    pub player_id: EntityId,
    pub camera_position: &'a mut Vec2,
    pub input: &'a mut crate::input::InputHandler,
}
#[derive(Clone)]
pub struct SaveClientState {
    pub player_id: EntityId,
    pub controlled_type: Option<ContentRef>,
}
pub struct MapRuntimeResources<'a> {
    pub marker_textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'a>,
    pub marker_graphics: Option<&'a mut dyn crate::graphics::objective_marker_renderer::MarkerGraphics>,
    pub logic_text: crate::logic::message_runtime::LogicText<'a>,
    pub graphics: Option<(
        &'a dyn RegionSource,
        &'a mut dyn crate::graphics::minimap_renderer::MinimapMutation,
        crate::ui::announcements::AnnouncementText<'a>,
    )>,
}
impl MapRuntimeResources<'_> {
    pub fn reborrow(&mut self) -> MapRuntimeResources<'_> {
        MapRuntimeResources {
            marker_textures: self.marker_textures,
            marker_graphics: match &mut self.marker_graphics {
                Some(graphics) => Some(&mut **graphics), None => None,
            },
            logic_text: self.logic_text,
            graphics: self.graphics.as_mut().map(|(regions, minimap, text)| (*regions, &mut **minimap as &mut dyn crate::graphics::minimap_renderer::MinimapMutation, *text)),
        }
    }
}

/// Both source application owners always have Core text; only the native one
/// owns the renderer/asset backend. No copied bundle or icon registry is held.
pub enum MapRuntimeAssets<'a> {
    Native(&'a mut dyn DataAssetRuntime),
    Headless(crate::logic::message_runtime::LogicText<'a>),
}
impl MapRuntimeAssets<'_> {
    pub fn as_native(&mut self) -> Option<&mut dyn DataAssetRuntime> {
        match self {
            Self::Native(runtime) => Some(&mut **runtime),
            Self::Headless(_) => None,
        }
    }
    pub fn reborrow(&mut self) -> MapRuntimeAssets<'_> {
        match self {
            Self::Native(runtime) => MapRuntimeAssets::Native(&mut **runtime),
            Self::Headless(text) => MapRuntimeAssets::Headless(*text),
        }
    }
    pub fn with_map_resources(
        &mut self,
        callback: &mut dyn FnMut(MapRuntimeResources<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        match self {
            Self::Native(runtime) => runtime.with_map_resources(callback),
            Self::Headless(text) => callback(MapRuntimeResources {
                logic_text: *text, graphics: None, marker_graphics: None,
                marker_textures: crate::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
            }),
        }
    }
}
pub type SaveMapFilter<'a, H> = dyn for<'resources> FnMut(
        &Map,
        &mut Logic,
        &ContentRegistry,
        &mut H,
        MapRuntimeResources<'resources>,
    ) -> io::Result<()>
    + 'a;
/// Application event/campaign listeners are required; the save backend does not emulate them.
pub trait SaveRuntimeHooks: MetaWriteHooks {
    fn with_patch_content(
        &mut self,
        action: &mut dyn for<'owners> FnMut(
            &'owners mut crate::content::Planets,
            &'owners mut crate::content::SectorPresets,
        ) -> io::Result<()>,
    ) -> io::Result<()>;
    fn block_post_init(&self, block: &mut crate::world::Block, items: &crate::type_::ItemStore);
    fn with_runtime_services(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        resources: MapRuntimeResources<'_>,
        action: &mut dyn FnMut(&mut Logic, &mut RuntimeServices<'_>) -> io::Result<()>,
    ) -> io::Result<()>;
    fn reset_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        client: Option<&mut SaveClient<'_>>,
    ) -> io::Result<()>;
    fn reset_completed(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        event: crate::game::StateChangeEvent,
    ) -> io::Result<()>;
    fn save_write_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        resources: MapRuntimeResources<'_>,
    ) -> io::Result<()>;
    fn world_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        client: Option<&mut SaveClient<'_>>,
        resources: MapRuntimeResources<'_>,
    ) -> io::Result<()>;
    fn save_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        is_map: bool,
        client: Option<SaveClientState>,
        resources: MapRuntimeResources<'_>,
    ) -> io::Result<()>;
    fn rules_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        from_save: bool,
        resources: MapRuntimeResources<'_>,
    ) -> io::Result<()>;
    fn apply_planet_rules(
        &mut self,
        sector: SectorId,
        rules: &mut Rules,
        registry: &ContentRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> io::Result<()>;
    fn random_uuid(&mut self) -> String;
}
/// SaveVersion.readDataPatches fires on the application's canonical bus while
/// the decoded sequence and every data asset remain shared, retainable objects.
pub(crate) fn fire_data_patch_load(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    assets: &AssetSeq,
) -> io::Result<()> {
    fire_load_event(
        logic, services, &mut crate::game::event_type::DataPatchLoadEvent::new(assets.clone()),
    )
}

fn fire_load_event<E: 'static>(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    event: &mut E,
) -> io::Result<()> {
    let mut frame = UnitFrameContext {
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
    };
    frame.fire_combat_event(
        &mut logic.world,
        &mut logic.units,
        &mut logic.combat,
        event,
        None,
        None,
        None,
    )
}

/// Shared live owners visible to a save writer, including a save nested inside
/// a synchronous event. This view never moves or clones the simulation bodies.
#[derive(Clone, Copy)]
pub struct SaveReadView<'a> {
    pub world: &'a crate::core::World,
    pub units: &'a crate::entities::UnitWorld,
    pub players: &'a crate::entities::PlayerWorld,
    pub weather: &'a crate::entities::WeatherWorld,
    pub state: &'a crate::game::GameState,
    pub fog: &'a crate::game::FogControl,
}
impl<'a> SaveReadView<'a> {
    pub fn from_logic(logic: &'a Logic) -> Self {
        Self {
            world: &logic.world, units: &logic.units, players: &logic.players,
            weather: &logic.weather, state: &logic.state, fog: &logic.fog,
        }
    }
}

/// SaveVersion metadata and team-plan writing mutate their original GameState;
/// all other save inputs remain read-only references to the canonical owners.
pub struct SaveDocumentView<'a> {
    pub world: &'a crate::core::World,
    pub units: &'a crate::entities::UnitWorld,
    pub players: &'a crate::entities::PlayerWorld,
    pub weather: &'a crate::entities::WeatherWorld,
    pub state: &'a mut crate::game::GameState,
    pub fog: &'a crate::game::FogControl,
}
impl SaveDocumentView<'_> {
    pub fn read_view(&self) -> SaveReadView<'_> {
        SaveReadView {
            world: self.world, units: self.units, players: self.players,
            weather: self.weather, state: &*self.state, fog: self.fog,
        }
    }
}

pub trait CustomChunk {
    fn should_write(&self, logic: &SaveReadView<'_>) -> bool;
    /// SaveFileReader.CustomChunk.writeNet defaults to true in the original API.
    fn write_net(&self) -> bool {
        true
    }
    fn write(&mut self, output: &mut dyn Write, logic: &SaveReadView<'_>) -> io::Result<()>;
    fn read(&mut self, input: &mut dyn Read, logic: &mut Logic) -> io::Result<()>;
}

fn data_patch_block_post_init(
    block: &mut crate::world::Block,
    items: &crate::type_::ItemStore,
    planets: &mut crate::content::Planets,
) {
    block.post_init(items, &planets.all, crate::content::Planets::SUN);
}
pub struct CustomChunks {
    entries: Vec<(String, Box<dyn CustomChunk>)>,
}
impl Default for CustomChunks {
    fn default() -> Self {
        Self {
            entries: vec![("static-fog-data".into(), Box::new(StaticFogChunk))],
        }
    }
}
impl CustomChunks {
    pub fn write<W: Write>(
        &mut self,
        output: &mut Writes<W>,
        logic: &Logic,
        network: bool,
    ) -> io::Result<()> {
        self.write_parts(output, &SaveReadView::from_logic(logic), network)
    }
    pub fn write_parts<W: Write>(
        &mut self,
        output: &mut Writes<W>,
        logic: &SaveReadView<'_>,
        network: bool,
    ) -> io::Result<()> {
        let mut chunks = Vec::new();
        for (name, chunk) in &mut self.entries {
            if chunk.should_write(logic) && (!network || chunk.write_net()) {
                let mut bytes = Vec::new();
                chunk.write(&mut bytes, logic)?;
                chunks.push((name.clone(), bytes));
            }
        }
        save_version::write_custom_chunks(output, &chunks)
    }
    pub fn read<R: Read>(&mut self, input: &mut Reads<R>, logic: &mut Logic) -> io::Result<()> {
        let count = input.read_i32()?;
        for _ in 0..count {
            let name = input.read_utf()?;
            if let Some((_, chunk)) = self.entries.iter_mut().find(|(key, _)| *key == name) {
                save_file_reader::read_chunk(input, |input, _| chunk.read(input, logic))?;
            } else {
                save_file_reader::skip_chunk(input)?;
            }
        }
        Ok(())
    }
    /// OrderedMap.put replaces an existing handler without moving its key.
    pub fn register(&mut self, name: String, chunk: Box<dyn CustomChunk>) {
        if let Some((_, previous)) = self.entries.iter_mut().find(|(key, _)| *key == name) {
            *previous = chunk;
        } else {
            self.entries.push((name, chunk));
        }
    }
}
struct StaticFogChunk;
impl CustomChunk for StaticFogChunk {
    fn should_write(&self, logic: &SaveReadView<'_>) -> bool {
        logic.fog.should_write(&logic.state.rules.borrow())
    }
    fn write(&mut self, output: &mut dyn Write, logic: &SaveReadView<'_>) -> io::Result<()> {
        logic.fog.write(output)
    }
    fn read(&mut self, input: &mut dyn Read, logic: &mut Logic) -> io::Result<()> {
        logic.fog.read(input)
    }
}

pub struct SaveRuntime<'a, H: SaveRuntimeHooks> {
    pub logic: &'a mut Logic,
    pub registry: &'a mut ContentRegistry,
    pub waves: &'a mut Waves,
    pub asset_runtime: MapRuntimeAssets<'a>,
    pub asset_cache: &'a mut DataAssetCache,
    pub maps: &'a [Map],
    pub custom_map_directory: &'a Path,
    pub client: Option<SaveClient<'a>>,
    pub hooks: &'a mut H,
    pub custom_chunks: &'a mut CustomChunks,
    pub entity_mapping: &'a BTreeMap<i16, String>,
    pub build: i32,
    pub mods: &'a [String],
    pub sector_preset_name: Option<&'a str>,
    pub context_sector: Option<SectorId>,
    pub is_map: bool,
    pub finish_map_load: bool,
}
/// Read-only client metadata used by the save writer; loading retains SaveClient.
pub struct SaveWriteClient<'a> {
    pub player_id: EntityId,
    pub controlled_type: Option<ContentRef>,
    pub control_groups: &'a [Option<Vec<i32>>],
}

/// The write path borrows content rather than requiring the mutable load registry.
/// Construct this after synchronous save-write and metadata hooks have completed.
pub struct SaveWriteContext<'a> {
    pub registry: &'a ContentRegistry,
    pub asset_cache: &'a mut DataAssetCache,
    pub custom_chunks: &'a mut CustomChunks,
    pub entity_mapping: &'a BTreeMap<i16, String>,
    pub now_ms: i64,
    pub playtime: i64,
    pub build: i32,
    pub mods: &'a [String],
    pub sector_preset_name: Option<&'a str>,
    pub client: Option<SaveWriteClient<'a>>,
}

/// Serializes the one live Logic after the original pre-write hooks.
pub fn build_save_document(
    logic: &mut Logic,
    context: &mut SaveWriteContext<'_>,
    options: &SaveOptions,
) -> io::Result<SaveDocument> {
    build_save_document_parts(SaveDocumentView {
        world: &logic.world, units: &logic.units, players: &logic.players,
        weather: &logic.weather, state: &mut logic.state, fog: &logic.fog,
    }, context, options)
}

pub fn build_save_document_parts(
    view: SaveDocumentView<'_>,
    context: &mut SaveWriteContext<'_>,
    options: &SaveOptions,
) -> io::Result<SaveDocument> {
    let mut metadata = Vec::new();
    let meta_context = MetaWriteContext {
        now_ms: context.now_ms,
        playtime: context.playtime,
        build: context.build,
        width: view.world.width(),
        height: view.world.height(),
        headless: context.client.is_none(),
        sector_preset_name: context.sector_preset_name,
        mods: context.mods,
        player: context
            .client
            .as_ref()
            .map(|client| view.players.player(client.player_id)),
        control: context.client.as_ref().map(|client| MetaWriteControl {
            controlled_type: client.controlled_type.clone(),
            control_groups: client.control_groups,
        }),
        has_external_assets: view.state.data.borrow().has_external_assets(),
        extra_tags: options.extra_tags.as_ref(),
    };
    save_runtime_meta::write_metadata(
        &mut Writes::new(&mut metadata),
        &mut *view.state,
        context.registry,
        &view.world.blocks,
        &meta_context,
        &|reference| view.world.resolve_building_ref(view.units, reference, None).tile,
    )?;
    let mut patches = Vec::new();
    super::data_patches::write_data_patches(
        &mut Writes::new(&mut patches),
        &view.state.data.borrow().assets,
        options.embed_assets,
        context.asset_cache,
    )?;
    let header = content_header(context.registry);
    let mut content = Vec::new();
    save_version::write_content_header(&mut Writes::new(&mut content), &header)?;
    let mut map = Vec::new();
    {
        let writer = EntityWriter {
            world: view.world,
            units: view.units,
            registry: context.registry,

            fog: view.state.rules.borrow().fog,
        };
        save_version::write_map(
            &mut Writes::new(&mut map),
            &super::building_save::capture_map(&writer)?,
        )?;
    }
    let mut entities = Vec::new();
    super::world_entity_io::write_entities_parts(
        &mut entities,
        view.world, view.units, view.weather, &mut *view.state,
        context.registry,
        context.entity_mapping,
    )?;
    let mut markers = Vec::new();
    view
        .state
        .markers
        .write(&mut Writes::new(&mut markers), context.registry, &view.world.blocks,
            &|reference| view.world.resolve_building_ref(view.units, reference, None).pos())?;
    let mut custom = Vec::new();
    context.custom_chunks
        .write_parts(&mut Writes::new(&mut custom), &view.read_view(), false)?;
    Ok(SaveDocument {
        version: 13,
        regions: vec![
            SaveRegion {
                name: "meta",
                bytes: metadata,
            },
            SaveRegion {
                name: "patches",
                bytes: patches,
            },
            SaveRegion {
                name: "content",
                bytes: content,
            },
            SaveRegion {
                name: "map",
                bytes: map,
            },
            SaveRegion {
                name: "entities",
                bytes: entities,
            },
            SaveRegion {
                name: "markers",
                bytes: markers,
            },
            SaveRegion {
                name: "custom",
                bytes: custom,
            },
        ],
    })
}

/// SaveIO opens the destination before firing SaveWriteEvent in `document`.
pub fn write_file_with(
    file: &Path,
    document: impl FnOnce() -> io::Result<SaveDocument>,
) -> io::Result<()> {
    let mut output = save_io::open_output(file)?;
    let document = document()?;
    save_io::write_document(&mut output, &document)?;
    output.into_inner().finish()?;
    Ok(())
}

/// The original SaveIO backup transaction surrounds writing, not the metadata read.
/// Call get_meta only after this returns, as SaveSlot.save does.
pub fn save_file_with(
    file: &Path,
    write: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let exists = file.exists();
    let backup = save_io::backup_file_for(file);
    if exists {
        if backup.exists() {
            fs::remove_file(&backup)?;
        }
        fs::rename(file, &backup)?;
    }
    if let Err(error) = write() {
        if exists {
            if file.exists() {
                fs::remove_file(file)?;
            }
            fs::rename(&backup, file)?;
        }
        return Err(error);
    }
    Ok(())
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
/// SaveVersion executes each region before opening the next one. A document
/// supplied by a caller already has the framing split into separate slices.
trait SaveRegions {
    type Input: Read;

    fn region<T>(
        &mut self,
        name: &str,
        read: impl FnOnce(&mut Reads<Self::Input>) -> io::Result<T>,
    ) -> io::Result<T>;
}
impl<R: Read> SaveRegions for Reads<R> {
    type Input = R;

    fn region<T>(
        &mut self,
        name: &str,
        read: impl FnOnce(&mut Reads<R>) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut result = None;
        save_file_reader::read_region(name, self, |input| {
            result = Some(read(input)?);
            Ok(())
        })?;
        Ok(result.unwrap())
    }
}
impl<'a> SaveRegions for &'a SaveDocument {
    type Input = &'a [u8];

    fn region<T>(
        &mut self,
        name: &str,
        read: impl FnOnce(&mut Reads<Self::Input>) -> io::Result<T>,
    ) -> io::Result<T> {
        let bytes = SaveDocument::region(*self, name)
            .ok_or_else(|| invalid(format!("missing {name} region")))?;
        let mut input = Reads::new(bytes);
        let value = read(&mut input)?;
        let actual = input.position();
        let expected = bytes.len();
        if actual as usize != expected {
            return Err(invalid(format!(
                "Error reading region \"{name}\": read length mismatch. Expected: {expected}; Actual: {actual}"
            )));
        }
        Ok(value)
    }
}
pub fn content_header(registry: &ContentRegistry) -> ContentHeader {
    ContentHeader {
        mapped: None,
        entries: ContentType::ALL
            .into_iter()
            .filter(|kind| *kind != ContentType::Bullet && !registry.names(*kind).is_empty())
            .map(|kind| (kind, registry.names(kind).to_vec()))
            .collect(),
    }
}
impl<H: SaveRuntimeHooks> SaveRuntime<'_, H> {
    pub fn write_current_document(&mut self, options: &SaveOptions) -> io::Result<SaveDocument> {
        self.asset_runtime.with_map_resources(&mut |resources| {
                    self.hooks.save_write_event(
                        self.logic,
                        self.registry,
                        resources,
                    )
                })?;
        if self.logic.state.is_campaign() {
            self.hooks.prepare_campaign(self.logic, self.registry)?;
        }
        self.hooks.flush_tech_nodes(self.logic, self.registry)?;
        let mut context = SaveWriteContext {
            registry: self.registry,
            asset_cache: self.asset_cache,
            custom_chunks: self.custom_chunks,
            entity_mapping: self.entity_mapping,
            now_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64,
            playtime: self.hooks.save_playtime(),
            build: self.build,
            mods: self.mods,
            sector_preset_name: self.sector_preset_name,
            client: self.client.as_ref().map(|client| SaveWriteClient {
                player_id: client.player_id,
                controlled_type: client.input.controlled_type.clone(),
                control_groups: &client.input.control_groups,
            }),
        };
        build_save_document(self.logic, &mut context, options)
    }
    pub fn reset_game(&mut self) -> io::Result<()> {
        let runtime = self.asset_runtime.reborrow();
        reset_game_with_hooks(
            self.logic,
            self.registry,
            self.waves,
            runtime,
            self.hooks,
            self.client.as_mut(),
        )
    }
    /// WorldContext.end: dispatch WorldLoad listeners before entity/marker/custom reads.
    pub fn finish_world_load(&mut self) -> io::Result<()> {
        let mut finish = |resources: MapRuntimeResources<'_>| {
            let mut resources = resources;
            self.hooks.with_runtime_services(
                self.logic,
                self.registry,
                resources.reborrow(),
                &mut |logic, services| {
                    let mut access = UnitCombatAccess::new(&mut logic.units);
                    let mut frame = UnitFrameContext {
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
                    };
                    logic
                        .world
                        .end_map_load(&mut logic.combat, &mut access, &mut frame)
                },
            )?;
            self.logic.on_world_load();
            self.hooks
                .world_load_event(self.logic, self.registry, self.client.as_mut(), resources)
        };
        self.asset_runtime.with_map_resources(&mut |resources| {
                    finish(resources)
                })
    }
    fn dispatch_load_event<E: 'static>(&mut self, event: &mut E) -> io::Result<()> {
        self.asset_runtime.with_map_resources(&mut |resources| {
            self.hooks.with_runtime_services(
                self.logic, self.registry, resources,
                &mut |logic, services| fire_load_event(logic, services, event),
            )
        })
    }

    fn world_context(&self) -> WorldContext {
        WorldContext {
            sector: self.context_sector,
            is_map: self.is_map,
            finish_load: self.finish_map_load,
            tile_kind: crate::world::TileKind::Normal,
        }
    }

    fn load_stream(
        &mut self,
        file: &Path,
        input: Reads<impl Read>,
        context: WorldContext,
        filter: Option<&mut SaveMapFilter<'_, H>>,
    ) -> io::Result<()> {
        let result = (|| {
            self.reset_game()?;
            let mut input = Reads::new(io::BufReader::new(input.into_inner()));
            save_io::read_header(&mut input)?;
            let version = save_io::read_version(&mut input)?;
            self.read_regions(file, version, &mut input, context, filter)
        })();
        self.logic.world.set_generating(false);
        result
    }

    /// SaveIO.load(Fi, WorldContext). Opening the primary file precedes the
    /// SaveException boundary. A retry runs Logic.reset again with the same context.
    pub(super) fn load_file(&mut self, file: &Path, context: WorldContext) -> io::Result<()> {
        let input = save_io::get_stream(file)?;
        if let Err(error) = self.load_stream(file, input, context, None) {
            eprintln!("[SaveIO] {error}");
            let backup = save_io::backup_file_for(file);
            if !backup.exists() {
                return Err(error);
            }
            self.load_stream(&backup, save_io::get_stream(&backup)?, context, None)?;
        }
        Ok(())
    }

    fn load_primary_with_filter(
        &mut self,
        file: &Path,
        filter: Option<&mut SaveMapFilter<'_, H>>,
    ) -> io::Result<SaveMeta> {
        self.load_stream(file, save_io::get_stream(file)?, self.world_context(), filter)?;
        self.asset_runtime.with_marker_read(&mut |resources| save_io::get_meta(
            &mut save_io::get_stream(file)?,
            self.registry,
            Some(self.maps),
            &crate::io::json_io::JsonReadContext {
                building: &|position| self.logic.world.current_build_ref(position),
                marker_textures: resources.marker_textures,
                unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
            },
        ))
    }
    /// FileMapGenerator's FilterContext uses the complete SaveIO load lifecycle,
    /// including reset, backup retry, and the generating flag's finally block.
    pub fn load_with_filter(
        &mut self,
        file: &Path,
        filter: &mut SaveMapFilter<'_, H>,
    ) -> io::Result<SaveMeta> {
        match self.load_primary_with_filter(file, Some(&mut *filter)) {
            Ok(meta) => Ok(meta),
            Err(error) => {
                let backup = save_io::backup_file_for(file);
                if backup.exists() {
                    self.load_primary_with_filter(&backup, Some(filter))
                } else {
                    Err(error)
                }
            }
        }
    }
    pub fn install_current_document(
        &mut self,
        file: &Path,
        document: &SaveDocument,
    ) -> io::Result<()> {
        self.install_current_document_with_filter(file, document, None)
    }
    pub fn install_current_document_with_filter(
        &mut self,
        file: &Path,
        mut document: &SaveDocument,
        before_end: Option<&mut SaveMapFilter<'_, H>>,
    ) -> io::Result<()> {
        let version = document.version;
        save_io::region_names(version)?;
        self.read_regions(file, version, &mut document, self.world_context(), before_end)
    }

    fn read_regions(
        &mut self,
        file: &Path,
        version: i32,
        regions: &mut impl SaveRegions,
        context: WorldContext,
        before_end: Option<&mut SaveMapFilter<'_, H>>,
    ) -> io::Result<()> {
        let read_context = MetaReadContext {
            version,
            maps: self.maps,
            custom_map_directory: self.custom_map_directory,
            context_sector: context.sector,
        };
        let (tags, pending) = regions.region("meta", |input| {
            self.asset_runtime.with_marker_read(&mut |resources| {
                let client = self.client.as_mut().map(|client| MetaReadClient {
                    player: self.logic.players.player_mut(client.player_id),
                    camera_position: client.camera_position,
                    controlled_type: &mut client.input.controlled_type,
                    control_groups: &mut client.input.control_groups,
                    network_client: self.logic.network_client,
                });
                save_runtime_meta::read_metadata(
                    input,
                    &mut self.logic.state,
                    self.registry,
                    &read_context,
                    client,
                    self.waves,
                    |sector, rules, registry, read| self.hooks.apply_planet_rules(sector, rules, registry, read),
                    &mut self.logic.world,
                    &mut self.logic.units,
                    resources.marker_textures,
                )
            })
        })?;

        // Save11 resolves the mapper before its patch region. Earlier saves
        // fire the empty patch event inside readContentHeader itself.
        if version >= 12 {
            regions.region("patches", |input| self.read_patches(input, version, &pending, context))?;
        }
        let header = regions.region("content", |input| {
            let mut header = save_version::read_content_header(input)?;
            header.install_mapper(self.registry);
            if version < 11 {
                self.apply_assets(AssetSeq::new(Vec::new()))?;
            }
            Ok(header)
        })?;
        if version == 11 {
            regions.region("patches", |input| self.read_patches(input, version, &pending, context))?;
        }

        let mut read_buildings = Vec::new();
        regions.region("map", |input| {
            self.read_map_region(
                input, file, tags, version, context, before_end, &header, &mut read_buildings,
            )
        })?;
        regions.region("entities", |input| {
            self.read_entities(input, &header, version, &read_buildings)
        })?;
        self.logic.refresh_team_stats();
        if version >= 8 {
            regions.region("markers", |input| {
                self.asset_runtime.with_map_resources(&mut |resources| {
                    self.logic.state.markers = MapMarkers::read(
                        input, self.registry,
                        &|position| self.logic.world.current_build_ref(position),
                        resources.marker_textures,
                    )?;
                    Ok(())
                })
            })?;
        }
        if version >= 7 {
            regions.region("custom", |input| self.custom_chunks.read(input, self.logic))?;
        }
        drop(header);

        let client = self.client.as_ref().map(|client| SaveClientState {
            player_id: client.player_id,
            controlled_type: client.input.controlled_type.clone(),
        });
        self.asset_runtime.with_map_resources(&mut |resources| {
            self.hooks.save_load_event(
                self.logic, self.registry, context.is_map, client.clone(), resources,
            )
        })?;
        self.dispatch_load_event(&mut crate::game::event_type::SaveLoadEvent::new(context.is_map))?;
        if !context.is_map && !self.logic.state.is_campaign() {
            self.asset_runtime.with_map_resources(&mut |resources| {
                self.hooks.rules_load_event(self.logic, self.registry, true, resources)
            })?;
        }
        Ok(())
    }

    fn read_patches(
        &mut self,
        input: &mut Reads<impl Read>,
        version: i32,
        pending: &save_runtime_meta::PendingRules,
        context: WorldContext,
    ) -> io::Result<()> {
        if version == 13 && self.client.is_none() {
            if let Some(text) = pending.rule_string.as_deref() {
                // The headless planet hint precedes the requiredPlanets filter.
                if let Ok(value) = super::json_reader::parse(text) {
                    let name = value.get("planet")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("serpulo");
                    self.logic.state.rules.borrow_mut().planet = self.registry
                        .id(ContentType::Planet, name)
                        .unwrap_or(crate::content::Planets::SERPULO);
                }
            }
        }
        let assets = super::data_patches::read_data_patches(
            input, version, self.asset_cache, || self.hooks.random_uuid(),
        )?;
        self.apply_assets(assets)?;
        if version == 13 {
            self.asset_runtime.with_map_resources(&mut |resources| {
                pending.apply(
                    &mut self.logic.state,
                    self.registry,
                    self.waves,
                    context.sector,
                    |sector, rules, registry, read| self.hooks.apply_planet_rules(sector, rules, registry, read),
                    &crate::io::json_io::JsonReadContext {
                        building: &|position| self.logic.world.current_build_ref(position),
                        marker_textures: resources.marker_textures,
                        unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
                    },
                )
            })?;
            self.logic.units.rules = self.logic.state.rules.clone();
            self.logic.world.processors.rules = self.logic.state.rules.clone();
        }
        Ok(())
    }

    fn apply_assets(&mut self, assets: AssetSeq) -> io::Result<()> {
        self.asset_runtime.with_map_resources(&mut |resources| {
            self.hooks.with_runtime_services(
                self.logic,
                self.registry,
                resources,
                &mut |logic, services| fire_data_patch_load(logic, services, &assets),
            )
        })?;
        let data = self.logic.state.data.clone();
        let planet = self
            .registry
            .name(ContentType::Planet, self.logic.state.rules.borrow().planet)
            .map(str::to_owned);
        let mut apply = |planets: &mut crate::content::Planets, presets: &mut crate::content::SectorPresets| {
            let mut runtime = self.asset_runtime.as_native();
            if let Some(runtime) = runtime.as_mut() {
                runtime.bind_owner(data.clone());
            }
            map_io::apply_decoded_patches(
                &mut self.logic.world,
                self.registry,
                assets.clone(),
                MapPatchContext {
                    host: map_io::MapPatchHost {
                        state: &mut data.borrow_mut(),
                        cache: self.asset_cache,
                        headless: self.client.is_none(),
                        planet: planet.as_deref(),
                        sounds: self.logic.declared_sounds.clone(),
                        random_uuid: &mut || crate::service::random_uuid(),
                        runtime: runtime.as_deref_mut(),
                        on_load: None,
                    },
                    planets,
                    sector_presets: presets,
                    units: &mut self.logic.units,
                    combat: &mut self.logic.combat,
                    weather: &mut self.logic.weather,
                    effects: &mut self.logic.effects,
                    waves: self.waves,
                },
            )
        };
        self.hooks.with_patch_content(&mut apply)?;
        Ok(())
    }

    fn read_map_region(
        &mut self,
        input: &mut Reads<impl Read>,
        file: &Path,
        tags: BTreeMap<String, String>,
        version: i32,
        context: WorldContext,
        mut before_end: Option<&mut SaveMapFilter<'_, H>>,
        header: &ContentHeader,
        read_buildings: &mut Vec<crate::world::building_ref::BuildingRef>,
    ) -> io::Result<()> {
        let width = i32::from(input.read_u16()?);
        let height = i32::from(input.read_u16()?);
        let opened = !self.logic.world.is_generating();
        if opened {
            self.logic.world.begin_map_load();
            self.dispatch_load_event(&mut crate::game::event_type::WorldLoadBeginEvent::new())?;
        }
        self.logic.world.resize(width, height);

        // Only FilterContext needs a Map with the file's tags and spawn/core
        // counts. readMeta has already resolved state.map by its saved name.
        let mut filter_map = before_end.as_ref().map(|_| {
            let build = tags.get("build").and_then(|value| value.parse().ok()).unwrap_or(0);
            Map::new(file.to_owned(), width, height, tags.into_iter().collect(), true, version, build)
        });
        let logic = &mut *self.logic;
        let registry = &*self.registry;
        let hooks = &mut *self.hooks;
        let map_result = self.asset_runtime.with_map_resources(&mut |mut resources| {
            hooks.with_runtime_services(
                logic,
                registry,
                resources.reborrow(),
                &mut |logic, services| {
                    let mut access = UnitCombatAccess::new(&mut logic.units);
                    let mut frame = UnitFrameContext {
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
                    };
                    map_io::read_world_tiles(
                        input,
                        &mut logic.world,
                        registry,
                        version,
                        context,
                        MapReadState {
                            header,
                            time: logic.time.time,
                            delta: logic.time.delta,
                            read_buildings: &mut *read_buildings,
                        },
                        filter_map.as_mut(),
                        &mut logic.combat,
                        &mut access,
                        &mut frame,
                    )
                },
            )?;
            if let Some(filter) = before_end.as_mut() {
                filter(filter_map.as_ref().unwrap(), logic, registry, hooks, resources)?;
            }
            Ok(())
        });
        // WorldContext.end is in readMap's finally, inside the map region.
        if context.finish_load && opened {
            self.finish_world_load()?;
        }
        map_result
    }

    fn read_entities(
        &mut self,
        input: &mut Reads<impl Read>,
        header: &ContentHeader,
        version: i32,
        read_buildings: &[crate::world::building_ref::BuildingRef],
    ) -> io::Result<()> {
        let registry = &*self.registry;
        let mut install = |logic: &mut Logic, services: &mut RuntimeServices<'_>| {
            let decoded = super::save_legacy::read_entities(input, version, &|key| {
                let Some(id) = header.map_id(registry, key.content_type, key.id) else {
                    return Ok(None);
                };
                crate::content::runtime_context::read_tech_node(
                    &logic.world,
                    &logic.units,
                    &logic.weather.definitions,
                    services.planets,
                    services.presets,
                    crate::ctype::ContentKey { content_type: key.content_type, id },
                )
            })?;
            super::world_entity_io::install_entities(
                logic,
                registry,
                header,
                decoded,
                read_buildings,
                services,
            )
        };
        self.asset_runtime.with_map_resources(&mut |resources| {
            self.hooks.with_runtime_services(self.logic, registry, resources, &mut install)
        })
    }
}

impl<H: SaveRuntimeHooks> SaveBackend for SaveRuntime<'_, H> {
    fn load(&mut self, file: &Path) -> io::Result<SaveMeta> {
        self.load_file(file, self.world_context())?;
        // SaveSlot.load reads metadata from the original slot after SaveIO.load returns.
        // A metadata failure can select backup tags without replacing the loaded world.
        self.asset_runtime.with_marker_read(&mut |resources| {
            save_io::get_meta_file(
                file,
                self.registry,
                Some(self.maps),
                &crate::io::json_io::JsonReadContext {
                    building: &|position| self.logic.world.current_build_ref(position),
                    marker_textures: resources.marker_textures,
                    unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
                },
            )
        })
    }
    fn save(&mut self, file: &Path, options: &SaveOptions) -> io::Result<SaveMeta> {
        save_file_with(file, || self.write(file, options))?;
        self.asset_runtime.with_marker_read(&mut |resources| save_io::get_meta_file(
            file,
            self.registry,
            Some(self.maps),
            &crate::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: resources.marker_textures, unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal },
        ))
    }
    fn write(&mut self, file: &Path, options: &SaveOptions) -> io::Result<()> {
        write_file_with(file, || self.write_current_document(options))
    }
}

/// Shared original Logic.reset + DataManager.unload lifecycle for SaveIO and WorldReloader.
pub fn reset_game_with_hooks<H: SaveRuntimeHooks>(
    logic: &mut Logic,
    registry: &mut ContentRegistry,
    waves: &mut Waves,
    runtime: MapRuntimeAssets<'_>,
    hooks: &mut H,
    client: Option<&mut SaveClient<'_>>,
) -> io::Result<()> {
    let headless = client.is_none();
    let hooks = std::cell::RefCell::new(hooks);
    let with_patch_content = |action: &mut dyn for<'owners> FnMut(
        &'owners mut crate::content::Planets,
        &'owners mut crate::content::SectorPresets,
    ) -> io::Result<()>| hooks.borrow_mut().with_patch_content(action);
    reset_game(
        logic,
        registry,
        waves,
        runtime,
        headless,
        |logic, registry, runtime| {
            let mut clear = |logic: &mut Logic, services: &mut RuntimeServices<'_>| {
                logic.clear_groups(services)
            };
            runtime.with_map_resources(&mut |resources| {
                hooks.borrow_mut().with_runtime_services(
                    logic, registry, resources, &mut clear,
                )
            })
        },
        |logic, registry, runtime| {
            let mut reset = |logic: &mut Logic, services: &mut RuntimeServices<'_>| {
                let mut frame = UnitFrameContext {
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
                };
                frame.fire_event(
                    &mut logic.world,
                    &mut logic.units,
                    &mut logic.combat,
                    &mut crate::game::event_type::ResetEvent::new(),
                    None,
                    None,
                )
            };
            // ResetEvent runs before DataManager.unload, with the same live
            // renderer resources as clear_groups and the subsequent map load.
            runtime.with_map_resources(&mut |resources| {
                hooks.borrow_mut().with_runtime_services(
                    logic, registry, resources, &mut reset,
                )
            })?;
            hooks.borrow_mut().reset_event(logic, registry, client)
        },
        |logic, registry, event| hooks.borrow_mut().reset_completed(logic, registry, event),
        with_patch_content,
    )
}

/// Phase-level adapter for hosts which already own the original listener callbacks.
pub fn reset_game(
    logic: &mut Logic,
    registry: &mut ContentRegistry,
    waves: &mut Waves,
    runtime: MapRuntimeAssets<'_>,
    headless: bool,
    clear_groups: impl FnOnce(
        &mut Logic,
        &ContentRegistry,
        &mut MapRuntimeAssets<'_>,
    ) -> io::Result<()>,
    reset_event: impl FnOnce(
        &mut Logic,
        &ContentRegistry,
        &mut MapRuntimeAssets<'_>,
    ) -> io::Result<()>,
    reset_completed: impl FnOnce(
        &mut Logic,
        &ContentRegistry,
        crate::game::StateChangeEvent,
    ) -> io::Result<()>,
    with_patch_content: impl FnOnce(
        &mut dyn for<'owners> FnMut(
            &'owners mut crate::content::Planets,
            &'owners mut crate::content::SectorPresets,
        ) -> io::Result<()>,
    ) -> io::Result<()>,
) -> io::Result<()> {
    let registry = std::cell::RefCell::new(registry);
    let runtime = std::cell::RefCell::new(runtime);
    logic
        .reset_with_unload(
            |logic| {
                let mut runtime = runtime.borrow_mut();
                clear_groups(
                    logic,
                    &registry.borrow(),
                    &mut runtime,
                )
            },
            |logic| {
                let mut runtime = runtime.borrow_mut();
                reset_event(
                    logic,
                    &registry.borrow(),
                    &mut runtime,
                )
            },
            |logic| {
                let data = logic.state.data.clone();
                let mut registry = registry.borrow_mut();
                let planet = registry
                    .name(ContentType::Planet, logic.state.rules.borrow().planet)
                    .map(str::to_owned);
                let mut unload = |planets: &mut crate::content::Planets, presets: &mut crate::content::SectorPresets| {
                    let weather = std::cell::RefCell::new(&mut logic.weather);
                    let effects = std::cell::RefCell::new(&mut logic.effects);
                    let effect_reader = |value: &crate::io::json_reader::Jval, sounds: &crate::modding::declared_assets::EffectSoundContext<'_>, warnings: &mut Vec<String>| {
                        crate::modding::content_parser::ContentParser::read_effect(
                            value, &mut **effects.borrow_mut(), sounds, warnings, false,
                        )
                    };
                    let mut block_post_init = data_patch_block_post_init;
                    let mut context = PatchContext {
                        world: &mut logic.world,
                        units: Some(&mut logic.units),
                        combat: Some(&mut logic.combat),
                        planets,
                        sector_presets: presets,
                        weather: &weather,
                        effects: &effects,
                        waves,
                        registry: &mut registry,
                        headless,
                        editor: logic.state.rules.borrow().editor,
                        planet: planet.as_deref(),
                        block_post_init: &mut block_post_init,
                        effect_reader: &effect_reader,
                        sounds: logic.declared_sounds.clone(),
                        // Logic.reset has already replaced the current grid with 0x0.
                        world_lifecycle: None,
                        content_array_fix: data.borrow().content_array_fix.clone(),
                    };
                    match runtime.borrow_mut().as_native() {
                        Some(backend) => {
                            backend.bind_owner(data.clone());
                            data.borrow_mut().unload(&mut context, Some(&mut *backend)).map_err(io::Error::other)
                        }
                        None => data.borrow_mut().unload(&mut context, None).map_err(io::Error::other),
                    }
                };
                with_patch_content(&mut unload).map_err(|error| error.to_string())
            },
            |logic, event| reset_completed(logic, &registry.borrow(), event),
        )
        .map_err(io::Error::other)?;
    Ok(())
}

// A metadata read uses the existing resource callback's one original owner.
// The decoded value is moved out after that synchronous callback returns.
impl MapRuntimeAssets<'_> {
    pub(crate) fn with_marker_read<T>(
        &mut self,
        action: &mut dyn FnMut(MapRuntimeResources<'_>) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut value = None;
        self.with_map_resources(&mut |resources| {
            value = Some(action(resources)?);
            Ok(())
        })?;
        Ok(value.unwrap())
    }
}
