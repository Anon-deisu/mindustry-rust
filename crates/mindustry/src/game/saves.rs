// Source: core/src/mindustry/game/Saves.java
use super::{GameState, Gamemode, State};
use crate::{
    arc::{
        settings::{SettingValue, Settings},
        util::{TaskQueue, Time},
    },
    content::{ContentRegistry, Planets},
    ctype::ContentType,
    entities::application_tasks::ApplicationTask,
    io::{SaveMeta, SaveOptions, save_io},
    maps::Map,
    type_::{Planet, Sector, SectorId, SectorPreset},
};
use std::{
    cell::Cell,
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
};

/// The implementation must serialize and restore the canonical runtime, including entities/assets.
/// A retained SaveDocument is not a SaveBackend implementation.
pub trait SaveBackend {
    fn load(&mut self, file: &Path) -> io::Result<SaveMeta>;
    fn save(&mut self, file: &Path, options: &SaveOptions) -> io::Result<SaveMeta>;
    fn write(&mut self, file: &Path, options: &SaveOptions) -> io::Result<()>;
}
pub trait SavePreviewBackend {
    type Texture;
    fn loaded(&self, asset_path: &Path) -> bool;
    fn unload(&mut self, asset_path: &Path);
    fn save_preview(&mut self, png_path: &Path) -> io::Result<()>;
    fn load_preview(&mut self, asset_path: &Path);
    fn texture(&self, asset_path: &Path) -> Option<&Self::Texture>;
}

#[derive(Clone, Debug)]
pub struct SaveSlot {
    pub id: i32,
    pub file: PathBuf,
    pub requested_preview: bool,
    pub meta: Option<SaveMeta>,
}
impl SaveSlot {
    pub fn new(id: i32, file: PathBuf) -> Self {
        Self {
            id,
            file,
            requested_preview: false,
            meta: None,
        }
    }
    pub fn index(&self) -> &str {
        self.file.file_stem().unwrap().to_str().unwrap()
    }
    pub fn preview_file(&self, preview_directory: &Path) -> PathBuf {
        preview_directory.join(format!("save_slot_{}.png", self.index()))
    }
    pub fn load_preview_file(&self, preview_directory: &Path) -> PathBuf {
        preview_directory.join(format!("save_slot_{}.png.spreview", self.index()))
    }
    pub fn is_hidden(&self) -> bool {
        self.is_sector()
    }
    pub fn timestamp(&self) -> i64 {
        self.meta.as_ref().unwrap().timestamp
    }
    pub fn map(&self) -> Option<&Map> {
        self.meta.as_ref().unwrap().map.as_ref()
    }
    pub fn name<'a>(&self, settings: &'a Settings) -> &'a str {
        settings.get_string_or(&format!("save-{}-name", self.index()), "untitled")
    }
    pub fn set_name(&self, name: String, settings: &mut Settings) {
        settings.put(
            format!("save-{}-name", self.index()),
            SettingValue::String(name),
        );
    }
    pub fn mods(&self) -> &[String] {
        &self.meta.as_ref().unwrap().mods
    }
    pub fn sector(&self) -> Option<SectorId> {
        self.meta.as_ref().and_then(|meta| meta.rules.sector)
    }
    pub fn is_sector(&self) -> bool {
        self.sector().is_some()
    }
    pub fn mode(&self) -> Gamemode {
        self.meta.as_ref().unwrap().rules.mode()
    }
    pub fn build(&self) -> i32 {
        self.meta.as_ref().unwrap().build
    }
    pub fn wave(&self) -> i32 {
        self.meta.as_ref().unwrap().wave
    }
    pub fn is_autosave(&self, settings: &Settings) -> bool {
        settings.get_bool_or(&format!("save-{}-autosave", self.index()), true)
    }
    pub fn set_autosave(&self, enabled: bool, settings: &mut Settings) {
        settings.put(
            format!("save-{}-autosave", self.index()),
            SettingValue::Bool(enabled),
        );
    }
    pub fn has_external_assets(&self) -> bool {
        self.meta
            .as_ref()
            .unwrap()
            .tags
            .get("hasExternalAssets")
            .is_some_and(|value| value == "true")
    }
    pub fn missing_mods(&self, installed: &[String]) -> Vec<String> {
        self.mods()
            .iter()
            .filter(|name| !installed.contains(name))
            .cloned()
            .collect()
    }
    pub fn preview_texture<'a, P: SavePreviewBackend>(
        &mut self,
        directory: &Path,
        backend: &'a mut P,
    ) -> Option<&'a P::Texture> {
        if !self.preview_file(directory).exists() {
            return None;
        }
        let asset = self.load_preview_file(directory);
        if backend.loaded(&asset) {
            return backend.texture(&asset);
        }
        if !self.requested_preview {
            backend.load_preview(&asset);
            self.requested_preview = true;
        }
        None
    }
    pub fn play_time(&self, current: Option<i32>, total_playtime: i64) -> String {
        let millis = if current == Some(self.id) {
            total_playtime
        } else {
            self.meta.as_ref().unwrap().time_played
        };
        crate::arc::util::strings::format_millis(millis)
    }
}

#[derive(Debug, Default)]
pub struct SaveLoadReport {
    pub failures: Vec<(PathBuf, String)>,
    pub had_serpulo_remaps: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct SaveFrame {
    pub is_game: bool,
    pub is_paused: bool,
    pub game_over: bool,
    pub is_campaign: bool,
}
#[derive(Clone, Debug)]
pub struct SaveLoadRequest {
    pub id: i32,
    pub file: PathBuf,
}
#[derive(Clone, Debug)]
pub struct SaveWriteRequest {
    pub id: i32,
    pub file: PathBuf,
    previous_playtime: i64,
}
#[derive(Clone, Debug)]
pub enum SaveExportRequest {
    Copy {
        source: PathBuf,
        target: PathBuf,
    },
    Write {
        target: PathBuf,
        options: SaveOptions,
    },
}
impl From<&GameState> for SaveFrame {
    fn from(state: &GameState) -> Self {
        Self {
            is_game: state.is_game(),
            is_paused: state.is_paused(),
            game_over: state.game_over,
            is_campaign: state.is_campaign(),
        }
    }
}
pub struct Saves {
    saves: Vec<SaveSlot>,
    detached_slots: HashMap<i32, SaveSlot>,
    current: Option<i32>,
    last_sector_save: Option<i32>,
    saving: Rc<Cell<bool>>,
    time: f32,
    total_playtime: i64,
    last_timestamp: i64,
    next_id: i32,
    preview_queue: Vec<i32>,
    pub directory: PathBuf,
    pub preview_directory: PathBuf,
}
impl Saves {
    pub fn new(directory: PathBuf, preview_directory: PathBuf) -> Self {
        Self {
            saves: Vec::new(),
            detached_slots: HashMap::new(),
            current: None,
            last_sector_save: None,
            saving: Rc::new(Cell::new(false)),
            time: 0.0,
            total_playtime: 0,
            last_timestamp: 0,
            next_id: 0,
            preview_queue: Vec::new(),
            directory,
            preview_directory,
        }
    }
    pub fn state_changed(&mut self, to: State) {
        if to == State::Menu {
            self.total_playtime = 0;
            self.last_timestamp = 0;
            self.current = None;
        }
    }
    pub fn get_current(&self) -> Option<&SaveSlot> {
        self.current.map(|id| self.slot(id))
    }
    pub fn get_last_sector(&self) -> Option<&SaveSlot> {
        self.last_sector_save.map(|id| self.slot(id))
    }
    pub fn get_save_slots(&self) -> &[SaveSlot] {
        &self.saves
    }
    pub fn get_total_playtime(&self) -> i64 {
        self.total_playtime
    }
    pub fn reset_save(&mut self) {
        self.current = None;
    }
    pub fn is_saving(&self) -> bool {
        self.saving.get()
    }
    pub fn slot(&self, id: i32) -> &SaveSlot {
        self.saves
            .iter()
            .find(|slot| slot.id == id)
            .or_else(|| self.detached_slots.get(&id))
            .unwrap()
    }
    pub fn slot_mut(&mut self, id: i32) -> &mut SaveSlot {
        self.saves
            .iter_mut()
            .find(|slot| slot.id == id)
            .or_else(|| self.detached_slots.get_mut(&id))
            .unwrap()
    }
    fn allocate(&mut self, file: PathBuf) -> i32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.saves.push(SaveSlot::new(id, file));
        id
    }
    pub fn get_next_slot_file(&self) -> PathBuf {
        let mut index = 0;
        loop {
            let file = self.directory.join(format!("{index}.msav"));
            if !file.exists() {
                return file;
            }
            index += 1;
        }
    }
    pub fn get_sector_file(&self, sector: SectorId, registry: &ContentRegistry) -> PathBuf {
        self.directory.join(format!(
            "sector-{}-{}.msav",
            registry.name(ContentType::Planet, sector.planet).unwrap(),
            sector.id
        ))
    }
    pub fn load_slots(
        &mut self,
        registry: &ContentRegistry,
        maps: Option<&[Map]>,
        settings: &mut Settings,
        planets: &mut [Planet],
        presets: &[SectorPreset],
        blocks: &crate::world::BlockStore,
    ) -> io::Result<SaveLoadReport> {
        for slot in self.saves.drain(..) {
            self.detached_slots.insert(slot.id, slot);
        }
        let mut report = SaveLoadReport::default();
        let mut files = Vec::new();
        walk(&self.directory, &mut files)?;
        let files: Vec<_> = files
            .into_iter()
            .filter(|file| {
                !file
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .contains("backup")
                    && save_io::is_save_valid(file, registry, maps)
            })
            .collect();
        // Original loading uses the shared executor. Workers perform file IO;
        // Rules/Objectives are created only on their owning scene thread.
        let workers = std::thread::available_parallelism()?.get();
        let mut results = read_slot_meta_tags(&files, workers, false)
            .into_iter()
            .map(|tags| tags.and_then(|tags| save_io::meta_from_tags(tags, registry, maps)))
            .collect::<Vec<_>>();
        // SaveIO.getMeta(Fi) selects the backup after any primary getMeta
        // failure, including Rules/mods conversion after a successful raw read.
        let backup_indices = results
            .iter()
            .enumerate()
            .filter_map(|(index, result)| match result {
                Ok(_) => None,
                Err(error) => {
                    crate::arc::util::log::error!("[SaveIO] {error}");
                    Some(index)
                }
            })
            .collect::<Vec<_>>();
        let backup_files = backup_indices
            .iter()
            .map(|&index| files[index].clone())
            .collect::<Vec<_>>();
        for (index, tags) in
            backup_indices
                .into_iter()
                .zip(read_slot_meta_tags(&backup_files, workers, true))
        {
            results[index] = tags.and_then(|tags| save_io::meta_from_tags(tags, registry, maps));
        }
        // Preserve walk/submission order even when worker completion differs.
        for (file, result) in files.into_iter().zip(results) {
            match result {
                Ok(meta) => {
                    let id = self.allocate(file);
                    self.slot_mut(id).meta = Some(meta);
                }
                Err(error) => report.failures.push((file, error.to_string())),
            }
        }
        let old_ids = [
            27, 245, 244, 243, 242, 247, 246, 237, 150, 157, 138, 251, 103,
        ];
        let removals: Vec<_> = self
            .saves
            .iter()
            .filter(|slot| {
                slot.sector()
                    .is_some_and(|key| key.planet == Planets::SERPULO && old_ids.contains(&key.id))
                    && slot.build() < 157
                    && slot.build() > 146
            })
            .map(|slot| slot.id)
            .collect();
        for id in removals {
            let slot = self.slot(id);
            let key = slot.sector().unwrap();
            let name = registry.name(ContentType::Planet, key.planet).unwrap();
            planets[key.planet as usize].sectors[key.id as usize].clear_info(
                name,
                registry.count(ContentType::Item),
                settings,
                registry.block_reference(crate::content::Blocks::CORE_SHARD),
            );
            if let Err(error) = fs::remove_file(&slot.file) {
                report.failures.push((slot.file.clone(), error.to_string()));
            }
            self.saves.retain(|slot| slot.id != id);
        }
        self.last_sector_save = self
            .saves
            .iter()
            .find(|slot| {
                slot.is_sector()
                    && slot.name(settings) == settings.get_string_or("last-sector-save", "<none>")
            })
            .map(|slot| slot.id);
        struct Remap {
            slot: i32,
            source: SectorId,
            info: super::SectorInfo,
            temp: PathBuf,
            destination: SectorId,
            file: PathBuf,
        }
        let mut remaps = Vec::new();
        let mut remapped = HashSet::new();
        for index in 0..self.saves.len() {
            let slot = &self.saves[index];
            let Some(source) = slot.sector() else {
                continue;
            };
            let metadata = slot.meta.as_ref().unwrap();
            let target = if let Some(name) = metadata.tags.get("sectorPreset") {
                if name.is_empty() {
                    None
                } else {
                    registry
                        .id(ContentType::Sector, name)
                        .map(|id| &presets[id as usize])
                        .filter(|preset| preset.sector != Some(source) && preset.require_unlock)
                        .and_then(|preset| preset.sector)
                }
            } else {
                presets
                    .iter()
                    .find(|preset| {
                        preset.planet == Some(source.planet)
                            && preset.original_position == source.id
                    })
                    .filter(|preset| preset.sector != Some(source) && preset.require_unlock)
                    .and_then(|preset| preset.sector)
            };
            if let Some(destination) = target {
                let name = registry
                    .name(ContentType::Planet, destination.planet)
                    .unwrap();
                let file = self
                    .directory
                    .join(format!("sector-{name}-{}.msav", destination.id));
                if slot.file != file {
                    let preset = planets[destination.planet as usize].sectors[destination.id as usize]
                        .preset
                        .map_or("null", |id| presets[id as usize].name.as_str());
                    crate::arc::util::log::info!(
                        "Remapping sector: {} -> {} ({preset})", source.id, destination.id
                    );
                    let source_name = registry.name(ContentType::Planet, source.planet).unwrap();
                    let info = settings.get_json_with(
                        &format!("{source_name}-s-{}-info", source.id),
                        |value| super::SectorInfo::from_json(&value, registry),
                        || {
                            super::SectorInfo::new(
                                registry.count(ContentType::Item),
                                registry.block_reference(crate::content::Blocks::CORE_SHARD),
                            )
                        },
                    );
                    let temp = self
                        .directory
                        .join(format!("remap_{source_name}_{}.msav", source.id));
                    match fs::rename(&slot.file, &temp) {
                        Ok(()) => {
                            remaps.push(Remap {
                                slot: slot.id,
                                source,
                                info,
                                temp,
                                destination,
                                file,
                            });
                            remapped.insert(destination);
                        }
                        Err(error) => report.failures.push((
                            slot.file.clone(),
                            format!(
                                "Failed to move sector files when remapping: {} -> {}: {error}",
                                source.id, destination.id
                            ),
                        )),
                    }
                }
                planets[destination.planet as usize].sectors[destination.id as usize].save =
                    Some(slot.id);
                self.saves[index].meta.as_mut().unwrap().rules.sector = Some(destination);
            } else {
                let planet = &mut planets[source.planet as usize];
                let sector = &planet.sectors[source.id as usize];
                if let Some(previous) = sector.save {
                    let name = sector.name(planet, sector.preset.map(|id| &presets[id as usize]));
                    crate::arc::util::log::warn!(
                        "Sector {}#{} ({name}) has two corresponding saves: {} and {}",
                        planet.name, source.id, self.slot(previous).file.display(), slot.file.display()
                    );
                }
                planet.sectors[source.id as usize].save = Some(slot.id);
            }
        }
        for remap in remaps {
            if remap.source.planet == Planets::SERPULO {
                report.had_serpulo_remaps = true;
            }
            let name = registry
                .name(ContentType::Planet, remap.destination.planet)
                .unwrap();
            settings.put_json(
                &format!("{name}-s-{}-info", remap.destination.id),
                &remap
                    .info
                    .to_json(registry, blocks)
                    .map_err(io::Error::other)?,
            )?;
            let target = &mut planets[remap.destination.planet as usize].sectors
                [remap.destination.id as usize];
            target.load_info(name, settings, registry)?;
            target.save = Some(remap.slot);
            match fs::rename(&remap.temp, &remap.file) {
                Ok(()) => self.slot_mut(remap.slot).file = remap.file,
                Err(error) => report.failures.push((
                    remap.temp,
                    format!(
                        "Failed to move back sector files when remapping: {} -> {}: {error}",
                        remap.source.id, remap.destination.id
                    ),
                )),
            }
            if !remapped.contains(&remap.source) {
                let name = registry
                    .name(ContentType::Planet, remap.source.planet)
                    .unwrap();
                planets[remap.source.planet as usize].sectors[remap.source.id as usize].clear_info(
                    name,
                    registry.count(ContentType::Item),
                    settings,
                    registry.block_reference(crate::content::Blocks::CORE_SHARD),
                );
            }
        }
        Ok(report)
    }
    pub fn load_slot(&mut self, id: i32, backend: &mut impl SaveBackend) -> io::Result<()> {
        let request = self.prepare_slot_load(id);
        let meta = backend.load(&request.file)?;
        self.commit_slot_loaded(request.id, meta);
        Ok(())
    }
    pub fn prepare_slot_load(&self, id: i32) -> SaveLoadRequest {
        SaveLoadRequest {
            id,
            file: self.slot(id).file.clone(),
        }
    }
    /// The backend has finished its synchronous Reset/StateChange/SaveLoad events.
    pub fn commit_slot_loaded(&mut self, id: i32, meta: SaveMeta) {
        let playtime = meta.time_played;
        self.slot_mut(id).meta = Some(meta);
        self.current = Some(id);
        self.total_playtime = playtime;
        self.preview_queue.push(id);
    }
    pub fn save_slot(
        &mut self,
        id: i32,
        is_game: bool,
        backend: &mut impl SaveBackend,
    ) -> io::Result<()> {
        let request = self.prepare_slot_save(id);
        let meta = backend.save(&request.file, &SaveOptions::default())?;
        self.commit_slot_saved(request, meta, is_game);
        Ok(())
    }
    pub fn prepare_slot_save(&self, id: i32) -> SaveWriteRequest {
        SaveWriteRequest {
            id,
            file: self.slot(id).file.clone(),
            previous_playtime: self.total_playtime,
        }
    }
    /// `is_game` is read after backend events, not from the pre-save frame snapshot.
    pub fn commit_slot_saved(&mut self, request: SaveWriteRequest, meta: SaveMeta, is_game: bool) {
        self.slot_mut(request.id).meta = Some(meta);
        if is_game {
            self.current = Some(request.id);
        }
        self.total_playtime = request.previous_playtime;
        self.preview_queue.push(request.id);
    }
    pub fn save_sector(
        &mut self,
        sector: &mut Sector,
        is_game: bool,
        settings: &mut Settings,
        backend: &mut impl SaveBackend,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        let id = self.prepare_sector_save(sector, settings, registry);
        self.save_slot(id, is_game, backend)?;
        self.commit_sector_save(id, settings);
        Ok(())
    }
    /// Allocation/name/autosave happen before SaveSlot.save in the source.
    pub fn prepare_sector_save(
        &mut self,
        sector: &mut Sector,
        settings: &mut Settings,
        registry: &ContentRegistry,
    ) -> i32 {
        let id = match sector.save {
            Some(id) => id,
            None => {
                let id = self.allocate(self.get_sector_file(sector.key, registry));
                self.slot(id)
                    .set_name(self.slot(id).index().to_owned(), settings);
                sector.save = Some(id);
                id
            }
        };
        self.slot(id).set_autosave(true, settings);
        id
    }
    /// Called only after save_slot succeeds and its backend borrow has ended.
    pub fn commit_sector_save(&mut self, id: i32, settings: &mut Settings) {
        self.last_sector_save = Some(id);
        settings.put(
            "last-sector-save",
            SettingValue::String(self.slot(id).name(settings).to_owned()),
        );
    }
    pub fn add_save(
        &mut self,
        name: String,
        is_game: bool,
        settings: &mut Settings,
        backend: &mut impl SaveBackend,
    ) -> io::Result<i32> {
        let id = self.prepare_add_save(name, settings);
        self.save_slot(id, is_game, backend)?;
        Ok(id)
    }
    /// The source retains the newly registered slot if its following save fails.
    pub fn prepare_add_save(&mut self, name: String, settings: &mut Settings) -> i32 {
        let id = self.allocate(self.get_next_slot_file());
        self.slot(id).set_name(name, settings);
        id
    }
    pub fn import_save(
        &mut self,
        from: &Path,
        settings: &mut Settings,
        registry: &ContentRegistry,
        maps: Option<&[Map]>,
    ) -> io::Result<i32> {
        let target = self.get_next_slot_file();
        let mut slot = SaveSlot::new(self.next_id, target.clone());
        fs::copy(from, &target)?;
        let preview = slot.preview_file(&self.preview_directory);
        if preview.exists() {
            slot.requested_preview = false;
            // Fi.delete returns a boolean; importFile does not branch on it.
            let _ = fs::remove_file(preview);
        }
        slot.set_name(
            from.file_stem().unwrap().to_string_lossy().into_owned(),
            settings,
        );
        let id = slot.id;
        self.next_id = self.next_id.wrapping_add(1);
        self.saves.push(slot);
        self.slot_mut(id).meta = Some(read_meta(&target, registry, maps)?);
        self.current = Some(id);
        Ok(id)
    }
    pub fn export_file(
        &self,
        id: i32,
        target: &Path,
        backend: &mut impl SaveBackend,
    ) -> io::Result<()> {
        match self.prepare_export(id, target) {
            SaveExportRequest::Write { target, options } => backend.write(&target, &options),
            SaveExportRequest::Copy { source, target } => fs::copy(source, target).map(|_| ()),
        }
    }
    pub fn prepare_export(&self, id: i32, target: &Path) -> SaveExportRequest {
        let slot = self.slot(id);
        if self.current == Some(id) && slot.has_external_assets() {
            SaveExportRequest::Write {
                target: target.to_owned(),
                options: SaveOptions {
                    embed_assets: true,
                    ..SaveOptions::default()
                },
            }
        } else {
            SaveExportRequest::Copy {
                source: slot.file.clone(),
                target: target.to_owned(),
            }
        }
    }
    pub fn delete(&mut self, id: i32, previews: &mut impl SavePreviewBackend) -> io::Result<()> {
        let slot = self.slot(id);
        let backup = save_io::backup_file_for(&slot.file);
        if backup.exists() {
            // SaveSlot.delete ignores Fi.delete's boolean, then detaches the slot.
            let _ = fs::remove_file(backup);
        }
        let _ = fs::remove_file(&slot.file);
        let asset = slot.load_preview_file(&self.preview_directory);
        let index = self.saves.iter().position(|slot| slot.id == id).unwrap();
        let slot = self.saves.remove(index);
        self.detached_slots.insert(id, slot);
        if self.current == Some(id) {
            self.current = None;
        }
        if previews.loaded(&asset) {
            previews.unload(&asset);
        }
        Ok(())
    }
    pub fn delete_all(&mut self, previews: &mut impl SavePreviewBackend) -> io::Result<()> {
        let ids: Vec<_> = self
            .saves
            .iter()
            .filter(|slot| !slot.is_sector())
            .map(|slot| slot.id)
            .collect();
        for id in ids {
            self.delete(id, previews)?;
        }
        Ok(())
    }
    pub fn flush_previews(&mut self, previews: &mut impl SavePreviewBackend) -> io::Result<()> {
        let mut first_error = None;
        for id in std::mem::take(&mut self.preview_queue) {
            let slot = self.slot(id);
            let asset = slot.load_preview_file(&self.preview_directory);
            if previews.loaded(&asset) {
                previews.unload(&asset);
            }
            match previews.save_preview(&slot.preview_file(&self.preview_directory)) {
                Ok(()) => self.slot_mut(id).requested_preview = false,
                Err(error) => {
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
        }
        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
    /// The first Saves.update phase. Apply its returned delta to the canonical
    /// planet's CampaignStats before constructing the backend for autosaving.
    pub fn update_playtime(
        &mut self,
        now_ms: i64,
        state: SaveFrame,
        scene_has_dialog: bool,
    ) -> i64 {
        let mut change = 0;
        if self.current.is_some() && state.is_game && !(state.is_paused && scene_has_dialog) {
            if self.last_timestamp != 0 {
                change = now_ms.wrapping_sub(self.last_timestamp);
                self.total_playtime = self.total_playtime.wrapping_add(change);
            }
            self.last_timestamp = now_ms;
        }
        if state.is_campaign { change } else { 0 }
    }
    /// The second Saves.update phase. The source logs an autosave failure and
    /// still schedules the saving indicator to clear; it does not abort the frame.
    pub fn update_autosave(
        &mut self,
        delta: f32,
        app: &TaskQueue<ApplicationTask>,
        state: SaveFrame,
        settings: &Settings,
        disable_save: bool,
        backend: &mut impl SaveBackend,
    ) -> Option<io::Error> {
        let autosave = self
            .current
            .is_some_and(|id| self.slot(id).is_autosave(settings));
        self.update_autosave_values(
            delta,
            app,
            state,
            autosave,
            settings.get_int("saveinterval"),
            disable_save,
            backend,
        )
    }
    /// Settings values are read before borrowing a backend whose real hooks use Settings.
    pub fn update_autosave_values(
        &mut self,
        delta: f32,
        app: &TaskQueue<ApplicationTask>,
        state: SaveFrame,
        autosave: bool,
        save_interval: i32,
        disable_save: bool,
        backend: &mut impl SaveBackend,
    ) -> Option<io::Error> {
        let request = self.begin_autosave(delta, state, autosave, save_interval, disable_save)?;
        let result = backend.save(&request.file, &SaveOptions::default());
        self.finish_autosave(request, result, state.is_game, app)
    }
    /// Releases Saves before the actual backend can synchronously dispatch Reset/StateChange.
    pub fn begin_autosave(
        &mut self,
        delta: f32,
        state: SaveFrame,
        autosave: bool,
        save_interval: i32,
        disable_save: bool,
    ) -> Option<SaveWriteRequest> {
        let eligible = state.is_game && !state.game_over && self.current.is_some() && autosave;
        if eligible {
            self.time += delta;
            if self.time > save_interval.wrapping_mul(60) as f32 && !disable_save {
                self.saving.set(true);
                return Some(self.prepare_slot_save(self.current.unwrap()));
            }
        } else {
            self.time = 0.0;
        }
        None
    }
    /// Saves.update schedules the indicator reset after IO, even on failure.
    pub fn finish_autosave(
        &mut self,
        request: SaveWriteRequest,
        result: io::Result<SaveMeta>,
        is_game: bool,
        app: &TaskQueue<ApplicationTask>,
    ) -> Option<io::Error> {
        let error = match result {
            Ok(meta) => {
                self.commit_slot_saved(request, meta, is_game);
                None
            }
            Err(error) => Some(error),
        };
        let saving = self.saving.clone();
        Time::run_task(
            app,
            3.0,
            ApplicationTask::Runnable(Rc::new(move || saving.set(false))),
        );
        self.time = 0.0;
        error
    }
}
fn walk(directory: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    if !directory.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            walk(&entry.path(), files)?;
        } else {
            files.push(entry.path());
        }
    }
    Ok(())
}
fn read_slot_meta_tags(
    files: &[PathBuf],
    workers: usize,
    backup: bool,
) -> Vec<io::Result<BTreeMap<String, String>>> {
    let chunks = files.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let handles = files
            .chunks(chunks)
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|path| {
                            let stream = if backup {
                                save_io::get_backup_stream(path)
                            } else {
                                save_io::get_stream(path)
                            };
                            stream.and_then(|mut input| save_io::read_meta_tags(&mut input))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap())
            .collect()
    })
}

fn read_meta(
    path: &Path,
    registry: &ContentRegistry,
    maps: Option<&[Map]>,
) -> io::Result<SaveMeta> {
    save_io::get_meta_file(path, registry, maps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn timer_clears_failed_autosave_only_when_app_runs_the_callback() {
        let app = TaskQueue::new();
        let mut saves = Saves::new(PathBuf::new(), PathBuf::new());
        saves.current = Some(saves.allocate("slot.msav".into()));
        let frame = SaveFrame {
            is_game: true,
            game_over: false,
            is_paused: false,
            is_campaign: false,
        };
        let request = saves.begin_autosave(61.0, frame, true, 1, false).unwrap();
        let failed = Err(io::Error::other("save failed"));
        assert!(saves.finish_autosave(request, failed, true, &app).is_some());
        saves.state_changed(State::Menu);
        saves.update_playtime(i64::MAX, frame, false);
        let limit = Instant::now() + Duration::from_secs(2);
        while app.size() == 0 {
            assert!(
                Instant::now() < limit,
                "Timer did not post the save callback"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(saves.is_saving());
        app.run(|task| match task {
            ApplicationTask::Runnable(run) => run(),
            _ => unreachable!(),
        });
        assert!(!saves.is_saving());
    }
}
