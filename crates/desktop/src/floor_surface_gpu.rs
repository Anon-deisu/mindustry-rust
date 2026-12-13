// Source: core/src/mindustry/graphics/CacheLayer.java (ShaderLayer)
// Source: core/src/mindustry/graphics/Shaders.java (SurfaceShader, SpaceShader)
// Source: core/src/mindustry/graphics/FloorRenderer.java (drawLayer)
//! The floor's shared effect buffer. Liquid geometry establishes its alpha
//! mask; underwater draws preserve that destination alpha before shader blit.
use glow::HasContext;
use mindustry::{
    core::FileTree,
    graphics::{Viewport, cache_layer::SurfaceShader},
};
use std::{error::Error, rc::Rc};

pub(super) struct FloorSurfaceGpu {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size: [u32; 2],
    programs: Vec<(SurfaceShader, glow::Program)>,
    noise: super::Texture,
    stars: super::Texture,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
}

impl FloorSurfaceGpu {
    pub(super) fn new(gl: &Rc<glow::Context>, files: &FileTree) -> Result<Self, Box<dyn Error>> {
        use SurfaceShader::*;
        let vertex = std::fs::read_to_string(files.get("shaders/screenspace.vert"))?;
        let mut programs = Vec::new();
        for (surface, name) in [
            (Water, "water"), (Mud, "mud"), (Tar, "tar"), (Slag, "slag"),
            (Arkycite, "arkycite"), (Cryofluid, "cryofluid"), (Space, "space"),
        ] {
            let fragment = std::fs::read_to_string(files.get(&format!("shaders/{name}.frag")))?;
            let program = unsafe { crate::planet_gpu::program(gl, &vertex, &fragment, true)? };
            programs.push((surface, program));
        }
        let noise_image = image::open(files.get("sprites/noise.png"))?.into_rgba8();
        let stars_image = image::open(files.get("sprites/space.png"))?.into_rgba8();
        unsafe {
            let noise = super::upload(gl, noise_image.width(), noise_image.height(), noise_image.as_raw())?;
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
            let stars = super::upload(gl, stars_image.width(), stars_image.height(), stars_image.as_raw())?;
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::MIRRORED_REPEAT as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::MIRRORED_REPEAT as i32);

            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vertices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            let quad: [f32; 24] = [
                -1.0, -1.0, 0.0, 0.0, 1.0, -1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0,
                1.0, 1.0, 1.0, 1.0, -1.0, 1.0, 0.0, 1.0, -1.0, -1.0, 0.0, 0.0,
            ];
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER,
                std::slice::from_raw_parts(quad.as_ptr().cast(), std::mem::size_of_val(&quad)),
                glow::STATIC_DRAW);
            Ok(Self { framebuffer: gl.create_framebuffer()?, texture, size: [0, 0],
                programs, noise, stars, vao, vertices })
        }
    }

    pub(super) fn begin(&mut self, gl: &glow::Context, size: [u32; 2]) -> Result<(), Box<dyn Error>> {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            if self.size != size {
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32,
                    size[0] as i32, size[1] as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D, Some(self.texture), 0);
                let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
                if status != glow::FRAMEBUFFER_COMPLETE {
                    return Err(format!("Floor effect framebuffer incomplete: {status:#x}").into());
                }
                self.size = size;
            }
            gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        Ok(())
    }

    /// FrameBuffer.end has already restored the caller's target and viewport.
    /// SurfaceShader samples world-sized coordinates; SpaceShader deliberately
    /// uses graphics dimensions even while the caller is Pixelator's buffer.
    pub(super) fn blit(&self, gl: &glow::Context, surface: SurfaceShader,
        view: Viewport, screen: [u32; 2], time: f32) {
        let program = self.programs.iter().find(|(kind, _)| *kind == surface).unwrap().1;
        unsafe {
            gl.use_program(Some(program));
            gl.bind_vertex_array(Some(self.vao));
            gl.enable(glow::BLEND);
            gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.uniform_1_i32(gl.get_uniform_location(program, "u_texture").as_ref(), 0);
            gl.uniform_1_f32(gl.get_uniform_location(program, "u_time").as_ref(), time);
            let (position, resolution) = if surface == SurfaceShader::Space {
                ([view.x, view.y], [screen[0] as f32, screen[1] as f32])
            } else {
                ([view.x - view.width / 2.0, view.y - view.height / 2.0], [view.width, view.height])
            };
            gl.uniform_2_f32(gl.get_uniform_location(program, "u_campos").as_ref(), position[0], position[1]);
            gl.uniform_2_f32(gl.get_uniform_location(program, "u_ccampos").as_ref(), view.x, view.y);
            gl.uniform_2_f32(gl.get_uniform_location(program, "u_resolution").as_ref(), resolution[0], resolution[1]);
            gl.active_texture(glow::TEXTURE1);
            if surface == SurfaceShader::Space {
                gl.bind_texture(glow::TEXTURE_2D, self.stars.binding());
                gl.uniform_1_i32(gl.get_uniform_location(program, "u_stars").as_ref(), 1);
            } else {
                gl.bind_texture(glow::TEXTURE_2D, self.noise.binding());
                gl.uniform_1_i32(gl.get_uniform_location(program, "u_noise").as_ref(), 1);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    pub(super) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_texture(self.texture);
            for (_, program) in &self.programs { gl.delete_program(*program); }
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
        }
        self.noise.dispose();
        self.stars.dispose();
    }
}
