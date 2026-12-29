// Source: Arc/backends/backend-android/src/arc/backend/android/AndroidGraphics.java
// Source: Arc/arc-core/src/arc/graphics/{Texture,GLTexture}.java
// Source: Arc/arc-core/src/arc/graphics/gl/{GLFrameBuffer,Shader}.java
// Source: core/src/mindustry/core/Renderer.java (resume)
//! GL namespaces are disposable. Atlas identities, patch owners and the
//! simulated world belong to the running client, not to an EGL context.
use super::{Renderer, Texture, upload};
use crate::{Application, gl_profiler as glow, planet_gpu};
use mindustry::{
    core::FileTree,
    entities::WeatherWorld,
    graphics::{g3d::PlanetRenderer, minimap_renderer::TEXTURE_NAME, unit_icons::RgbaImage},
    type_::weather::WeatherKind,
    ui::dialogs::schematic_preview::SchematicImage,
};
use std::{collections::HashMap, error::Error, mem, path::Path, rc::Rc};

impl Application {
    pub(crate) fn pause_graphics(&mut self) {
        self.native.as_mut().unwrap().renderer.pause_logic_displays();
    }

    /// The startup loader has transferred live cubemaps at the yield point.
    /// The planet mesh task is complete only when the next stage is world.
    pub(crate) fn restore_loading_renderer(
        &mut self,
        renderer: &mut Renderer,
        gl: Rc<glow::Context>,
        stage: &str,
    ) -> Result<(), Box<dyn Error>> {
        renderer.restore_context(
            gl,
            &self.config.assets,
            &self.file_tree,
            &self.logic.weather,
            (stage == "world").then_some(&mut self.planet_renderer),
        )
    }

    /// Android's surface has a new current context. Do not call create_window:
    /// that would repeat content, save, script and simulation initialization.
    pub(crate) fn restore_graphics(
        &mut self,
        gl: Rc<glow::Context>,
    ) -> Result<(), Box<dyn Error>> {
        let native = self.native.as_mut().unwrap();
        planet_gpu::NativeCubemap::restore_all(&native.renderer.gl, &gl)?;
        native.renderer.restore_context(
            gl.clone(),
            &self.config.assets,
            &self.file_tree,
            &self.logic.weather,
            Some(&mut self.planet_renderer),
        )?;
        if let Some(scripts) = &self.scripts {
            planet_gpu::install_cubemap_loader(&scripts.event_hub(), &gl, self.file_tree.clone());
        }

        // The next world draw will repopulate only the missing masks, while
        // retained mesh commands, pending exploration and minimap zoom survive.
        self.blocks.invalidate_masks();
        self.fog_renderer.invalidate_texture();
        let size = native.window.inner_size();
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, size.width as i32, size.height as i32);
        }
        Ok(())
    }
}

impl Renderer {
    fn restore_context(
        &mut self,
        gl: Rc<glow::Context>,
        assets: &Path,
        files: &FileTree,
        weather: &WeatherWorld,
        planets: Option<&mut PlanetRenderer>,
    ) -> Result<(), Box<dyn Error>> {
        let atlas = super::ClientAtlas::load(assets, &gl)?;
        let mut renderer = Renderer::new(gl, assets, files, atlas)?;
        renderer.linear = self.linear;
        // These two standalones are loaded together in the fonts stage.
        // Earlier yields must not publish their regions or replace their UVs.
        if self.textures.contains_key(Path::new(SchematicImage::BACKGROUND)) {
            renderer.register_launch_clouds(assets)?;
            renderer.load_schematic_textures(assets)?;
        }
        renderer.restore_schematic_cache(self);
        renderer.restore_logic_displays(self)?;
        renderer.restore_atlas(self)?;
        renderer.restore_background(self);
        mem::swap(renderer.environment_renderers(), self.environment_renderers());
        for definition in &weather.definitions {
            if let WeatherKind::Particle(particle) = &definition.kind {
                if let Some(path) = particle.noise.get() {
                    renderer.preload_weather_noise(path, files)?;
                } else if particle.draw_noise {
                    let path = particle.noise_asset();
                    if self.environment.loaded_texture_size(&path).is_some() {
                        renderer.preload_weather_noise(&path, files)?;
                    }
                }
            }
        }
        renderer.planets.skybox.set_cubemap(self.planets.skybox.map.clone());
        if let Some(planets) = planets {
            renderer.sync_planet_meshes(planets)?;
        }
        *self = renderer;
        Ok(())
    }

    fn restore_texture(
        &self,
        texture: Texture,
        image: &RgbaImage,
    ) -> Result<Texture, Box<dyn Error>> {
        let mut restored = unsafe { upload(&self.gl, image.width, image.height, &image.pixels)? };
        restored.fixed_linear = texture.fixed_linear;
        self.filter(restored);
        Ok(restored)
    }

    fn restore_atlas(&mut self, old: &mut Renderer) -> Result<(), Box<dyn Error>> {
        // Look up generated textures by their published region's path. A
        // map asset rename changes its label without changing this allocation.
        let regions = old.regions.entries.borrow();
        let generated: HashMap<&Path, &RgbaImage> = regions.iter().filter_map(|(name, region)| {
            let path = region.image.to_string_lossy();
            // Environment patch crops may share this path; only the
            // complete allocation owns all texels, including page gutters.
            if region.uv != [0.0, 0.0, 1.0, 1.0]
                || (!path.starts_with("generated://") && !path.starts_with("mod-catalog://"))
            {
                return None;
            }
            let image = if name == TEXTURE_NAME {
                old.minimap.get_pixmap().unwrap()
            } else {
                &old.source_images[name]
            };
            Some((region.image.as_path(), image))
        }).collect();
        for (path, &previous) in &old.textures {
            if previous.disposed {
                // A disposed shared map preview is still a disposed Texture.
                if let Some(fresh) = self.textures.insert(path.clone(), previous) {
                    unsafe { self.gl.delete_texture(fresh.id) };
                }
                continue;
            }
            // Already recreated with the owning sampler and wrap mode.
            if self.textures.contains_key(path) {
                continue;
            }
            let texture = if let Some(image) = old.managed_pages.get(path) {
                self.restore_texture(previous, image)?
            } else if let Some(image) = generated.get(path.as_path()) {
                self.restore_texture(previous, image)?
            } else {
                let pixels = image::open(path)?.into_rgba8();
                self.restore_texture(previous, &RgbaImage {
                    width: pixels.width(),
                    height: pixels.height(),
                    pixels: pixels.into_raw(),
                })?
            };
            self.textures.insert(path.clone(), texture);
        }
        // A patch may own a hidden generated texture outside the active page
        // table. Its later undo must not publish a stale GL handle.
        for state in old.patch_regions.values_mut().flatten() {
            if let Some(texture) = state.generated_texture {
                state.generated_texture =
                    Some(self.restore_texture(texture, state.source_image.as_ref().unwrap())?);
            }
        }
        // The special environment patch lives inside the original shared
        // atlas page; reapply its current pixels without adding an undo layer.
        if let Some(reserve) = old.patch_atlases.values().find_map(|a| a.environment.as_ref()) {
            self.write_patch_texture(
                self.textures[&reserve.image],
                reserve.position,
                &old.source_images["data-patch-reserved-env"],
            );
        }

        self.regions = old.regions.clone();
        self.source_images = mem::take(&mut old.source_images);
        self.managed_pages = mem::take(&mut old.managed_pages);
        self.packed_atlas = old.packed_atlas;
        self.base_generated = old.base_generated;
        self.patch_regions = mem::take(&mut old.patch_regions);
        self.patch_atlases = mem::take(&mut old.patch_atlases);
        self.stream_textures = mem::take(&mut old.stream_textures);
        self.next_patch_generation = old.next_patch_generation;
        self.minimap = mem::take(&mut old.minimap);
        self.save_previews = mem::take(&mut old.save_previews);
        self.effect_bubbles = mem::take(&mut old.effect_bubbles);
        self.effect_fire_regions = old.effect_fire_regions.take();
        self.effect_draw_scale = old.effect_draw_scale;
        self.draw_weather = old.draw_weather;
        self.gl_errors = old.gl_errors;
        // Fonts retain FreeType rasters and all icon region identities. The
        // empty GPU glyph cache uploads those rasters on their next use.
        mem::swap(&mut self.fonts, &mut old.fonts);
        Ok(())
    }
}
