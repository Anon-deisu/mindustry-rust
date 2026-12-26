// Source: core/src/mindustry/io/SaveIO.java and SaveVersion.java (current version 13).
// Runtime regions are generated from canonical state. No prior save document is retained.
use super::{
    SaveMeta, SaveOptions,
    data::{Reads, Writes},
    entity_save::{EntityReader, EntityWriter, unit_class},
    map_io::{self, MapEntityContext, MapPatchContext, MapPatchState},
    save_io::{self, SaveDocument, SaveRegion},
    save_runtime_meta::{
        self, MetaReadClient, MetaReadContext, MetaWriteContext, MetaWriteControl, MetaWriteHooks,
    },
    save_version::{self, ContentHeader},
    world_entity_save::{self, DecodedWorldEntity},
};
use crate::{
    ContentId, EntityId,
    ai::unit_stance::UnitStances,
    arc::math::{Rand, Vec2},
    content::ContentRegistry,
    core::Logic,
    ctype::ContentType,
    entities::{
        comp::{Player, unit_comp::Unit},
        entity_group,
    },
    game::{MapMarkers, Rules, Waves, saves::SaveBackend, team::SHARDED},
    maps::Map,
    modding::data_asset_cache::DataAssetCache,
    type_::SectorId,
};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Read, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub struct SaveClient<'a> {
    pub player: &'a mut Player,
    pub camera_position: &'a mut Vec2,
    pub controlled_type: &'a mut Option<ContentId>,
    pub control_groups: &'a mut Vec<Vec<i32>>,
}
/// Application event/campaign listeners are required; the save backend does not emulate them.
pub trait SaveRuntimeHooks: MetaWriteHooks {
    fn save_write_event(&mut self, logic: &mut Logic) -> io::Result<()>;
    fn save_load_event(&mut self, logic: &mut Logic, is_map: bool) -> io::Result<()>;
    fn rules_load_event(&mut self, rules: &mut Rules) -> io::Result<()>;
    fn apply_planet_rules(&mut self, sector: SectorId, rules: &mut Rules) -> io::Result<()>;
    fn random_uuid(&mut self) -> String;
}
pub trait CustomChunk {
    fn should_write(&self, logic: &Logic) -> bool;
    fn write(&mut self, output: &mut dyn Write, logic: &Logic) -> io::Result<()>;
    fn read(&mut self, input: &mut dyn Read, logic: &mut Logic) -> io::Result<()>;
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
    pub stances: &'a UnitStances,
    pub waves: &'a mut Waves,
    pub patches: &'a mut MapPatchState,
    pub asset_cache: &'a mut DataAssetCache,
    pub maps: &'a [Map],
    pub custom_map_directory: &'a Path,
    pub client: Option<SaveClient<'a>>,
    pub hooks: &'a mut H,
    pub custom_chunks: &'a mut CustomChunks,
    pub entity_mapping: &'a BTreeMap<i16, String>,
    pub playtime: i64,
    pub build: i32,
    pub mods: &'a [String],
    pub sector_preset_name: Option<&'a str>,
    pub context_sector: Option<SectorId>,
    pub is_map: bool,
    pub finish_map_load: bool,
}
fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
fn region<'a>(document: &'a SaveDocument, name: &str) -> &'a [u8] {
    document
        .region(name)
        .expect("SaveIO current version has this region")
}
fn content_header(registry: &ContentRegistry) -> ContentHeader {
    ContentHeader {
        entries: ContentType::ALL
            .into_iter()
            .filter(|kind| *kind != ContentType::Bullet && !registry.names(*kind).is_empty())
            .map(|kind| (kind, registry.names(kind).to_vec()))
            .collect(),
    }
}
impl<H: SaveRuntimeHooks> SaveRuntime<'_, H> {
    pub fn write_current_document(&mut self, options: &SaveOptions) -> io::Result<SaveDocument> {
        self.hooks.save_write_event(self.logic)?;
        let mut metadata = Vec::new();
        let meta_context = MetaWriteContext {
            now_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64,
            playtime: self.playtime,
            build: self.build,
            width: self.logic.world.width(),
            height: self.logic.world.height(),
            headless: self.client.is_none(),
            sector_preset_name: self.sector_preset_name,
            mods: self.mods,
            player: self.client.as_ref().map(|client| &*client.player),
            control: self.client.as_ref().map(|client| MetaWriteControl {
                controlled_type: *client.controlled_type,
                control_groups: client.control_groups,
            }),
            has_external_assets: self
                .patches
                .assets
                .iter()
                .any(|asset| !asset.base().is_always_embedded()),
            extra_tags: options.extra_tags.as_ref(),
        };
        save_runtime_meta::write_metadata(
            &mut Writes::new(&mut metadata),
            &mut self.logic.state,
            self.registry,
            &meta_context,
            self.hooks,
        )?;
        let mut patches = Vec::new();
        super::data_patches::write_data_patches(
            &mut Writes::new(&mut patches),
            &self.patches.assets,
            options.embed_assets,
            self.asset_cache,
        )?;
        let header = content_header(self.registry);
        let mut content = Vec::new();
        save_version::write_content_header(&mut Writes::new(&mut content), &header)?;
        let mut map = Vec::new();
        {
            let writer = EntityWriter {
                world: &self.logic.world,
                units: &self.logic.units,
                registry: self.registry,
                stances: self.stances,
                fog: self.logic.state.rules.fog,
            };
            save_version::write_map(
                &mut Writes::new(&mut map),
                &super::building_save::capture_map(&writer)?,
            )?;
        }
        let entities = self.write_entities()?;
        let mut markers = Vec::new();
        self.logic
            .state
            .markers
            .write(&mut Writes::new(&mut markers), self.registry)?;
        let mut custom = Vec::new();
        let mut chunks = Vec::new();
        for (name, chunk) in &mut self.custom_chunks.entries {
            if chunk.should_write(self.logic) {
                let mut bytes = Vec::new();
                chunk.write(&mut bytes, self.logic)?;
                chunks.push((name.clone(), bytes));
            }
        }
        save_version::write_custom_chunks(&mut Writes::new(&mut custom), &chunks)?;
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
    fn write_entities(&mut self) -> io::Result<Vec<u8>> {
        let mut out = Writes::new(Vec::new());
        save_version::write_entity_mapping(&mut out, self.entity_mapping)?;
        let state = &mut self.logic.state;
        let mut teams = state.teams.get_active(&state.rules).to_vec();
        if !teams.contains(&SHARDED) {
            teams.push(SHARDED);
        }
        out.write_i32(teams.len() as i32)?;
        for team in teams {
            let data = state.teams.get_mut(team);
            out.write_i32(team as i32)?;
            let plans = data.plans.borrow();
            out.write_i32(plans.len() as i32)?;
            for plan in plans.iter() {
                let plan = plan.borrow();
                out.write_i16(plan.x)?;
                out.write_i16(plan.y)?;
                out.write_i16(plan.rotation)?;
                out.write_i16(plan.block)?;
                super::type_io::write_object(
                    &mut out,
                    plan.config
                        .as_deref()
                        .unwrap_or(&super::type_io::Object::Null),
                )?;
            }
        }
        let world_entities =
            world_entity_save::world_entities(&self.logic.world, &self.logic.weather)?;
        let units = self.logic.units.unit_group.copy();
        out.write_i32((world_entities.len() + units.len()) as i32)?;
        for (class, id) in world_entities {
            super::save_file_reader::write_chunk(&mut out, |out| {
                out.write_u8(class)?;
                out.write_i32(id)?;
                world_entity_save::write_entity(
                    out,
                    class,
                    id,
                    &self.logic.world,
                    &self.logic.weather,
                )
            })?;
        }
        let writer = EntityWriter {
            world: &self.logic.world,
            units: &self.logic.units,
            registry: self.registry,
            stances: self.stances,
            fog: self.logic.state.rules.fog,
        };
        for id in units {
            let unit = &self.logic.units.units[&id];
            super::save_file_reader::write_chunk(&mut out, |out| {
                out.write_u8(writer.class_id(unit)?)?;
                out.write_i32(id)?;
                writer.write_unit(out, unit, self.logic.units.ai.controllers.get(&id))
            })?;
        }
        Ok(out.into_inner())
    }
    fn load_primary(&mut self, file: &Path) -> io::Result<SaveMeta> {
        self.logic.reset();
        let result = (|| {
            let document = save_io::read_file(file)?;
            self.install_current_document(file, &document)?;
            save_io::get_meta(
                &mut save_io::get_stream(file)?,
                self.registry,
                Some(self.maps),
            )
        })();
        self.logic.world.set_generating(false);
        result
    }
    pub fn install_current_document(
        &mut self,
        file: &Path,
        document: &SaveDocument,
    ) -> io::Result<()> {
        if document.version != 13 {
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
            player: client.player,
            units: &mut self.logic.units,
            camera_position: client.camera_position,
            controlled_type: client.controlled_type,
            control_groups: client.control_groups,
            network_client: self.logic.network_client,
        });
        let (_, pending) = save_runtime_meta::read_metadata(
            &mut Reads::new(region(document, "meta")),
            &mut self.logic.state,
            self.registry,
            &read_context,
            client,
            self.waves,
            |sector, rules| self.hooks.apply_planet_rules(sector, rules),
        )?;
        map_io::apply_document_patches(
            &mut self.logic.world,
            self.registry,
            document,
            MapPatchContext {
                state: self.patches,
                cache: self.asset_cache,
                units: Some(&mut self.logic.units),
                combat: Some(&mut self.logic.combat),
                headless: self.client.is_none(),
                random_uuid: &mut || self.hooks.random_uuid(),
            },
        )?;
        pending.apply(
            &mut self.logic.state,
            self.registry,
            self.waves,
            self.context_sector,
            |sector, rules| self.hooks.apply_planet_rules(sector, rules),
        )?;
        self.logic.units.rules = self.logic.state.rules.clone();
        let header =
            save_version::read_content_header(&mut Reads::new(region(document, "content")))?;
        let map_result = map_io::install_document(
            file,
            &mut self.logic.world,
            self.registry,
            document,
            None,
            self.finish_map_load,
            true,
            Some(MapEntityContext {
                units: &self.logic.units,
                rules: &self.logic.state.rules,
                stances: self.stances,
                time: self.logic.time.time,
            }),
        );
        map_result?;
        if self.finish_map_load {
            self.logic.on_world_load();
        }
        self.read_entities(region(document, "entities"), &header)?;
        self.logic.refresh_team_stats();
        self.logic.state.markers =
            MapMarkers::read(&mut Reads::new(region(document, "markers")), self.registry)?;
        for (name, bytes) in
            save_version::read_custom_chunks(&mut Reads::new(region(document, "custom")))?
        {
            if let Some((_, chunk)) = self
                .custom_chunks
                .entries
                .iter_mut()
                .find(|(key, _)| *key == name)
            {
                chunk.read(&mut bytes.as_slice(), self.logic)?;
            }
        }
        self.hooks.save_load_event(self.logic, self.is_map)?;
        if !self.is_map && !self.logic.state.is_campaign() {
            self.hooks.rules_load_event(&mut self.logic.state.rules)?;
        }
        Ok(())
    }
    fn read_entities(&mut self, bytes: &[u8], header: &ContentHeader) -> io::Result<()> {
        let mut input = Reads::new(bytes);
        let mapping = save_version::read_entity_mapping(&mut input)?;
        for (team, plans) in save_version::read_team_blocks(&mut input)? {
            let data = self.logic.state.teams.get_mut(team as u8);
            let mut target = data.plans.borrow_mut();
            target.clear();
            for mut plan in plans {
                plan.block = header
                    .map_id(self.registry, ContentType::Block, plan.block)
                    .unwrap_or(0);
                if let Some(config) = &mut plan.config {
                    header.map_object(self.registry, std::rc::Rc::make_mut(config));
                    super::type_io::resolve_object_entities(
                        std::rc::Rc::make_mut(config),
                        &|position| self.logic.world.build_at(position).is_some(),
                        &|id| self.logic.units.units.contains_key(&id),
                    );
                }
                if plan
                    .config
                    .as_deref()
                    .is_some_and(|config| matches!(config, super::type_io::Object::Null))
                {
                    plan.config = None;
                }
                target.push_back(plan.into());
            }
        }
        let mut used = HashSet::new();
        let mut reassign = Vec::new();
        let amount = input.read_i32()?;
        for _ in 0..amount {
            let size = super::type_io::array_length(input.read_i32()?)?;
            let bytes = input.read_bytes(size)?;
            let mut chunk = Reads::new(bytes.as_slice());
            let saved_class = chunk.read_u8()?;
            let class = if let Some(name) = mapping.get(&(saved_class as i16)) {
                match self.class_named(name) {
                    Some(id) => id,
                    None => continue,
                }
            } else {
                saved_class
            };
            // EntityMapping.idMap is sparse; unregistered classes are skipped by the original reader.
            if !matches!(class, 10 | 13 | 14 | 15) && super::entity_schema::latest(class).is_err() {
                if matches!(class, 6 | 7 | 8 | 9 | 11 | 12 | 28 | 35 | 42) {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!("generated entity class {class} read provider is not implemented"),
                    ));
                }
                continue;
            }
            let id = chunk.read_i32()?;
            let entity = if matches!(class, 10 | 13 | 14 | 15) {
                DecodedEntity::World(world_entity_save::read_entity(
                    &mut chunk,
                    class,
                    id,
                    &mut self.logic.world,
                    &mut self.logic.weather,
                    &mut |kind, id| header.map_id(self.registry, kind, id),
                )?)
            } else {
                entity_group::next_id();
                entity_group::check_next_id(id);
                let mut random = std::mem::replace(&mut self.logic.world.rng, Rand::new(0));
                let result = EntityReader {
                    world: &self.logic.world,
                    units: &self.logic.units,
                    registry: self.registry,
                    header,
                    stances: self.stances,
                    random: &mut random,
                    time: self.logic.time.time,
                }
                .read_unit(&mut chunk, class, id);
                self.logic.world.rng = random;
                let (unit, controller) = result?;
                DecodedEntity::Unit(unit, controller)
            };
            if chunk.position() as usize != bytes.len() {
                return Err(invalid(format!(
                    "entity class {class} read length {} / {}",
                    chunk.position(),
                    bytes.len()
                )));
            }
            if used.insert(id) {
                self.install_entity(entity)?;
            } else {
                reassign.push(entity);
            }
        }
        for mut entity in reassign {
            entity.set_id(entity_group::next_id());
            self.install_entity(entity)?;
        }
        let mut ai = std::mem::take(&mut self.logic.units.ai);
        for id in self.logic.units.unit_group.copy() {
            ai.after_read_all(id, &self.logic.units);
        }
        self.logic.units.ai = ai;
        let mut processors = std::mem::take(&mut self.logic.world.processors);
        let result = processors.after_read_all(
            &self.logic.world,
            &self.logic.state.rules,
            &|kind, id| header.map_id(self.registry, kind, id),
            &|id| self.logic.units.units.contains_key(&id),
        );
        self.logic.world.processors = processors;
        result?;
        Ok(())
    }
    fn install_entity(&mut self, entity: DecodedEntity) -> io::Result<()> {
        match entity {
            DecodedEntity::World(entity) => {
                entity.install(&mut self.logic.world, &mut self.logic.weather)
            }
            DecodedEntity::Unit(unit, controller) => {
                if let Some(mut state) = controller {
                    state.set_unit(unit.id);
                    self.logic.units.ai.controllers.insert(unit.id, state);
                }
                self.logic
                    .units
                    .add_with_rng(unit, &mut self.logic.world.rng);
            }
        }
        Ok(())
    }
    fn class_named(&self, name: &str) -> Option<u8> {
        if let Some(id) = self.registry.id(ContentType::Unit, name) {
            return self
                .logic
                .units
                .unit_types
                .get(&id)
                .and_then(|unit| unit_class(unit).ok());
        }
        match name {
            "UnitEntity" => Some(3),
            "MechUnit" => Some(4),
            "PayloadUnit" => Some(5),
            "WaterMoveUnit" => Some(20),
            "LegsUnit" => Some(24),
            "BlockUnitUnit" => Some(2),
            "BuildingTetherPayloadUnit" => Some(36),
            "TimedKillUnit" => Some(39),
            "TankUnit" => Some(43),
            "ElevationMoveUnit" => Some(45),
            "CrawlUnit" => Some(46),
            "TargetDummyUnit" => Some(49),
            "UnitEntityLegacyAlpha" => Some(0),
            "UnitEntityLegacyBeta" => Some(30),
            "UnitEntityLegacyGamma" => Some(31),
            "UnitEntityLegacyMono" => Some(16),
            "UnitEntityLegacyPoly" => Some(18),
            "MechUnitLegacyNova" => Some(17),
            "MechUnitLegacyPulsar" => Some(19),
            "MechUnitLegacyQuasar" => Some(32),
            "LegsUnitLegacySpiroct" => Some(21),
            "LegsUnitLegacyArkyid" => Some(29),
            "LegsUnitLegacyToxopid" => Some(33),
            "PayloadUnitLegacyQuad" => Some(23),
            "PayloadUnitLegacyOct" => Some(26),
            "Fire" => Some(10),
            "Puddle" => Some(13),
            "WeatherState" => Some(14),
            "LaunchPayload" => Some(15),
            _ => None,
        }
    }
}
enum DecodedEntity {
    Unit(Unit, Option<crate::ai::types::ControllerState>),
    World(DecodedWorldEntity),
}
impl DecodedEntity {
    fn set_id(&mut self, id: EntityId) {
        match self {
            Self::Unit(unit, _) => unit.id = id,
            Self::World(entity) => entity.set_id(id),
        }
    }
}
impl<H: SaveRuntimeHooks> SaveBackend for SaveRuntime<'_, H> {
    fn load(&mut self, file: &Path) -> io::Result<SaveMeta> {
        match self.load_primary(file) {
            Ok(meta) => Ok(meta),
            Err(error) => {
                let backup = save_io::backup_file_for(file);
                if backup.exists() {
                    self.load_primary(&backup)
                } else {
                    Err(error)
                }
            }
        }
    }
    fn save(&mut self, file: &Path, options: &SaveOptions) -> io::Result<SaveMeta> {
        let exists = file.exists();
        let backup = save_io::backup_file_for(file);
        if exists {
            if backup.exists() {
                fs::remove_file(&backup)?;
            }
            fs::rename(file, &backup)?;
        }
        if let Err(error) = self.write(file, options) {
            if exists {
                if file.exists() {
                    fs::remove_file(file)?;
                }
                fs::rename(&backup, file)?;
            }
            return Err(error);
        }
        save_io::get_meta(
            &mut save_io::get_stream(file)?,
            self.registry,
            Some(self.maps),
        )
    }
    fn write(&mut self, file: &Path, options: &SaveOptions) -> io::Result<()> {
        let document = self.write_current_document(options)?;
        save_io::write_file(file, &document)
    }
}
