// Source: core/src/mindustry/ui/dialogs/EditorMapsDialog.java
// Source: core/src/mindustry/maps/Maps.java (createNewPreview/removeMap)
use mindustry::{
    core::Version,
    graphics::draw::RegionSource,
    ui::{
        dialogs::editor_maps_dialog::{EditorMapImportSuccess, EditorMapsCommand},
        file_chooser::FileChooser,
    },
};
use std::{error::Error, io, path::Path};

impl super::Application {
    pub(super) fn show_editor_maps(&mut self) -> Result<(), Box<dyn Error>> {
        self.prepare_editor_map_previews()?;
        self.refresh_editor_maps();
        self.ui.editor_maps.steam = self.ui.menu.platform.steam;
        self.ui.editor_maps.show();
        Ok(())
    }

    fn refresh_editor_maps(&mut self) {
        let maps = std::mem::take(&mut self.ui.custom.list.maps);
        self.ui.custom.list.set_maps(maps);
        let source = &self.ui.custom.list;
        let target = &mut self.ui.editor_maps.list;
        target.set_maps(source.maps.clone());
        target.previews = source.previews.clone();
        target.mod_names = source.mod_names.clone();
        target.map_planets = source.map_planets.clone();
        target.available_planets = source.available_planets.clone();
        target.settings = source.settings.clone();
    }

    pub(super) fn editor_maps_command(
        &mut self,
        command: EditorMapsCommand,
    ) -> Result<(), Box<dyn Error>> {
        use super::ui_actions::{EditorLoadTask, NativeUiFileRequest};
        match command {
            EditorMapsCommand::NewMap(name) => {
                if self
                    .ui
                    .custom
                    .list
                    .maps
                    .iter()
                    .any(|map| map.name() == name)
                {
                    self.ui.show_error_message("@editor.exists");
                } else {
                    self.schedule_editor_load(EditorLoadTask::NewMap(name));
                }
                self.ui.editor_maps.close_name_prompt();
            }
            EditorMapsCommand::Import => {
                let request = FileChooser::open(["msav"]).submit_multi(&self.ui.bundle)?;
                self.queue_native_ui_file(request, NativeUiFileRequest::EditorMapsImport)?;
            }
            EditorMapsCommand::Open(path) => {
                // MapEditorDialog.beginEditMap schedules UI.loadAnd; the parent
                // and its map-info child hide immediately after scheduling.
                self.schedule_editor_load(EditorLoadTask::OpenMap(path));
                self.ui.editor_maps.hide();
            }
            EditorMapsCommand::Delete(map) => {
                self.remove_editor_catalog_map(&map)?;
                self.ui.editor_maps.close_map_info();
                self.refresh_editor_maps();
                self.ui.editor_maps.list.show();
            }
            EditorMapsCommand::ViewWorkshop(path) => {
                let map = self
                    .ui
                    .custom
                    .list
                    .maps
                    .iter()
                    .find(|map| map.file == path)
                    .unwrap();
                self.services.open_uri(&format!(
                    "https://steamcommunity.com/sharedfiles/filedetails/?id={}",
                    map.tags["steamid"],
                ))?;
            }
            EditorMapsCommand::ConfirmImport { source, conflict, success } => {
                let result = (|| {
                    self.remove_editor_catalog_map(&conflict)?;
                    self.import_editor_catalog_map(&source, success)
                })();
                if let Err(error) = result {
                    self.show_editor_map_error(error.as_ref());
                }
            }
            EditorMapsCommand::TextField(_) => {
                unreachable!("Editor map text commands use the native text dispatcher")
            }
        }
        Ok(())
    }

    pub(super) fn make_editor_map(&mut self, name: String) -> Result<(), Box<dyn Error>> {
        self.ui.editor_maps.hide();
        self.reset_logic()?;
        self.logic.state.rules = mindustry::game::RulesRef::default();
        self.logic.units.rules = self.logic.state.rules.clone();
        self.logic.world.processors.rules = self.logic.state.rules.clone();
        self.ui.editor.begin_edit(&mut self.logic.world);
        self.ui.editor.editor.tags.insert("name".into(), name);
        self.fire_native_ui_event(&mut mindustry::game::event_type::MapMakeEvent::new())?;
        self.map_render_dirty = true;
        Ok(())
    }

    pub(super) fn open_editor_map_file(&mut self, path: &Path) -> Result<(), Box<dyn Error>> {
        let map = mindustry::io::map_io::create_map(path, true, Version::current().build)?;
        self.load_editor_source(map)?;
        self.ui.editor.show();
        Ok(())
    }

    pub(super) fn load_editor_source(&mut self, map: mindustry::maps::Map) -> io::Result<()> {
        let source = mindustry::io::map_io::EditorMap {
            selected: &map,
            steam: self.ui.menu.platform.steam,
        };
        self.with_editor_simulation(|editor, logic, services| {
            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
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
            let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
            editor.begin_edit_map(
                &mut logic.world,
                source,
                &mut logic.combat,
                &mut access,
                &mut frame,
            )
        })?;
        self.with_save_runtime(|runtime| mindustry::io::map_io::read_editor_map(source, runtime))?;
        self.ui.editor.editor.finish_edit_map(&self.logic.world);
        self.map_render_dirty = true;
        Ok(())
    }

    /// ClientLauncher.handleFileImport's map branch. Only successful imports
    /// open map information; an overwrite retains that continuation until OK.
    pub(super) fn import_and_show_editor_catalog_map(
        &mut self,
        path: &Path,
    ) -> Result<(), Box<dyn Error>> {
        if !self.ui.editor_maps.list.shown {
            self.show_editor_maps()?;
        }
        if let Err(error) = self.try_import_editor_catalog_map_with_success(
            path,
            Some(EditorMapImportSuccess::ShowMap),
        ) {
            self.show_editor_map_error(error.as_ref());
        }
        Ok(())
    }

    pub(super) fn try_import_editor_catalog_map(
        &mut self,
        path: &Path,
    ) -> Result<(), Box<dyn Error>> {
        self.try_import_editor_catalog_map_with_success(path, None)
    }

    fn try_import_editor_catalog_map_with_success(
        &mut self,
        path: &Path,
        success: Option<EditorMapImportSuccess>,
    ) -> Result<(), Box<dyn Error>> {
        if mindustry::io::map_io::is_image(path) {
            self.ui.show_error_message("@editor.errorimage");
            return Ok(());
        }
        let mut map = mindustry::io::map_io::create_map(path, true, Version::current().build)?;
        let maps = &self.ui.custom.list.maps;
        let unknown = self.ui.bundle.resolve("@unknown");
        // ObjectMap.get(key, supplier) inserts the result in the inspected map.
        // The prompt reads that name, while Maps.importMap reads the file again.
        let name = map.tags.entry("name".into()).or_insert_with(|| {
            let mut number = 0;
            loop {
                let candidate = format!("unknown{number}");
                number += 1;
                if !maps.iter().any(|map| map.tag("name", unknown) == candidate) {
                    break format!("unknown{number}");
                }
            }
        });
        let conflict = maps.iter().find(|existing| {
            names_equal_ignore_case(existing.tag("name", unknown), name)
        });
        if let Some(conflict) = conflict {
            if !conflict.custom {
                self.ui
                    .show_info(self.ui.bundle.format("editor.import.exists", &[name.as_str()]));
            } else {
                self.ui.editor_maps.show_import_conflict(
                    path.to_owned(),
                    conflict.clone(),
                    map.tag("name", unknown).to_owned(),
                    success,
                );
            }
        } else {
            self.import_editor_catalog_map(path, success)?;
        }
        Ok(())
    }

    fn import_editor_catalog_map(
        &mut self,
        source: &Path,
        success: Option<EditorMapImportSuccess>,
    ) -> Result<(), Box<dyn Error>> {
        use mindustry::maps::maps::{ImportedMap, find_file, remove_map};

        let data = self.ui.settings.settings.get_data_directory();
        // Maps.importMap sorts before createNewPreview. The desktop preview needs
        // the simulation owners for Building.init and readAll on the cached tile.
        let directory = data.join("maps");
        let destination = find_file(&directory, &source.file_name().unwrap().to_string_lossy());
        std::fs::create_dir_all(&directory)?;
        std::fs::copy(source, &destination)?;
        let map = mindustry::io::map_io::create_map(&destination, true, Version::current().build)?;
        let reference = map.reference();
        let maps = &mut self.ui.custom.list.maps;
        maps.push(map);
        maps.sort_by(mindustry::maps::Map::compare_to);
        let index = maps.iter().position(|map| map.reference() == reference).unwrap();
        let preview = match self.generate_editor_preview(index) {
            Ok(image) => image,
            Err(error) => {
                remove_map(&mut self.ui.custom.list.maps, &reference)?;
                return Err(error.into());
            }
        };
        let imported = ImportedMap { map: self.ui.custom.list.maps[index].clone(), preview };
        let name = format!("map-preview:{}", reference.object_id());
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        if let Err(error) = renderer.register_nearest_rgba(
            &name,
            imported.preview.width,
            imported.preview.height,
            &imported.preview.pixels,
        ) {
            mindustry::maps::maps::remove_map(&mut self.ui.custom.list.maps, &reference)?;
            return Err(error);
        }
        self.ui
            .custom
            .list
            .previews
            .insert(reference, RegionSource::region(renderer, &name));
        // Map::clone retains the registered Map identity; never re-read the
        // source file or register another map to construct the success result.
        let map = imported.map.clone();
        // The source queues PNG/cache persistence on mainExecutor after the
        // synchronous decoding and Texture upload have registered the map.
        std::thread::Builder::new()
            .name("Mindustry map preview".into())
            .spawn(move || {
                let result = (|| -> Result<(), Box<dyn Error>> {
                    let previews = data.join("previews");
                    std::fs::create_dir_all(&previews)?;
                    image::save_buffer(
                        imported.map.preview_file(&previews),
                        &imported.preview.pixels,
                        imported.preview.width,
                        imported.preview.height,
                        image::ColorType::Rgba8,
                    )?;
                    let mut output = std::fs::File::create(imported.map.cache_file(&previews))?;
                    mindustry::maps::maps::write_cache(&imported.map, &mut output)?;
                    Ok(())
                })();
                if let Err(error) = result {
                    eprintln!("[Maps] {error}");
                }
            })?;
        self.refresh_editor_maps();
        self.ui.editor_maps.list.show();
        if let Some(EditorMapImportSuccess::ShowMap) = success {
            self.ui.editor_maps.show_map(map);
        }
        Ok(())
    }

    pub(super) fn dispose_editor_map_preview(&mut self, map: &mindustry::maps::map::MapRef) {
        if let Some(region) = self.ui.custom.list.previews.remove(map) {
            self.native
                .as_mut()
                .unwrap()
                .renderer
                .dispose_map_preview_texture(&region.name);
        }
        self.ui.editor_maps.list.previews.remove(map);
    }

    fn remove_editor_catalog_map(&mut self, map: &mindustry::maps::map::MapRef) -> io::Result<()> {
        self.dispose_editor_map_preview(map);
        mindustry::maps::maps::remove_map(&mut self.ui.custom.list.maps, map)?;
        Ok(())
    }

    pub(super) fn show_editor_map_error(&mut self, error: &(dyn Error + 'static)) {
        eprintln!("[Maps] {error}");
        let message = error.to_string();
        if message == "Outdated legacy map format" {
            self.ui.show_error_message("@editor.errornot");
        } else if message.contains("Incorrect header!") {
            self.ui.show_error_message("@editor.errorheader");
        } else {
            self.ui.show_exception("@editor.errorload", error);
        }
    }
}

fn names_equal_ignore_case(left: &str, right: &str) -> bool {
    // String.equalsIgnoreCase uses single-character case mappings, not Unicode
    // full-fold expansions: a sharp-s is not the two characters "ss".
    let fold = |value: char| {
        let mut upper = value.to_uppercase();
        let first = upper.next().unwrap();
        let upper = if upper.next().is_none() { first } else { value };
        upper.to_lowercase().next().unwrap()
    };
    left.encode_utf16().count() == right.encode_utf16().count()
        && left.chars().map(fold).eq(right.chars().map(fold))
}
