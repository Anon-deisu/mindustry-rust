// Source: core/src/mindustry/io/SaveIO.java and SaveVersion.java (current version 13).
// Source: core/src/mindustry/editor/MapEditor.java (Context)
// Runtime regions are generated from canonical state. No prior save document is retained.
use super::{
    SaveMeta, SaveOptions,
    data::{Reads, Writes},
    entity_save::EntityWriter,
    map_io::{self, MapReadState},
    save_file_reader::{read_region, write_region},
    save_io,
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

/// SaveVersion.write commits each region to the output before starting the
/// next one. SaveWriteEvent and the stream header precede writeMeta.
pub fn write_save_regions(
    output: &mut dyn Write,
    logic: &mut Logic,
    context: &mut SaveWriteContext<'_>,
    options: &SaveOptions,
) -> io::Result<()> {
    let mut output = Writes::new(output);
    write_region("meta", &mut output, |out| {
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
            out,
            &mut logic.state,
            context.registry,
            &logic.world.blocks,
            &meta_context,
        )?;
        Ok(())
    })?;
    write_region("patches", &mut output, |out| {
        super::data_patches::write_data_patches(
            out,
            &logic.state.data.borrow().assets,
            options.embed_assets,
            context.asset_cache,
        )
    })?;
    write_region("content", &mut output, |out| {
        save_version::write_content_header(out, &content_header(context.registry))
    })?;
    write_region("map", &mut output, |out| {
        let writer = EntityWriter {
            world: &logic.world,
            units: &logic.units,
            registry: context.registry,
            fog: logic.state.rules.fog,
        };
        save_version::write_map(out, &writer)
    })?;
    write_region("entities", &mut output, |out| {
        super::world_entity_io::write_entities(
            out,
            logic,
            context.registry,
            context.entity_mapping,
            None,
        )
    })?;
    write_region("markers", &mut output, |out| {
        logic.state.markers.write(out, context.registry, &logic.world.blocks)
    })?;
    write_region("custom", &mut output, |out| {
        context.custom_chunks.write(out, logic, false)
    })
}

/// SaveIO opens the destination before firing SaveWriteEvent in the callback.
pub fn write_file_with(
    file: &Path,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    let mut output = save_io::open_output(file)?;
    write(&mut output)?;
    output.finish()?;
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
        self.hooks.rules_load_event(self.logic, self.registry, from_save)?;
        self.logic.units.rules = self.logic.state.rules.clone();
        Ok(())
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

    pub fn write_stream(&mut self, output: &mut dyn Write, options: &SaveOptions) -> io::Result<()> {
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
        save_io::write_header(output)?;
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
        write_save_regions(output, self.logic, &mut context, options)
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
    pub(crate) fn begin_world_load(&mut self) -> io::Result<()> {
        with_event_services(
            self.logic,
            self.registry,
            self.hooks,
            self.asset_runtime
                .as_mut()
                .map(|runtime| &mut **runtime as &mut dyn DataAssetRuntime),
            &mut map_io::begin_world_map,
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
                &mut map_io::end_world_map,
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
        mut input: Reads<impl Read>,
        tile_kind: TileKind,
        filter: Option<(&Map, &mut SaveMapFilter<'_, H>)>,
    ) -> io::Result<()> {
        let result = (|| {
            self.reset_game()?;
            save_io::read_header(&mut input)?;
            let version = save_io::read_version(&mut input)?;
            self.read_regions(&mut input, version, tile_kind, filter)?;
            self.finish_save_load()
        })();
        self.logic.world.set_generating(false);
        result
    }
    /// Keep the same WorldContext for a backup attempt. FilterContext.map is
    /// the map chosen by the caller, not a new Map built from either stream.
    fn load_world(
        &mut self,
        file: &Path,
        tile_kind: TileKind,
        mut filter: Option<(&Map, &mut SaveMapFilter<'_, H>)>,
    ) -> io::Result<()> {
        let stream = save_io::get_stream(file)?;
        let primary_filter = filter.as_mut().map(|(map, filter)| (*map, &mut **filter));
        if let Err(error) = self.load_stream(stream, tile_kind, primary_filter) {
            crate::arc::util::log::error!("[SaveIO] {error}");
            let backup = save_io::backup_file_for(file);
            if !backup.exists() {
                return Err(error);
            }
            self.load_stream(save_io::get_stream(&backup)?, tile_kind, filter)?;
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
        map: &Map,
        filter: &mut SaveMapFilter<'_, H>,
    ) -> io::Result<()> {
        self.load_world(&map.file, TileKind::Normal, Some((map, filter)))
    }

    /// SaveVersion.read consumes each region at the point where it mutates
    /// the simulation. Its length check follows, not precedes, those callbacks.
    fn read_regions<R: Read>(
        &mut self,
        input: &mut Reads<R>,
        version: i32,
        tile_kind: TileKind,
        filter: Option<(&Map, &mut SaveMapFilter<'_, H>)>,
    ) -> io::Result<()> {
        let pending = read_region("meta", input, |input| {
            let read_context = MetaReadContext {
                version,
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
            let (_, pending) = save_runtime_meta::read_metadata(
                input,
                &mut self.logic.state,
                self.registry,
                &read_context,
                client,
                self.waves,
                |sector, rules| self.hooks.apply_planet_rules(sector, rules, self.registry),
            )?;
            Ok(pending)
        })?;
        if version >= 12 {
            read_region("patches", input, |input| {
                self.read_patches(input, version, tile_kind, &pending)
            })?;
        }
        let (header, _java_mapper) = read_region("content", input, |input| {
            let mut header = save_version::read_content_header(input)?;
            header.install_mapper(self.registry);
            let java_mapper = self.registry.java_mapper(&header)?;
            // Prior to v11 the content header fires the patch event itself.
            if version < 11 {
                self.apply_patches(Vec::new(), tile_kind)?;
            }
            Ok((header, java_mapper))
        })?;
        if version == 11 {
            read_region("patches", input, |input| {
                self.read_patches(input, version, tile_kind, &pending)
            })?;
        }
        self.logic.state.rules.objectives.bind_texture_buildings(&self.logic.world);
        self.logic.units.rules = self.logic.state.rules.clone();
        let map = read_region("map", input, |input| {
            self.read_map(input, version, &header, tile_kind, filter)
        })?;
        read_region("entities", input, |input| {
            let registry = &*self.registry;
            with_event_services(
                self.logic,
                registry,
                self.hooks,
                self.asset_runtime
                    .as_mut()
                    .map(|runtime| &mut **runtime as &mut dyn DataAssetRuntime),
                &mut |logic, services| {
                    super::save_legacy::read_entities(
                        input,
                        version,
                        logic,
                        registry,
                        &header,
                        &map.read_buildings,
                        services,
                    )
                },
            )
        })?;
        if version >= 8 {
            read_region("markers", input, |input| {
                self.logic.state.markers =
                    MapMarkers::read(input, self.registry, &self.logic.world)?;
                Ok(())
            })?;
        }
        if version >= 7 {
            read_region("custom", input, |input| {
                self.custom_chunks.read(input, self.logic)
            })?;
        }
        Ok(())
    }

    fn read_patches<R: Read>(
        &mut self,
        input: &mut Reads<R>,
        version: i32,
        tile_kind: TileKind,
        pending: &save_runtime_meta::PendingRules,
    ) -> io::Result<()> {
        let assets = if version == 13 {
            input.read_i32()?; // patch format version
            if self.client.is_none() {
                if let Some(text) = pending.rule_string.as_deref() {
                    // The hint ignores malformed rules here; readRules reports
                    // their actual parse error after DataPatchLoadEvent.
                    if let Ok(value) = super::json_reader::parse_string_values(text) {
                        let name = value
                            .as_object()
                            .and_then(|fields| super::json_value::field(fields, "planet"))
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("serpulo");
                        self.logic.state.rules.planet = self
                            .registry
                            .id(ContentType::Planet, name)
                            .unwrap_or(Planets::SERPULO);
                    }
                }
            }
            super::data_patches::read_assets(input, self.asset_cache)?
        } else {
            super::data_patches::read_data_patches(input, version, self.asset_cache, || {
                self.hooks.random_uuid()
            })?
        };
        self.apply_patches(assets, tile_kind)?;
        if version == 13 {
            pending.apply(
                &mut self.logic.state,
                self.registry,
                self.waves,
                self.context_sector,
                |sector, rules| self.hooks.apply_planet_rules(sector, rules, self.registry),
            )?;
        }
        Ok(())
    }

    fn apply_patches(&mut self, mut assets: Vec<Asset>, tile_kind: TileKind) -> io::Result<()> {
        self.fire_data_patch_load(&mut assets)?;
        let data = self.logic.state.data.clone();
        let mut runtime = self
            .asset_runtime
            .as_mut()
            .map(|backend| &mut **backend as &mut dyn DataAssetRuntime);
        if let Some(runtime) = runtime.as_mut() {
            runtime.bind_owner(data.clone());
        }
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
        )
    }

    fn read_map<R: Read>(
        &mut self,
        input: &mut Reads<R>,
        version: i32,
        header: &ContentHeader,
        tile_kind: TileKind,
        mut filter: Option<(&Map, &mut SaveMapFilter<'_, H>)>,
    ) -> io::Result<MapReadState> {
        let mut map = MapReadState::default();
        let mut finish = false;
        let logic = &mut *self.logic;
        let registry = &*self.registry;
        let hooks = &mut *self.hooks;
        let mut run = |mut resources: MapRuntimeResources<'_>| {
            let result = hooks.with_runtime_services(
                logic,
                registry,
                resources
                    .as_mut()
                    .map(|(regions, minimap, text)| (*regions, &mut **minimap, *text)),
                &mut |logic, services| {
                    map.read(input, version, header, tile_kind, logic, registry, services)
                },
            );
            // FilterContext.end runs even on a failed tile read. Its sector
            // variant applies filters but leaves endMapLoad to the generator.
            if map.opened_load {
                if let Some((source, apply)) = filter.as_mut() {
                    apply(*source, logic, registry, hooks, resources)?;
                }
                finish = true;
            }
            result
        };
        let result = match self.asset_runtime.as_mut() {
            Some(runtime) => runtime.with_map_resources(&mut |regions, minimap, text| {
                run(Some((regions, minimap, text)))
            }),
            None => run(None),
        };
        if finish && self.finish_map_load {
            self.finish_world_load()?;
        }
        result?;
        Ok(map)
    }

    fn finish_save_load(&mut self) -> io::Result<()> {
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
            self.fire_rules_load(true)?;
        }
        Ok(())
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
        write_file_with(file, |output| self.write_stream(output, options))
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
