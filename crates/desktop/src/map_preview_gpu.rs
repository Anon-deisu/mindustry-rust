// Source: core/src/mindustry/editor/MapLoadDialog.java
// Source: core/src/mindustry/io/MapIO.java (generatePreview)
// Source: core/src/mindustry/maps/Map.java (safeTexture)
use mindustry::graphics::draw::RegionSource;

impl super::Application {
    /// Populate the shared map-list texture cache from each actual map file.
    /// Preview decoding does not install tiles or buildings in the active editor.
    pub(super) fn prepare_editor_map_previews(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        let list = &mut self.ui.custom.list;
        for map in &mut list.maps {
            let reference = map.reference();
            if list.previews.contains_key(&reference) {
                continue;
            }
            let image =
                mindustry::io::map_io::generate_preview(map, &self.logic.world, &self.content)?;
            let name = format!("map-preview:{}", reference.object_id());
            renderer.register_nearest_rgba(&name, image.width, image.height, &image.pixels)?;
            list.previews
                .insert(reference, RegionSource::region(renderer, &name));
        }
        Ok(())
    }
}
