// Source: core/src/mindustry/graphics/Shaders.java (SurfaceShader)
// Source: core/assets/shaders/{water,mud,cryofluid,tar,slag,arkycite,space}.frag
//! CacheLayer surface passes.  Floor commands are rendered into this effect
//! framebuffer and the matching original shader is then blitted back onto the
//! active scene target.
use glow::HasContext;
use mindustry::graphics::cache_layer::SurfaceShader;
use std::{collections::HashMap, error::Error, path::Path};

struct Pass {
    program: glow::Program,
    noise: Option<glow::Texture>,
    stars: Option<glow::Texture>,
}

pub(super) struct SurfaceGpu {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size: [u32; 2],
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    passes: HashMap<SurfaceShader, Pass>,
}

impl SurfaceGpu {
    pub(super) fn new(
        gl: &glow::Context,
        _assets: &Path,
        files: &mindustry::core::FileTree,
    ) -> Result<Self, Box<dyn Error>> {
        let vertex = std::fs::read_to_string(files.get("shaders/screenspace.vert"))?;
        let mut passes = HashMap::new();
        for (kind, name, noise, stars) in [
            (SurfaceShader::Water, "water", false, false),
            (SurfaceShader::Mud, "mud", true, false),
            (SurfaceShader::Cryofluid, "cryofluid", true, false),
            (SurfaceShader::Tar, "tar", true, false),
            (SurfaceShader::Slag, "slag", true, false),
            (SurfaceShader::Arkycite, "arkycite", true, false),
            (SurfaceShader::Space, "space", false, true),
        ] {
            let fragment = std::fs::read_to_string(files.get(&format!("shaders/{name}.frag")))?;
            let program = crate::planet_gpu::program(gl, &vertex, &fragment, true)?;
            let noise = noise
                .then(|| Self::load_texture(gl, files.get("sprites/noise.png"), true, false))
                .transpose()?;
            let stars = stars
                .then(|| Self::load_texture(gl, files.get("sprites/space.png"), true, true))
                .transpose()?;
            unsafe {
                gl.use_program(Some(program));
                gl.uniform_1_i32(gl.get_uniform_location(program, "u_texture").as_ref(), 0);
                gl.uniform_1_i32(gl.get_uniform_location(program, "u_noise").as_ref(), 1);
                gl.uniform_1_i32(gl.get_uniform_location(program, "u_stars").as_ref(), 1);
            }
            passes.insert(
                kind,
                Pass {
                    program,
                    noise,
                    stars,
                },
            );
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
            Ok(Self {
                framebuffer: gl.create_framebuffer()?,
                texture,
                size: [0, 0],
                vao,
                vertices,
                passes,
            })
        }
    }

    fn load_texture(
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

    pub(super) fn begin(
        &mut self,
        gl: &glow::Context,
        extent: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            if extent != self.size {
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
                    return Err(
                        format!("Surface effect framebuffer incomplete: {status:#x}").into(),
                    );
                }
                self.size = extent;
            }
            gl.viewport(0, 0, extent[0] as i32, extent[1] as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.clear_color(0., 0., 0., 0.);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        Ok(())
    }

    pub(super) fn blit(
        &self,
        gl: &glow::Context,
        shader: SurfaceShader,
        target: Option<glow::Framebuffer>,
        extent: [u32; 2],
        camera: [f32; 4],
        time: f32,
    ) {
        let pass = &self.passes[&shader];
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
            gl.use_program(Some(pass.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.uniform_2_f32(
                gl.get_uniform_location(pass.program, "u_campos").as_ref(),
                camera[0] - camera[2] / 2.,
                camera[1] - camera[3] / 2.,
            );
            gl.uniform_2_f32(
                gl.get_uniform_location(pass.program, "u_ccampos").as_ref(),
                camera[0],
                camera[1],
            );
            gl.uniform_2_f32(
                gl.get_uniform_location(pass.program, "u_resolution")
                    .as_ref(),
                camera[2],
                camera[3],
            );
            gl.uniform_1_f32(
                gl.get_uniform_location(pass.program, "u_time").as_ref(),
                time,
            );
            if let Some(texture) = pass.noise.or(pass.stars) {
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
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
            for pass in self.passes.values() {
                gl.delete_program(pass.program);
                if let Some(texture) = pass.noise.or(pass.stars) {
                    gl.delete_texture(texture);
                }
            }
        }
    }
}
