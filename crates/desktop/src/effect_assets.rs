// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/core/Control.java
// Source: core/src/mindustry/entities/comp/FireComp.java
// Source: core/src/mindustry/content/Fx.java
use super::Renderer;
use mindustry::{
    entities::effect::EffectRenderAssets,
    graphics::draw::{RegionSource, TextureRegion},
};
use std::error::Error;

impl Renderer {
    /// RainWeather.load caches the atlas regions for all twelve splash frames.
    pub(crate) fn prepare_rain_splashes(&mut self) -> Result<(), Box<dyn Error>> {
        if !self.packed_atlas {
            for (name, image) in mindustry::graphics::particle_icons::generate_splashes() {
                self.register_rgba(&name, image.width, image.height, &image.pixels)?;
            }
        }
        Ok(())
    }

    /// Renderer.load's fixed bubble array. Raw source trees need the original
    /// pack-time pixel generator; packed atlases already contain these regions.
    pub fn prepare_effect_regions(&mut self) -> Result<(), Box<dyn Error>> {
        if !self.packed_atlas {
            for (name, image) in mindustry::graphics::particle_icons::generate_bubbles() {
                self.register_rgba(&name, image.width, image.height, &image.pixels)?;
                self.source_images.insert(name, image);
            }
        }
        self.effect_draw_scale = 1.0 / RegionSource::region(self, "scale_marker").width;
        self.effect_bubbles = (0..16)
            .map(|i| RegionSource::region(self, &format!("bubble-{i}")))
            .collect();
        Ok(())
    }
    /// Invoke at the first real Fire.draw, not when a fire sprite happens to
    /// exist in the atlas. The source retains this array after that fire ends.
    pub fn prepare_fire_regions(&mut self) {
        if self.effect_fire_regions.is_none() {
            self.effect_fire_regions = Some(
                (0..40)
                    .map(|i| RegionSource::region(self, &format!("fire{i}")))
                    .collect(),
            );
        }
    }
}
impl EffectRenderAssets for Renderer {
    fn draw_scale(&self) -> f32 {
        self.effect_draw_scale
    }
    fn bubbles(&self) -> &[TextureRegion] {
        &self.effect_bubbles
    }
    fn fire_regions(&self) -> Option<&[TextureRegion]> {
        self.effect_fire_regions.as_deref()
    }
    fn warning_icon(&self) -> TextureRegion {
        self.icon_region("warning")
    }
    fn cancel_icon(&self) -> TextureRegion {
        self.icon_region("cancel")
    }
}
