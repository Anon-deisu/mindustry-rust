// Sources: maps/Maps.java (loadPreviews/createAllPreviews/createNewPreview),
// maps/MapPreviewLoader.java, io/MapIO.java (generatePreview).
use mindustry::{
    graphics::{draw::RegionSource, unit_icons::RgbaImage},
    maps::Map,
};
use std::{
    error::Error,
    fs::File,
    path::{Path, PathBuf},
};

impl super::Application {
    /// Maps.saveMap generates the saved preview from the same live Tiles.
    /// The metadata cache is synchronous here; only the PNG write is queued.
    pub(super) fn publish_editor_saved_map_preview(
        &mut self,
        map: &Map,
        replaced: Option<&mindustry::maps::map::MapRef>,
    ) -> Result<(), Box<dyn Error>> {
        let directory = self
            .ui
            .settings
            .settings
            .get_data_directory()
            .join("previews");
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        if let Some(replaced) = replaced {
            renderer.unload_map_preview_cache(replaced);
        }
        let image =
            mindustry::io::map_io::generate_preview_tiles(&self.logic.world, &self.logic.units);
        std::fs::create_dir_all(&directory)?;
        mindustry::maps::maps::write_cache(map, &mut File::create(map.cache_file(&directory))?)?;
        let reference = map.reference();
        let name = format!("map-preview:{}", reference.object_id());
        renderer.register_nearest_rgba(&name, image.width, image.height, &image.pixels)?;
        self.ui
            .custom
            .list
            .previews
            .insert(reference, RegionSource::region(renderer, &name));
        let preview_file = map.preview_file(&directory);
        std::thread::Builder::new()
            .name("Mindustry saved map preview".into())
            .spawn(move || {
                let result = image::save_buffer(
                    &preview_file,
                    &image.pixels,
                    image.width,
                    image.height,
                    image::ColorType::Rgba8,
                );
                if let Err(error) = result {
                    eprintln!("[Maps] {}: {error}", preview_file.display());
                }
            })?;
        Ok(())
    }

    pub(super) fn generate_editor_preview(&mut self, index: usize) -> std::io::Result<RgbaImage> {
        // with_simulation borrows the catalog. The cloned Map keeps its identity,
        // and generatePreview writes only the two cache attributes.
        let mut source = self.ui.custom.list.maps[index].clone();
        let result = self.with_simulation(|logic, services| {
            mindustry::io::map_io::generate_preview_runtime(&mut source, logic, services)
        });
        let map = &mut self.ui.custom.list.maps[index];
        map.spawns = source.spawns;
        map.teams = source.teams;
        result
    }

    /// Resolve each original Map independently. A corrupt preview/map cannot
    /// abort preparation of the remaining catalog entries.
    pub(super) fn prepare_editor_map_previews(&mut self) -> Result<(), Box<dyn Error>> {
        let directory = self
            .ui
            .settings
            .settings
            .get_data_directory()
            .join("previews");
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        let list = &mut self.ui.custom.list;
        let mut regenerate = Vec::new();

        // Maps.loadPreviews: first load cached textures and their attributes;
        // queue identity once when either stage requests preview regeneration.
        for (index, map) in list.maps.iter_mut().enumerate() {
            let reference = map.reference();
            if list.previews.contains_key(&reference) {
                continue;
            }
            let preview_file = map.preview_file(&directory);
            let mut queued = false;
            if preview_file.exists() {
                let name = format!("map-preview-cache:{}", reference.object_id());
                let texture = match renderer.load_map_preview_texture(&name, &preview_file) {
                    Ok(texture) => texture,
                    Err(error) => {
                        eprintln!("[MapPreviewLoader] {}: {error}", preview_file.display());
                        queued = true;
                        // Original loadSync retries the AssetDescriptor Fi,
                        // preview.png.msav, NOT the source map file.
                        let descriptor = PathBuf::from(format!("{}.msav", preview_file.display()));
                        match renderer.load_map_preview_texture(&name, &descriptor) {
                            Ok(texture) => texture,
                            Err(error) => {
                                eprintln!("[MapPreviewLoader] {}: {error}", descriptor.display());
                                renderer.load_map_preview_texture(
                                    &name,
                                    &self.config.assets.join("sprites/error.png"),
                                )?
                            }
                        }
                    }
                };
                list.previews.insert(reference.clone(), texture);
                let cache_result = File::open(map.cache_file(&directory))
                    .and_then(|mut input| mindustry::maps::maps::read_cache(map, &mut input));
                if let Err(error) = cache_result {
                    eprintln!("[Maps] {}: {error}", map.cache_file(&directory).display());
                    queued = true;
                }
            } else {
                queued = true;
            }
            if queued {
                regenerate.push((index, reference));
            }
        }

        let mut failed = Vec::new();
        for (index, reference) in regenerate {
            let result = (|| -> Result<(), Box<dyn Error>> {
                let image = self.generate_editor_preview(index)?;
                let renderer = &mut self.native.as_mut().unwrap().renderer;
                let list = &mut self.ui.custom.list;
                let name = format!("map-preview:{}", reference.object_id());
                renderer.register_nearest_rgba(&name, image.width, image.height, &image.pixels)?;
                list.previews
                    .insert(reference.clone(), RegionSource::region(renderer, &name));
                queue_preview_write(&list.maps[index], &directory, image)?;
                Ok(())
            })();
            if let Err(error) = result {
                // createAllPreviews posts this texture assignment; complete all
                // synchronous generations before applying the failed-map list.
                failed.push(reference);
                eprintln!(
                    "[Maps] Failed to generate preview for {}: {error}",
                    self.ui.custom.list.maps[index].file.display()
                );
            }
        }
        for reference in failed {
            let renderer = &mut self.native.as_mut().unwrap().renderer;
            self.ui.custom.list.previews.insert(reference, renderer.map_preview_error_region());
        }
        Ok(())
    }
}

fn queue_preview_write(
    map: &Map,
    directory: &Path,
    image: RgbaImage,
) -> Result<(), Box<dyn Error>> {
    let preview_file = map.preview_file(directory);
    let cache_file = map.cache_file(directory);
    let mut metadata = Vec::new();
    mindustry::maps::maps::write_cache(map, &mut metadata)?;
    // Only owned pixel/byte outputs cross the IO-worker boundary; no World,
    // runtime content, or independently writable Map body is copied.
    std::thread::Builder::new()
        .name("Mindustry map preview".into())
        .spawn(move || {
            let result = (|| -> Result<(), Box<dyn Error>> {
                std::fs::create_dir_all(preview_file.parent().unwrap())?;
                image::save_buffer(
                    &preview_file,
                    &image.pixels,
                    image.width,
                    image.height,
                    image::ColorType::Rgba8,
                )?;
                std::fs::write(cache_file, metadata)?;
                Ok(())
            })();
            if let Err(error) = result {
                eprintln!("[Maps] {}: {error}", preview_file.display());
            }
            // The original finally disposes the Pixmap, including on write errors.
            drop(image);
        })?;
    Ok(())
}
