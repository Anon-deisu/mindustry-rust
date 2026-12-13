// Source: core/src/mindustry/type/weather/ParticleWeather.java (noise asset lifecycle)
// Source: core/src/mindustry/entities/effect/NoiseEffect.java
// Source: core/src/mindustry/graphics/EnvRenderers.java
// Source: core/src/mindustry/ClientLauncher.java (schematic background)
// Source: core/src/mindustry/graphics/Shaders.java (SurfaceShader)
// Source: core/assets/shaders/caustics.frag
// Source: core/assets/shaders/screenspace.vert
//! Standalone Draw.wrap textures and screen-space caustics.
use super::{Renderer, Texture};
use glow::HasContext;
use mindustry::{
    graphics::{
        DrawList,
        draw::{RegionSource, TextureRegion},
        env_renderers::{EnvRenderContext, EnvRenderers},
    },
    type_::weather::{particle_weather::WeatherNoiseTexture, render::WeatherView},
    ui::dialogs::schematic_preview::SCHEMATIC_BACKGROUND,
};
use std::{collections::{HashMap, hash_map::Entry}, error::Error, path::Path, rc::Rc};

/// One standalone texture allocation. Weather and effect definitions retain
/// the same metadata handle when they first bind their nullable texture fields.
struct EnvironmentTexture {
    texture: Texture,
    noise_ref: Rc<WeatherNoiseTexture>,
}

pub(super) struct EnvironmentGpu {
    renderers: EnvRenderers,
    textures: HashMap<String, EnvironmentTexture>,
    rays_region: TextureRegion,
    distortion_region: TextureRegion,
    effect_view: Option<WeatherView>,
    program: glow::Program,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    camera_position: glow::UniformLocation,
    resolution: glow::UniformLocation,
    time: glow::UniformLocation,
}

impl EnvironmentGpu {
    pub(super) fn new(
        gl: &Rc<glow::Context>,
        _assets: &Path,
        files: &mindustry::core::FileTree,
    ) -> Result<Self, Box<dyn Error>> {
        let mut textures = HashMap::new();
        for (path, repeat, min_filter) in [
            ("sprites/rays.png", false, glow::LINEAR),
            ("sprites/caustics.png", true, glow::LINEAR),
            ("sprites/distortAlpha.png", true, glow::LINEAR_MIPMAP_LINEAR),
            (SCHEMATIC_BACKGROUND, true, glow::NEAREST),
        ] {
            // Core.assets resolves through the live FileTree, so mod-provided
            // overrides of these standalone textures must win over the base
            // asset directory. The old assets.join(path) bypassed that lookup
            // and made an explicit NoiseEffect.tex bind silently use vanilla.
            let image = image::open(files.get(path))?.into_rgba8();
            let mut texture =
                unsafe { super::upload(gl, image.width(), image.height(), image.as_raw())? };
            texture.fixed_linear = Some(min_filter != glow::NEAREST);
            unsafe {
                if repeat {
                    texture.allocation.set_wrap([true; 2]);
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
                if min_filter == glow::LINEAR_MIPMAP_LINEAR {
                    gl.generate_mipmap(glow::TEXTURE_2D);
                }
                if min_filter == glow::NEAREST {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
                }
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, min_filter as i32);
            }
            let noise_ref = Rc::new(WeatherNoiseTexture {
                path: path.into(),
                width: texture.width as f32,
                height: texture.height as f32,
            });
            textures.insert(path.into(), EnvironmentTexture { texture, noise_ref });
        }
        let rays = textures["sprites/rays.png"].texture.clone();
        let rays_region =
            TextureRegion::new("sprites/rays.png", rays.width as f32, rays.height as f32);
        let distortion = textures["sprites/distortAlpha.png"].texture.clone();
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
                effect_view: None,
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
        self.textures[path].texture.clone()
    }

    pub(super) fn noise_view(&self) -> WeatherView {
        self.effect_view.unwrap()
    }

    /// Resolve the exact key from the standalone texture cache. NoiseEffect's
    /// explicit `tex` path uses this same get-if-loaded path as its `noisePath`;
    /// an absent key remains absent instead of receiving a generated substitute.
    pub(super) fn noise_texture(&self, path: &str) -> Option<Rc<WeatherNoiseTexture>> {
        self.textures.get(path).map(|entry| Rc::clone(&entry.noise_ref))
    }

    // ParticleWeather.load requests this original standalone asset. Existing
    // environment users and multiple Weather definitions share one allocation.
    fn preload_weather_noise(
        &mut self,
        gl: &Rc<glow::Context>,
        files: &mindustry::core::FileTree,
        path: &str,
    ) -> Result<(), Box<dyn Error>> {
        if let Entry::Vacant(entry) = self.textures.entry(path.into()) {
            let image = image::open(files.get(path))?.into_rgba8();
            let mut texture = unsafe {
                super::upload(gl, image.width(), image.height(), image.as_raw())?
            };
            // ParticleWeather.load applies these parameters before its first
            // draw. NoiseEffect uses the same standalone asset cache directly,
            // so configure a newly preloaded entry now rather than leaving
            // scrolling UVs clamped until a weather entity happens to render.
            texture.fixed_linear = Some(true);
            texture.allocation.set_wrap([true; 2]);
            unsafe {
                gl.bind_texture(glow::TEXTURE_2D, texture.binding());
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            }
            let noise_ref = Rc::new(WeatherNoiseTexture {
                path: path.into(),
                width: texture.width as f32,
                height: texture.height as f32,
            });
            entry.insert(EnvironmentTexture { texture, noise_ref });
        }
        Ok(())
    }

    // ParticleWeather.drawOver obtains the already-loaded asset on its first
    // noise draw, then configures that same Texture for linear repeated UVs.
    fn ensure_weather_noise(
        &mut self,
        gl: &glow::Context,
        path: &str,
    ) -> Rc<WeatherNoiseTexture> {
        let entry = self.textures.get_mut(path).unwrap();
        entry.texture.fixed_linear = Some(true);
        entry.texture.allocation.set_wrap([true; 2]);
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, entry.texture.binding());
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        }
        Rc::clone(&entry.noise_ref)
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
                self.textures["sprites/caustics.png"].texture.binding(),
            );
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.active_texture(glow::TEXTURE0);
        }
    }

    pub(super) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            for texture in self.textures.values() {
                texture.texture.dispose();
            }
            gl.delete_program(self.program);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
        }
    }
}

impl Renderer {
    pub(crate) fn preload_weather_noise(
        &mut self,
        path: &str,
        files: &mindustry::core::FileTree,
    ) -> Result<(), Box<dyn Error>> {
        self.environment.preload_weather_noise(&self.gl, files, path)
    }

    pub(crate) fn ensure_weather_noise(&mut self, path: &str) -> Rc<WeatherNoiseTexture> {
        self.environment.ensure_weather_noise(&self.gl, path)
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
        environment.effect_view = Some(view);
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
