// Source: core/src/mindustry/ui/dialogs/EditorMapsDialog.java
// Source: core/src/mindustry/maps/Maps.java (createNewPreview/removeMap)
use mindustry::{
    graphics::draw::RegionSource,
    ui::{dialogs::editor_maps_dialog::EditorMapsCommand, file_chooser::FileChooser},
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
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            EditorMapsCommand::ViewWorkshop(path) => {
                let map = self
                    .ui
                    .custom
                    .list
                    .maps
                    .iter()
                    .find(|map| map.file == path)
                    .unwrap();
                self.view_workshop_listing(crate::steam_workshop::WorkshopItem::Map(map.clone()))?;
            }
            EditorMapsCommand::ConfirmImport {
                source,
                conflict,
                show_after_import,
            } => {
                let result = (|| {
                    self.remove_editor_catalog_map(&conflict)?;
                    self.import_editor_catalog_map(&source, show_after_import)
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
        self.logic.state.rules = mindustry::game::Rules::default();
        self.ui.editor.begin_edit(&mut self.logic.world);
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.editor_presence_shown();
        self.ui.editor.editor.tags.insert("name".into(), name);
        self.fire_native_ui_event(&mut mindustry::game::event_type::MapMakeEvent)?;
        self.map_render_dirty = true;
        Ok(())
    }

    pub(super) fn open_editor_map_file(&mut self, path: &Path) -> Result<(), Box<dyn Error>> {
        let map = mindustry::io::map_io::create_map(path, true, self.version.build)?;
        self.load_editor_map_document(&map)?;
        self.ui.editor.show();
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.editor_presence_shown();
        Ok(())
    }

    pub(super) fn load_editor_map_document(&mut self, map: &mindustry::maps::Map) -> io::Result<()> {
        let stone = self.logic.world.block_ref(mindustry::content::Blocks::STONE);
        self.ui.editor.editor.begin_edit_map(
            map,
            stone,
            self.ui.menu.platform.steam,
        );
        // MapEditor.Context creates EditorTiles but keeps WorldContext.isMap() false.
        let loaded = self.with_save_runtime(|runtime| runtime.load_editor_file(&map.file));
        self.ui.editor.editor.end_load();
        loaded?;
        self.ui.editor.editor.resize_renderer(&mut self.logic.world);
        let added = self
            .logic
            .state
            .data
            .borrow()
            .patcher
            .added_content()
            .to_vec();
        self.load_editor_content_regions(&added)?;
        self.ui.editor.rebuild_block_selection();
        self.map_render_dirty = true;
        Ok(())
    }

    pub(super) fn try_import_editor_catalog_map(
        &mut self,
        path: &Path,
        show_after_import: bool,
    ) -> Result<(), Box<dyn Error>> {
        if mindustry::io::map_io::is_image(path) {
            self.ui.show_error_message("@editor.errorimage");
            return Ok(());
        }
        let map = mindustry::io::map_io::create_map(path, true, self.version.build)?;
        let name = match map.tags.get("name") {
            Some(name) => name.clone(),
            None => {
                let mut number = 0;
                loop {
                    let candidate = format!("unknown{number}");
                    number += 1;
                    if !self
                        .ui
                        .custom
                        .list
                        .maps
                        .iter()
                        .any(|map| map.name() == candidate)
                    {
                        break format!("unknown{number}");
                    }
                }
            }
        };
        let conflict = self
            .ui
            .custom
            .list
            .maps
            .iter()
            .find(|existing| existing.name_equals_ignore_case(&name));
        if let Some(conflict) = conflict {
            if !conflict.custom {
                self.ui
                    .show_info(self.ui.bundle.format("editor.import.exists", &[&name]));
            } else {
                self.ui.editor_maps.show_import_conflict(
                    path.to_owned(),
                    conflict.clone(),
                    map.name().to_owned(),
                    show_after_import,
                );
            }
        } else {
            self.import_editor_catalog_map(path, show_after_import)?;
        }
        Ok(())
    }

    fn import_editor_catalog_map(
        &mut self,
        source: &Path,
        show_after_import: bool,
    ) -> Result<(), Box<dyn Error>> {
        let data = self.ui.settings.settings.get_data_directory();
        let imported = mindustry::maps::maps::import_map(
            &mut self.ui.custom.list.maps,
            source,
            &data.join("maps"),
            &self.logic.world,
            &self.content,
            self.version.build,
        )?;
        let selected = show_after_import.then(|| imported.map.clone());
        let reference = imported.map.reference();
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
                    crate::native_log::error!("[Maps] {error}");
                }
            })?;
        self.refresh_editor_maps();
        self.ui.editor_maps.list.show();
        if let Some(map) = selected {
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

    pub(super) fn show_editor_map_error(&mut self, error: &dyn Error) {
        crate::native_log::error!("[Maps] {error}");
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
