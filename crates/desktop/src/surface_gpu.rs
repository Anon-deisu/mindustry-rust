// Source: core/src/mindustry/graphics/Shaders.java
// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/graphics/EnvRenderers.java (Draw.blit(Shaders.caustics))
// Source: core/assets/shaders/shield.frag
// Source: core/assets/shaders/buildbeam.frag
// Source: core/assets/shaders/{water,mud,cryofluid,tar,slag,arkycite,space}.frag
//! Floor layers, build beams and shields share Renderer.effectBuffer.
use crate::gl_profiler as glow;
use mindustry::graphics::{
    Layer,
    cache_layer::{CacheLayers, CacheShader, CacheShaderSource, SurfaceShader},
};
use std::{collections::HashMap, error::Error, path::Path, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum EffectShader {
    Floor(SurfaceShader),
    BuildBeam,
    Shield,
}

pub(super) struct SurfaceGpu {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size: [u32; 2],
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    floors: HashMap<SurfaceShader, Rc<dyn CacheShader>>,
    passes: HashMap<EffectShader, glow::Program>,
}

impl SurfaceGpu {
    pub(super) fn new(
        gl: &Rc<glow::Context>,
        files: &mindustry::core::FileTree,
    ) -> Result<Self, Box<dyn Error>> {
        let mut floors = HashMap::new();
        for (kind, _) in SurfaceShader::BUILTINS {
            let shader = super::cache_shader_gpu::NativeCacheShader::load(
                gl,
                files,
                CacheShaderSource::Builtin(kind),
            )?;
            floors.insert(kind, shader);
        }
        let vertex = std::fs::read_to_string(files.get("shaders/screenspace.vert"))?;
        let mut passes = HashMap::new();
        for (kind, name) in [
            (EffectShader::Shield, "shield"),
            (EffectShader::BuildBeam, "buildbeam"),
        ] {
            let fragment = std::fs::read_to_string(files.get(&format!("shaders/{name}.frag")))?;
            let program = match crate::planet_gpu::program(gl, &vertex, &fragment, true) {
                Ok(program) => program,
                Err(error) if kind == EffectShader::Shield => {
                    eprintln!("[ShieldShader] {error}");
                    continue;
                }
                Err(error) => return Err(error.into()),
            };
            unsafe {
                gl.use_program(Some(program));
                gl.uniform_1_i32(gl.get_uniform_location(program, "u_texture").as_ref(), 0);
            }
            passes.insert(kind, program);
        }
        unsafe {
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vertices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            let quad: [f32; 24] = [
                -1., -1., 0., 0., 1., -1., 1., 0., 1., 1., 1., 1., 1., 1., 1., 1., -1., 1., 0., 1.,
                -1., -1., 0., 0.,
            ];
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                std::slice::from_raw_parts(quad.as_ptr().cast(), std::mem::size_of_val(&quad)),
                glow::STATIC_DRAW,
            );
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for parameter in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, glow::LINEAR as i32);
            }
            for parameter in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, glow::CLAMP_TO_EDGE as i32);
            }
            let mut surface = Self {
                framebuffer: gl.create_framebuffer()?,
                texture,
                size: [0, 0],
                vao,
                vertices,
                floors,
                passes,
            };
            surface.resize(gl, [2, 2])?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            Ok(surface)
        }
    }

    pub(super) fn shader_for(
        &self,
        layers: &CacheLayers,
        layer: Option<i32>,
        z: f32,
    ) -> Option<EffectShader> {
        if let Some(shader) = layer.and_then(|key| layers.layer(key).shader) {
            return Some(EffectShader::Floor(shader));
        }
        // Draw.drawRange enqueues begin and end before the actual commands
        // at their respective Z positions. The upper bound is exclusive.
        let pass = if (Layer::BUILD_BEAM - 1.0..Layer::BUILD_BEAM + 1.0).contains(&z) {
            EffectShader::BuildBeam
        } else if (Layer::SHIELDS - 1.0..Layer::SHIELDS + 1.0).contains(&z) {
            EffectShader::Shield
        } else {
            return None;
        };
        self.passes
            .contains_key(&EffectShader::Shield)
            .then_some(pass)
    }

    pub(super) fn load_texture(
        gl: &glow::Context,
        path: impl AsRef<Path>,
        repeat: bool,
        mipmaps: bool,
    ) -> Result<glow::Texture, Box<dyn Error>> {
        let image = image::open(path)?.into_rgba8();
        let texture = unsafe { gl.create_texture()? };
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for parameter in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, glow::LINEAR as i32);
            }
            let wrap = if mipmaps {
                glow::MIRRORED_REPEAT
            } else if repeat {
                glow::REPEAT
            } else {
                glow::CLAMP_TO_EDGE
            };
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, wrap as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, wrap as i32);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                image.width() as i32,
                image.height() as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(image.as_raw())),
            );
            if mipmaps {
                gl.generate_mipmap(glow::TEXTURE_2D);
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR_MIPMAP_LINEAR as i32,
                );
            }
        }
        Ok(texture)
    }

    pub(super) fn resize(
        &mut self,
        gl: &glow::Context,
        extent: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        if extent == self.size {
            return Ok(());
        }
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                extent[0] as i32,
                extent[1] as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(self.texture),
                0,
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("Surface effect framebuffer incomplete: {status:#x}").into());
            }
            self.size = extent;
        }
        Ok(())
    }

    pub(super) fn begin(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            gl.viewport(0, 0, self.size[0] as i32, self.size[1] as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.clear_color(0., 0., 0., 0.);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    /// Draw.blit(Shaders.caustics) keeps the caller's additive blending and
    /// current framebuffer/viewport, unlike the effect-buffer compositing pass.
    pub(super) fn caustics(&self, gl: &glow::Context, camera: [f32; 4], time: f32) {
        let shader = &self.floors[&SurfaceShader::Caustics];
        shader.bind();
        shader.apply(camera, self.size, time);
        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    pub(super) fn blit(
        &self,
        gl: &glow::Context,
        layers: &CacheLayers,
        shader: EffectShader,
        target: Option<glow::Framebuffer>,
        extent: [u32; 2],
        camera: [f32; 4],
        time: f32,
        ui_scale: f32,
    ) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, target);
            gl.viewport(0, 0, extent[0] as i32, extent[1] as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.enable(glow::BLEND);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            gl.bind_vertex_array(Some(self.vao));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            match shader {
                EffectShader::Floor(kind) => {
                    let shader = match kind {
                        SurfaceShader::Custom(_) => &layers.shader_programs[&kind],
                        _ => &self.floors[&kind],
                    };
                    shader.bind();
                    shader.apply(camera, self.size, time);
                }
                EffectShader::BuildBeam | EffectShader::Shield => {
                    let program = self.passes[&shader];
                    gl.use_program(Some(program));
                    let uniform = |key| gl.get_uniform_location(program, key);
                    let [x, y, width, height] = camera;
                    let left = x - width / 2.0;
                    let bottom = y - height / 2.0;
                    gl.uniform_1_f32(uniform("u_dp").as_ref(), ui_scale);
                    gl.uniform_1_f32(uniform("u_time").as_ref(), time / ui_scale);
                    gl.uniform_2_f32(uniform("u_offset").as_ref(), left, bottom);
                    gl.uniform_2_f32(uniform("u_texsize").as_ref(), width, height);
                    gl.uniform_2_f32(uniform("u_invsize").as_ref(), 1.0 / width, 1.0 / height);
                }
            }
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.active_texture(glow::TEXTURE0);
        }
    }

    pub(super) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_texture(self.texture);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
            for &program in self.passes.values() {
                gl.delete_program(program);
            }
        }
    }
}
