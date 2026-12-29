// Sources: ClientLauncher.java (standalone error texture asset),
// Maps.java (createAllPreviews/removeMap), MapPreviewLoader.java (loadSync),
// Arc GLTexture.java (dispose leaves the same Texture with handle zero).
use super::*;

const ERROR_ASSET: &str = "map-preview-error-asset";

impl Renderer {
    /// This is the standalone Core.assets Texture, not TextureAtlas.error.
    pub(super) fn load_map_preview_error_asset(
        &mut self,
        assets: &Path,
    ) -> Result<(), Box<dyn Error>> {
        let image = image::open(assets.join("sprites/error.png"))?.into_rgba8();
        self.register_nearest_rgba(ERROR_ASSET, image.width(), image.height(), image.as_raw())
    }

    pub fn map_preview_error_region(&self) -> TextureRegion {
        RegionSource::region(self, ERROR_ASSET)
    }

    /// MapPreviewLoader's final loadSync branch creates its own error Texture.
    /// It must not share the asset returned by Maps.createAllPreviews on failure.
    pub fn load_map_preview_texture(
        &mut self,
        name: &str,
        path: &Path,
    ) -> Result<TextureRegion, Box<dyn Error>> {
        let image = image::ImageReader::open(path)?
            .with_guessed_format()?
            .decode()?
            .into_rgba8();
        self.register_nearest_rgba(name, image.width(), image.height(), image.as_raw())?;
        Ok(RegionSource::region(self, name))
    }

    pub fn unload_map_preview_cache(&mut self, map: &mindustry::maps::map::MapRef) {
        let name = format!("map-preview-cache:{}", map.object_id());
        // Maps.saveMap unloads this AssetManager entry if it was loaded.
        if self.regions.contains_key(&name) {
            self.remove_generated_texture(&name);
        }
    }

    pub fn dispose_map_preview_texture(&mut self, name: &str) {
        if name == ERROR_ASSET {
            // Java maps may share this exact asset. Disposing one does not
            // replace it, destroy the atlas, or silently recreate its texture.
            let region = self.regions.get(ERROR_ASSET).unwrap();
            let texture = self.textures.get_mut(&region.image).unwrap();
            if !texture.disposed {
                unsafe { self.gl.delete_texture(texture.id) };
                texture.disposed = true;
            }
        } else {
            self.remove_generated_texture(name);
        }
    }
}
