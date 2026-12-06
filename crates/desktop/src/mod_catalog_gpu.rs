// Source: core/src/mindustry/ui/dialogs/ModBrowserDialog.java
//! Browser-owned icon textures use linear filtering independently of game sprites.
use super::{Region, Renderer, upload};
use mindustry::graphics::{draw::RegionIdentity, unit_icons::RgbaImage};
use std::{error::Error, path::PathBuf};

impl Renderer {
    pub fn install_catalog_icon(
        &mut self,
        repo: &str,
        image: RgbaImage,
    ) -> Result<String, Box<dyn Error>> {
        let mut texture = unsafe { upload(&self.gl, image.width, image.height, &image.pixels)? };
        texture.fixed_linear = Some(true);
        self.filter(&texture);
        let path = PathBuf::from(format!("mod-catalog://{repo}"));
        let name = format!("mod-catalog-icon-{repo}");
        self.textures.insert(path.clone(), texture);
        self.regions.insert(
            name.clone(),
            Region {
                identity: RegionIdentity::fresh(),
                image: path,
                uv: [0.0, 0.0, 1.0, 1.0],
                width: image.width as f32,
                height: image.height as f32,
                original: [image.width as f32, image.height as f32],
                offset: [0.0; 2],
                splits: None,
                pads: None,
                raw_nine: false,
            },
        );
        self.source_images.insert(name.clone(), image);
        Ok(name)
    }
}
