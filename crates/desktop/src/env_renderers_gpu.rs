// Source: core/src/mindustry/graphics/EnvRenderers.java
// Source: core/src/mindustry/graphics/Shaders.java (SurfaceShader)
// Source: core/assets/shaders/caustics.frag
// Source: core/assets/shaders/screenspace.vert
//! Original standalone environment textures and screen-space caustics.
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
    program: glow::Program,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    camera_position: glow::UniformLocation,
    resolution: glow::UniformLocation,
    time: glow::UniformLocation,
}

impl EnvironmentGpu {
    pub(super) fn new(
        gl: &glow::Context,
        assets: &Path,
        files: &mindustry::core::FileTree,
    ) -> Result<Self, Box<dyn Error>> {
        let mut textures = HashMap::new();
        for (path, repeat, mipmaps) in [
            ("sprites/rays.png", false, false),
            ("sprites/caustics.png", true, false),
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
        unsafe {
            // Shaders.getShaderFi resolves both sources through the live Mod
            // FileTree. Reuse the native GLSL conversion/compiler, rather than
            // shadowing the original shaders with a fixed Rust string.
            let vertex = std::fs::read_to_string(files.get("shaders/screenspace.vert"))?;
            let fragment = std::fs::read_to_string(files.get("shaders/caustics.frag"))?;
            let program = crate::planet_gpu::program(gl, &vertex, &fragment, true)?;
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "u_noise").as_ref(), 1);
            let camera_position = gl.get_uniform_location(program, "u_campos").unwrap();
            let resolution = gl.get_uniform_location(program, "u_resolution").unwrap();
            let time = gl.get_uniform_location(program, "u_time").unwrap();
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vertices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            let quad: [f32; 24] = [
                -1.0, -1.0, 0.0, 0.0, 1.0, -1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
                -1.0, 1.0, 0.0, 1.0, -1.0, -1.0, 0.0, 0.0,
            ];
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                std::slice::from_raw_parts(quad.as_ptr().cast(), std::mem::size_of_val(&quad)),
                glow::STATIC_DRAW,
            );
            Ok(Self {
                renderers: EnvRenderers::default(),
                textures,
                rays_region,
                distortion_region,
                program,
                vao,
                vertices,
                camera_position,
                resolution,
                time,
            })
        }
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

    /// Draw.blit uses the currently bound framebuffer and viewport. In
    /// particular this does not escape Pixelator or a nested world framebuffer.
    pub(super) fn caustics(&self, gl: &glow::Context, camera: [f32; 4], time: f32) {
        unsafe {
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.uniform_2_f32(
                Some(&self.camera_position),
                camera[0] - camera[2] / 2.0,
                camera[1] - camera[3] / 2.0,
            );
            gl.uniform_2_f32(Some(&self.resolution), camera[2], camera[3]);
            gl.uniform_1_f32(Some(&self.time), time);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(
                glow::TEXTURE_2D,
                Some(self.textures["sprites/caustics.png"].id),
            );
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.active_texture(glow::TEXTURE0);
        }
    }

    pub(super) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            for texture in self.textures.values() {
                gl.delete_texture(texture.id);
            }
            gl.delete_program(self.program);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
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
