// Source: core/src/mindustry/graphics/EnvRenderers.java
//! Standalone environment textures. SurfaceGpu owns Shaders.caustics.
use super::{Renderer, Texture};
use crate::gl_profiler as glow;
use mindustry::{
    graphics::{
        DrawList,
        draw::{RegionSource, TextureRegion},
        env_renderers::{EnvRenderContext, EnvRenderers},
    },
    type_::weather::render::WeatherView,
};
use std::{collections::HashMap, error::Error, path::Path};

pub(super) struct EnvironmentGpu {
    renderers: EnvRenderers,
    pub(super) textures: HashMap<String, Texture>,
    rays_region: TextureRegion,
    distortion_region: TextureRegion,
}

impl EnvironmentGpu {
    pub(super) fn new(gl: &glow::Context, assets: &Path) -> Result<Self, Box<dyn Error>> {
        let mut textures = HashMap::new();
        for (path, repeat, mipmaps) in [
            ("sprites/rays.png", false, false),
            ("sprites/distortAlpha.png", true, true),
        ] {
            let image = image::open(assets.join(path))?.into_rgba8();
            let mut texture =
                unsafe { super::upload(gl, image.width(), image.height(), image.as_raw())? };
            texture.fixed_linear = Some(true);
            unsafe {
                if repeat {
                    gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_WRAP_S,
                        glow::REPEAT as i32,
                    );
                    gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_WRAP_T,
                        glow::REPEAT as i32,
                    );
                }
                if mipmaps {
                    gl.generate_mipmap(glow::TEXTURE_2D);
                    gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_MIN_FILTER,
                        glow::LINEAR_MIPMAP_LINEAR as i32,
                    );
                }
            }
            textures.insert(path.into(), texture);
        }
        let rays = textures["sprites/rays.png"];
        let rays_region =
            TextureRegion::new("sprites/rays.png", rays.width as f32, rays.height as f32);
        let distortion = textures["sprites/distortAlpha.png"];
        let distortion_region = TextureRegion::new(
            "sprites/distortAlpha.png",
            distortion.width as f32,
            distortion.height as f32,
        );
        Ok(Self {
            renderers: EnvRenderers::default(),
            textures,
            rays_region,
            distortion_region,
        })
    }

    pub(super) fn texture(&self, path: &str) -> Texture {
        self.textures[path]
    }

    pub(super) fn texture_size(&self, path: &str) -> [f32; 2] {
        self.loaded_texture_size(path)
            .expect("Weather noise texture was preloaded")
    }

    pub(super) fn loaded_texture_size(&self, path: &str) -> Option<[f32; 2]> {
        self.textures
            .get(path)
            .map(|texture| [texture.width as f32, texture.height as f32])
    }

    pub(super) fn preload_weather_noise(
        &mut self,
        gl: &glow::Context,
        files: &mindustry::core::FileTree,
        path: &str,
    ) -> Result<(), Box<dyn Error>> {
        if self.textures.contains_key(path) {
            return Ok(());
        }
        let image = image::open(files.get(path))?.into_rgba8();
        let mut texture =
            unsafe { super::upload(gl, image.width(), image.height(), image.as_raw())? };
        texture.fixed_linear = Some(true);
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(texture.id));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
        }
        self.textures.insert(path.into(), texture);
        Ok(())
    }

    pub(super) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            for texture in self.textures.values() {
                gl.delete_texture(texture.id);
            }
        }
    }
}

impl Renderer {
    pub(crate) fn weather_texture_size(&self, path: &str) -> [f32; 2] {
        self.environment.texture_size(path)
    }
    pub(crate) fn preload_weather_noise(
        &mut self,
        path: &str,
        files: &mindustry::core::FileTree,
    ) -> Result<(), Box<dyn Error>> {
        self.environment
            .preload_weather_noise(&self.gl, files, path)
    }
    pub fn add_env_renderer(
        &mut self,
        mask: i32,
        renderer: impl for<'a> FnMut(&EnvRenderContext<'a>, &mut DrawList) + 'static,
    ) {
        self.environment.renderers.add_renderer(mask, renderer);
    }

    pub fn environment_renderers(&mut self) -> &mut EnvRenderers {
        &mut self.environment.renderers
    }

    pub fn append_environment(
        &mut self,
        env: i32,
        fog: bool,
        world_size: [f32; 2],
        view: WeatherView,
        draw: &mut DrawList,
    ) {
        let particle = RegionSource::region(self, "particle");
        let environment = &mut self.environment;
        environment.renderers.draw(
            env,
            fog,
            world_size,
            view,
            &environment.rays_region,
            &environment.distortion_region,
            &particle,
            draw,
        );
    }
}
