// Source: core/src/mindustry/io/SaveIO.java and SaveVersion.java (current version 13).
// Source: core/src/mindustry/editor/MapEditor.java (Context)
// Runtime regions are generated from canonical state. No prior save document is retained.
use super::{
    SaveMeta, SaveOptions,
    data::{Reads, Writes},
    entity_save::EntityWriter,
    map_io::{self, MapReadState},
    save_io::{self, SaveDocument, SaveRegion},
    save_runtime_meta::{
        self, MetaReadClient, MetaReadContext, MetaWriteContext, MetaWriteControl, MetaWriteHooks,
    },
    save_version::{self, ContentHeader},
};
use crate::{
    ContentId, EntityId,
    arc::math::Vec2,
    content::{ContentRegistry, Planets, SectorPresets},
    core::{
        Logic,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    ctype::ContentType,
    entities::UnitCombatAccess,
    game::{MapMarkers, Rules, Waves, saves::SaveBackend},
    graphics::{draw::RegionSource, minimap_renderer::MinimapRenderer},
    maps::Map,
    modding::{
        data::Asset, data_asset_cache::DataAssetCache, data_manager::DataAssetRuntime,
        data_patcher::PatchContext,
    },
    type_::SectorId,
    world::tile::TileKind,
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
#[derive(Clone, Copy)]
pub struct SaveClientState {
    pub player_id: EntityId,
    pub controlled_type: Option<ContentId>,
}
pub type MapRuntimeResources<'a> = Option<(
    &'a dyn RegionSource,
    &'a mut MinimapRenderer,
    crate::ui::announcements::AnnouncementText<'a>,
)>;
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
    fn campaign_owners(&mut self) -> (&mut Planets, &mut SectorPresets);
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
    ) -> io::Result<()>;
    fn apply_planet_rules(
        &mut self,
        sector: SectorId,
        rules: &mut Rules,
        registry: &ContentRegistry,
    ) -> io::Result<()>;
    fn random_uuid(&mut self) -> String;
    fn data_patch_load_event(&mut self, assets: &mut Vec<Asset>) -> io::Result<()>;
}
pub use super::save_file_reader::CustomChunk;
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
        save_version::write_custom_chunks(output, &mut self.entries, logic, network)
    }
    pub fn read<R: Read>(&mut self, input: &mut Reads<R>, logic: &mut Logic) -> io::Result<()> {
        save_version::read_custom_chunks(input, &mut self.entries, logic)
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
    fn should_write(&self, logic: &Logic) -> bool {
        logic.fog.should_write(&logic.state.rules)
    }
    fn write(&mut self, output: &mut dyn Write, logic: &Logic) -> io::Result<()> {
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
    pub asset_runtime: Option<&'a mut dyn DataAssetRuntime>,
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
    pub controlled_type: Option<ContentId>,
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
    let mut metadata = Vec::new();
    let meta_context = MetaWriteContext {
        now_ms: context.now_ms,
        playtime: context.playtime,
        build: context.build,
        width: logic.world.width(),
        height: logic.world.height(),
        headless: context.client.is_none(),
        sector_preset_name: context.sector_preset_name,
        mods: context.mods,
        player: context
            .client
            .as_ref()
            .map(|client| logic.players.player(client.player_id)),
        control: context.client.as_ref().map(|client| MetaWriteControl {
            controlled_type: client.controlled_type,
            control_groups: client.control_groups,
        }),
        has_external_assets: logic.state.data.borrow().has_external_assets(),
        extra_tags: options.extra_tags.as_ref(),
    };
    save_runtime_meta::write_metadata(
        &mut Writes::new(&mut metadata),
        &mut logic.state,
        context.registry,
        &logic.world.blocks,
        &meta_context,
    )?;
    let mut patches = Vec::new();
    super::data_patches::write_data_patches(
        &mut Writes::new(&mut patches),
        &logic.state.data.borrow().assets,
        options.embed_assets,
        context.asset_cache,
    )?;
    let header = content_header(context.registry);
    let mut content = Vec::new();
    save_version::write_content_header(&mut Writes::new(&mut content), &header)?;
    let mut map = Vec::new();
    {
        let writer = EntityWriter {
            world: &logic.world,
            units: &logic.units,
            registry: context.registry,

            fog: logic.state.rules.fog,
        };
        save_version::write_map(
            &mut Writes::new(&mut map),
            &super::building_save::capture_map(&writer)?,
        )?;
    }
    let mut entities = Vec::new();
    super::world_entity_io::write_entities(
        &mut entities,
        logic,
        context.registry,
        context.entity_mapping,
        None,
    )?;
    let mut markers = Vec::new();
    logic.state.markers.write(
        &mut Writes::new(&mut markers),
        context.registry,
        &logic.world.blocks,
    )?;
    let mut custom = Vec::new();
    context
        .custom_chunks
        .write(&mut Writes::new(&mut custom), logic, false)?;
    Ok(SaveDocument {
        version: save_io::CURRENT_VERSION,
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
pub fn save_file_with(file: &Path, write: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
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
fn region<'a>(document: &'a SaveDocument, name: &str) -> &'a [u8] {
    document
        .region(name)
        .expect("SaveIO current version has this region")
}
fn region_consumed(name: &str, actual: u64, expected: usize) -> io::Result<()> {
    if actual as usize != expected {
        return Err(invalid(format!(
            "Error reading region \"{name}\": read length mismatch. Expected: {expected}; Actual: {actual}"
        )));
    }
    Ok(())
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
    pub fn fire_rules_load(&mut self, from_save: bool) -> io::Result<()> {
        with_event_services(
            self.logic,
            self.registry,
            self.hooks,
            self.asset_runtime
                .as_mut()
                .map(|runtime| &mut **runtime as &mut dyn DataAssetRuntime),
            &mut |logic, services| logic.dispatch_rules_load(services, from_save),
        )?;
        self.hooks.rules_load_event(self.logic, self.registry, from_save)
    }

    pub fn fire_data_patch_load(&mut self, assets: &mut Vec<Asset>) -> io::Result<()> {
        self.hooks.data_patch_load_event(assets)?;
        with_event_services(
            self.logic,
            self.registry,
            self.hooks,
            self.asset_runtime
                .as_mut()
                .map(|runtime| &mut **runtime as &mut dyn DataAssetRuntime),
            &mut |logic, services| logic.dispatch_data_patch_load(services, assets),
        )
    }

    pub fn write_current_document(&mut self, options: &SaveOptions) -> io::Result<SaveDocument> {
        match self.asset_runtime.as_mut() {
            Some(runtime) => {
                runtime.with_map_resources(&mut |regions, minimap, announcement_text| {
                    self.hooks.save_write_event(
                        self.logic,
                        self.registry,
                        Some((regions, minimap, announcement_text)),
                    )
                })
            }
            None => self.hooks.save_write_event(self.logic, self.registry, None),
        }?;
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
                controlled_type: client.input.controlled_type,
                control_groups: &client.input.control_groups,
            }),
        };
        build_save_document(self.logic, &mut context, options)
    }
    pub fn reset_game(&mut self) -> io::Result<()> {
        let runtime = self
            .asset_runtime
            .as_mut()
            .map(|backend| &mut **backend as &mut dyn DataAssetRuntime);
        reset_game_with_hooks(
            self.logic,
            self.registry,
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
                resources
                    .as_mut()
                    .map(|(regions, minimap, text)| (*regions, &mut **minimap, *text)),
                &mut |logic, services| {
                    let mut access = UnitCombatAccess::new(&mut logic.units);
                    let mut frame = UnitFrameContext {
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
                        .end_map_load(&mut logic.combat, &mut access, &mut frame)?;
                    logic.on_world_load();
                    logic.dispatch_world_load(services)
                },
            )?;
            self.hooks
                .world_load_event(self.logic, self.registry, self.client.as_mut(), resources)
        };
        match self.asset_runtime.as_mut() {
            Some(runtime) => {
                runtime.with_map_resources(&mut |regions, minimap, announcement_text| {
                    finish(Some((regions, minimap, announcement_text)))
                })
            }
            None => finish(None),
        }
    }
    fn load_stream(
        &mut self,
        file: &Path,
        mut stream: Reads<impl Read>,
        tile_kind: TileKind,
        filter: Option<&mut SaveMapFilter<'_, H>>,
    ) -> io::Result<()> {
        let result = (|| {
            self.reset_game()?;
            let document = save_io::read_document(&mut stream)?;
            self.install_document_in_context(file, &document, tile_kind, filter)
        })();
        self.logic.world.set_generating(false);
        result
    }
    /// Only SaveIO.load failures retry the world load, never SaveSlot.getMeta failures.
    fn load_world(
        &mut self,
        file: &Path,
        tile_kind: TileKind,
        mut filter: Option<&mut SaveMapFilter<'_, H>>,
    ) -> io::Result<()> {
        let stream = save_io::get_stream(file)?;
        if let Err(error) = self.load_stream(file, stream, tile_kind, filter.as_deref_mut()) {
            crate::arc::util::log::error!("[SaveIO] {error}");
            let backup = save_io::backup_file_for(file);
            if !backup.exists() {
                return Err(error);
            }
            self.load_stream(&backup, save_io::get_stream(&backup)?, tile_kind, filter)?;
        }
        Ok(())
    }
    pub fn load_file(&mut self, file: &Path) -> io::Result<()> {
        self.load_world(file, TileKind::Normal, None)
    }
    /// MapEditor.Context overrides tile creation, not WorldContext.isMap().
    pub fn load_editor_file(&mut self, file: &Path) -> io::Result<()> {
        self.load_world(file, TileKind::Editor, None)
    }
    pub fn save_file(&mut self, file: &Path, options: &SaveOptions) -> io::Result<()> {
        save_file_with(file, || self.write(file, options))
    }
    /// FileMapGenerator's FilterContext uses the complete SaveIO load lifecycle,
    /// including reset, backup retry, and the generating flag's finally block.
    pub fn load_with_filter(
        &mut self,
        file: &Path,
        filter: &mut SaveMapFilter<'_, H>,
    ) -> io::Result<()> {
        self.load_world(file, TileKind::Normal, Some(filter))
    }
    pub fn install_current_document(
        &mut self,
        file: &Path,
        document: &SaveDocument,
    ) -> io::Result<()> {
        self.install_document_in_context(file, document, TileKind::Normal, None)
    }
    fn install_document_in_context(
        &mut self,
        file: &Path,
        document: &SaveDocument,
        tile_kind: TileKind,
        mut before_end: Option<&mut SaveMapFilter<'_, H>>,
    ) -> io::Result<()> {
        if !(1..=save_io::CURRENT_VERSION).contains(&document.version) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "full runtime region loader for save version {} is not implemented",
                    document.version
                ),
            ));
        }
        let read_context = MetaReadContext {
            version: document.version,
            maps: self.maps,
            custom_map_directory: self.custom_map_directory,
            context_sector: self.context_sector,
        };
        let client = self.client.as_mut().map(|client| MetaReadClient {
            player: self.logic.players.player_mut(client.player_id),
            world: &mut self.logic.world,
            units: &mut self.logic.units,
            camera_position: client.camera_position,
            controlled_type: &mut client.input.controlled_type,
            control_groups: &mut client.input.control_groups,
            network_client: self.logic.network_client,
        });
        let mut metadata = Reads::new(region(document, "meta"));
        let (_, pending) = save_runtime_meta::read_metadata(
            &mut metadata,
            &mut self.logic.state,
            self.registry,
            &read_context,
            client,
            self.waves,
            |sector, rules| self.hooks.apply_planet_rules(sector, rules, self.registry),
        )?;
        region_consumed("meta", metadata.position(), region(document, "meta").len())?;
        // v11 resolves the temporary content mapper before applying its patches.
        // v12 reads rules in meta but resolves the mapper after its patch region.
        let early_header = if document.version <= 11 {
            Some(self.read_header(document)?)
        } else {
            None
        };
        if document.version == 13 && self.client.is_none() {
            if let Some(text) = pending.rule_string.as_deref() {
                // The upstream headless hint ignores malformed rules here; readRules
                // still reports their actual parse error after DataPatchLoadEvent.
                if let Ok(value) = super::json_reader::parse(text) {
                    let name = value
                        .get("planet")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("serpulo");
                    self.logic.state.rules.planet = self
                        .registry
                        .id(ContentType::Planet, name)
                        .unwrap_or(crate::content::Planets::SERPULO);
                }
            }
        }
        let data = self.logic.state.data.clone();
        let mut runtime = self
            .asset_runtime
            .as_mut()
            .map(|backend| &mut **backend as &mut dyn DataAssetRuntime);
        if let Some(runtime) = runtime.as_mut() {
            runtime.bind_owner(data.clone());
        }
        let mut assets = map_io::read_document_patches(document, self.asset_cache, &mut || {
            self.hooks.random_uuid()
        })?;
        self.hooks.data_patch_load_event(&mut assets)?;
        let mut patch_context = PatchContext::from_logic(
            self.logic,
            self.registry,
            self.hooks.campaign_owners(),
            self.client.is_none(),
        );
        // Logic.reset has cleared the previous grid. The new editor grid is
        // created only after the content patch and header phases complete.
        patch_context.editor = tile_kind == TileKind::Editor;
        map_io::apply_loaded_patches(
            assets,
            patch_context,
            &mut data.borrow_mut(),
            self.asset_cache,
            runtime,
        )?;
        if document.version == 13 {
            pending.apply(
                &mut self.logic.state,
                self.registry,
                self.waves,
                self.context_sector,
                |sector, rules| self.hooks.apply_planet_rules(sector, rules, self.registry),
            )?;
        }
        self.logic.state.rules.objectives.bind_texture_buildings(&self.logic.world);
        self.logic.units.rules = self.logic.state.rules.clone();
        let header = match early_header {
            Some(header) => header,
            None => self.read_header(document)?,
        };
        let was_generating = self.logic.world.is_generating();
        let mut read_buildings = Vec::new();
        let logic = &mut *self.logic;
        let registry = &*self.registry;
        let hooks = &mut *self.hooks;
        let mut run_map = |mut resources: MapRuntimeResources<'_>| {
            let mut map = None;
            hooks.with_runtime_services(
                logic,
                registry,
                resources
                    .as_mut()
                    .map(|(regions, minimap, text)| (*regions, &mut **minimap, *text)),
                &mut |logic, services| {
                    let time = logic.time.time;
                    let mut access = UnitCombatAccess::new(&mut logic.units);
                    let mut frame = UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    map = Some(map_io::install_document(
                        file,
                        &mut logic.world,
                        registry,
                        document,
                        None,
                        false,
                        true,
                        Some(MapReadState {
                            header: &header,
                            tile_kind,
                            time,
                            read_buildings: &mut read_buildings,
                        }),
                        &mut logic.combat,
                        &mut access,
                        &mut frame,
                    )?);
                    Ok(())
                },
            )?;
            if let Some(filter) = before_end.as_mut() {
                filter(&map.unwrap(), logic, registry, hooks, resources)?;
            }
            Ok(())
        };
        let map_result = match self.asset_runtime.as_mut() {
            Some(runtime) => {
                runtime.with_map_resources(&mut |regions, minimap, announcement_text| {
                    run_map(Some((regions, minimap, announcement_text)))
                })
            }
            None => run_map(None),
        };
        map_result?;
        if self.finish_map_load && !was_generating {
            self.finish_world_load()?;
        }
        self.read_entities(
            region(document, "entities"),
            &header,
            document.version,
            &read_buildings,
        )?;
        self.logic.refresh_team_stats();
        if document.version >= 8 {
            let mut markers = Reads::new(region(document, "markers"));
            self.logic.state.markers =
                MapMarkers::read(&mut markers, self.registry, &self.logic.world)?;
            region_consumed(
                "markers",
                markers.position(),
                region(document, "markers").len(),
            )?;
        }
        if document.version >= 7 {
            let mut custom = Reads::new(region(document, "custom"));
            self.custom_chunks.read(&mut custom, self.logic)?;
            region_consumed(
                "custom",
                custom.position(),
                region(document, "custom").len(),
            )?;
        }
        let client = self.client.as_ref().map(|client| SaveClientState {
            player_id: client.player_id,
            controlled_type: client.input.controlled_type,
        });
        match self.asset_runtime.as_mut() {
            Some(runtime) => {
                runtime.with_map_resources(&mut |regions, minimap, announcement_text| {
                    self.hooks.save_load_event(
                        self.logic,
                        self.registry,
                        self.is_map,
                        client,
                        Some((regions, minimap, announcement_text)),
                    )
                })
            }
            None => {
                self.hooks
                    .save_load_event(self.logic, self.registry, self.is_map, client, None)
            }
        }?;
        if !self.is_map && !self.logic.state.is_campaign() {
            self.hooks
                .rules_load_event(self.logic, self.registry, true)?;
        }
        Ok(())
    }
    fn read_header(&self, document: &SaveDocument) -> io::Result<ContentHeader> {
        let mut content = Reads::new(region(document, "content"));
        let mut header = save_version::read_content_header(&mut content)?;
        region_consumed(
            "content",
            content.position(),
            region(document, "content").len(),
        )?;
        header.install_mapper(self.registry);
        Ok(header)
    }
    fn read_entities(
        &mut self,
        bytes: &[u8],
        header: &ContentHeader,
        version: i32,
        read_buildings: &[crate::world::building_ref::BuildingRef],
    ) -> io::Result<()> {
        let mut input = Reads::new(bytes);
        let registry = &*self.registry;
        let mut install = |logic: &mut Logic, services: &mut RuntimeServices<'_>| {
            super::save_legacy::read_entities(
                &mut input,
                version,
                logic,
                registry,
                header,
                read_buildings,
                services,
            )
        };
        match self.asset_runtime.as_mut() {
            Some(runtime) => {
                runtime.with_map_resources(&mut |regions, minimap, announcement_text| {
                    self.hooks.with_runtime_services(
                        self.logic,
                        registry,
                        Some((regions, minimap, announcement_text)),
                        &mut install,
                    )
                })
            }
            None => self
                .hooks
                .with_runtime_services(self.logic, registry, None, &mut install),
        }?;
        region_consumed("entities", input.position(), bytes.len())
    }
}

impl<H: SaveRuntimeHooks> SaveBackend for SaveRuntime<'_, H> {
    fn load(&mut self, file: &Path) -> io::Result<SaveMeta> {
        self.load_file(file)?;
        save_io::get_meta_file(file, self.registry, Some(self.maps))
    }
    fn save(&mut self, file: &Path, options: &SaveOptions) -> io::Result<SaveMeta> {
        self.save_file(file, options)?;
        save_io::get_meta_file(file, self.registry, Some(self.maps))
    }
    fn write(&mut self, file: &Path, options: &SaveOptions) -> io::Result<()> {
        write_file_with(file, || self.write_current_document(options))
    }
}

/// The bundle is owned by the native asset runtime. Borrow its current value
/// for each listener, including callbacks on either side of DataManager.unload.
fn with_event_services<H: SaveRuntimeHooks>(
    logic: &mut Logic,
    registry: &ContentRegistry,
    hooks: &mut H,
    runtime: Option<&mut dyn DataAssetRuntime>,
    action: &mut dyn FnMut(&mut Logic, &mut RuntimeServices<'_>) -> io::Result<()>,
) -> io::Result<()> {
    match runtime {
        Some(runtime) => runtime.with_map_resources(&mut |regions, minimap, text| {
            hooks.with_runtime_services(logic, registry, Some((regions, minimap, text)), action)
        }),
        None => hooks.with_runtime_services(logic, registry, None, action),
    }
}

/// Shared original Logic.reset + DataManager.unload lifecycle for SaveIO and WorldReloader.
pub fn reset_game_with_hooks<H: SaveRuntimeHooks>(
    logic: &mut Logic,
    registry: &mut ContentRegistry,
    runtime: Option<&mut dyn DataAssetRuntime>,
    hooks: &mut H,
    client: Option<&mut SaveClient<'_>>,
) -> io::Result<()> {
    let headless = client.is_none();
    let hooks = std::cell::RefCell::new(hooks);
    reset_game(
        logic,
        registry,
        runtime,
        |logic, registry, runtime| {
            with_event_services(
                logic,
                registry,
                *hooks.borrow_mut(),
                runtime,
                &mut |logic, services| logic.clear_groups(services),
            )
        },
        |logic, registry, runtime| {
            with_event_services(
                logic,
                registry,
                *hooks.borrow_mut(),
                runtime,
                &mut |logic, services| {
                    let mut frame = UnitFrameContext {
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
                        &mut crate::game::event_type::ResetEvent,
                        None,
                        None,
                    )?;
                    logic.flush_script_events(services)?;
                    services.net_server.fire_java_event(services.net, logic, "ResetEvent")
                },
            )?;
            hooks.borrow_mut().reset_event(logic, registry, client)
        },
        |logic, registry, mut runtime| {
            let data = logic.state.data.clone();
            let mut hooks = hooks.borrow_mut();
            let mut context =
                PatchContext::from_logic(logic, registry, hooks.campaign_owners(), headless);
            if let Some(backend) = runtime.as_mut() {
                backend.bind_owner(data.clone());
            }
            data.borrow_mut().unload(&mut context, runtime)
        },
        |logic, registry, runtime, event| {
            with_event_services(
                logic,
                registry,
                *hooks.borrow_mut(),
                runtime,
                &mut |logic, services| logic.flush_script_events(services),
            )?;
            hooks.borrow_mut().reset_completed(logic, registry, event)
        },
    )
}

/// Phase-level adapter for hosts which already own the original listener callbacks.
pub fn reset_game(
    logic: &mut Logic,
    registry: &mut ContentRegistry,
    runtime: Option<&mut dyn DataAssetRuntime>,
    clear_groups: impl FnOnce(
        &mut Logic,
        &ContentRegistry,
        Option<&mut dyn DataAssetRuntime>,
    ) -> io::Result<()>,
    reset_event: impl FnOnce(
        &mut Logic,
        &ContentRegistry,
        Option<&mut dyn DataAssetRuntime>,
    ) -> io::Result<()>,
    unload: impl FnOnce(
        &mut Logic,
        &mut ContentRegistry,
        Option<&mut dyn DataAssetRuntime>,
    ) -> Result<(), String>,
    reset_completed: impl FnOnce(
        &mut Logic,
        &ContentRegistry,
        Option<&mut dyn DataAssetRuntime>,
        crate::game::StateChangeEvent,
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
                    runtime
                        .as_mut()
                        .map(|runtime| &mut **runtime as &mut dyn DataAssetRuntime),
                )
            },
            |logic| {
                reset_event(
                    logic,
                    &registry.borrow(),
                    runtime.borrow_mut().as_mut()
                        .map(|runtime| &mut **runtime as &mut dyn DataAssetRuntime),
                )
            },
            |logic| {
                let mut registry = registry.borrow_mut();
                let mut runtime = runtime.borrow_mut();
                unload(
                    logic,
                    &mut registry,
                    runtime
                        .as_mut()
                        .map(|runtime| &mut **runtime as &mut dyn DataAssetRuntime),
                )
            },
            |logic, event| {
                reset_completed(
                    logic,
                    &registry.borrow(),
                    runtime.borrow_mut().as_mut()
                        .map(|runtime| &mut **runtime as &mut dyn DataAssetRuntime),
                    event,
                )
            },
        )
        .map_err(io::Error::other)?;
    Ok(())
}
