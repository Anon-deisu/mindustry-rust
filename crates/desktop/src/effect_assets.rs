// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/core/Control.java
// Source: core/src/mindustry/entities/comp/FireComp.java
// Source: core/src/mindustry/content/Fx.java
// Source: Arc/arc-core/src/arc/graphics/g2d/TextureRegion.java
use super::Renderer;
use mindustry::{
    entities::{comp::fire_comp::Fire, effect::EffectRenderAssets},
    graphics::draw::{RegionSource, TextureRegion},
};
use std::error::Error;

impl Renderer {
    /// TextureRegion.scl() uses the atlas scale marker and the sprite's mod scale.
    fn effect_frame(&self, name: &str) -> TextureRegion {
        let mut frame = RegionSource::region(self, name);
        frame.scale = self.effect_draw_scale;
        if let Some(multiplier) = self.mod_region_scales.get(&frame.name) {
            frame.scale *= *multiplier;
        }
        frame
    }

    /// Generated sprites belong to the base atlas. A mod may already have
    /// published an override by the time the raw sprite tree is loaded.
    fn publish_particle_frames(
        &mut self,
        frames: Vec<(String, mindustry::graphics::unit_icons::RgbaImage)>,
    ) -> Result<(), Box<dyn Error>> {
        for (name, image) in frames {
            if !self.regions.contains_key(&name) {
                self.register_rgba(&name, image.width, image.height, &image.pixels)?;
            }
        }
        Ok(())
    }

    /// RainWeather.load caches the atlas regions for all twelve splash frames.
    pub(crate) fn prepare_rain_splashes(&mut self) -> Result<(), Box<dyn Error>> {
        if !self.packed_atlas {
            self.publish_particle_frames(mindustry::graphics::particle_icons::generate_splashes())?;
        }
        Ok(())
    }

    /// Renderer.load's fixed bubble array. Raw source trees need the original
    /// pack-time pixel generator; packed atlases already contain these regions.
    pub fn prepare_effect_regions(&mut self) -> Result<(), Box<dyn Error>> {
        if !self.packed_atlas {
            self.publish_particle_frames(mindustry::graphics::particle_icons::generate_bubbles())?;
        }
        self.effect_draw_scale = 1.0 / RegionSource::region(self, "scale_marker").width;
        self.effect_bubbles = (0..16)
            .map(|i| self.effect_frame(&format!("bubble-{i}")))
            .collect();
        Ok(())
    }
    /// Invoke at the first real Fire.draw, not when a fire sprite happens to
    /// exist in the atlas. The source retains this array after that fire ends.
    pub fn prepare_fire_regions(&mut self) {
        if self.effect_fire_regions.is_none() {
            self.effect_fire_regions = Some(
                (0..Fire::FRAMES)
                    .map(|i| self.effect_frame(&format!("fire{i}")))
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
    fn noise_view(&self) -> mindustry::type_::weather::render::WeatherView {
        self.environment.noise_view()
    }
    fn noise_texture(&self, path: &str) -> Option<std::rc::Rc<mindustry::entities::effect::noise_effect::NoiseTexture>> {
        self.environment.noise_texture(path)
    }
}
