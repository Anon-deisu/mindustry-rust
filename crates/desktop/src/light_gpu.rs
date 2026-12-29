// Source: core/src/mindustry/graphics/LightRenderer.java
// Source: core/src/mindustry/graphics/Shaders.java
// Source: core/assets/shaders/screenspace.vert
// Source: core/assets/shaders/light.frag
//! Native quarter-resolution light accumulation with maximum alpha blending.
//! The sprite renderer submits the original light DrawList between begin/finish.
use crate::gl_profiler as glow;
use mindustry::arc::graphics::Color;
use std::error::Error;

pub struct LightGpu {
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
    width: u32,
    height: u32,
    program: glow::Program,
    ambient: Option<glow::UniformLocation>,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
}

impl LightGpu {
    pub fn new(
        gl: &glow::Context,
        files: &mindustry::core::FileTree,
    ) -> Result<Self, Box<dyn Error>> {
        let vertex = std::fs::read_to_string(files.get("shaders/screenspace.vert"))?;
        let fragment = std::fs::read_to_string(files.get("shaders/light.frag"))?;
        let program = crate::planet_gpu::program(gl, &vertex, &fragment, true)?;
        unsafe {
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "u_texture").as_ref(), 0);
            let ambient = gl.get_uniform_location(program, "u_ambient");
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
            let bytes = std::slice::from_raw_parts(
                quad.as_ptr().cast::<u8>(),
                std::mem::size_of_val(&quad),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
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
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            Ok(Self {
                texture,
                framebuffer: gl.create_framebuffer()?,
                width: 0,
                height: 0,
                program,
                ambient,
                vao,
                vertices,
            })
        }
    }

    /// Bind the light FBO, clear transparent and set original light blending.
    /// Caller binds its sprite program/VAO, projects world coordinates into the
    /// returned viewport and draws all light commands without sorting them.
    pub fn begin(
        &mut self,
        gl: &glow::Context,
        screen_width: u32,
        screen_height: u32,
    ) -> Result<[u32; 2], Box<dyn Error>> {
        unsafe {
            // Arc FrameBuffer.resize clamps both dimensions to two pixels.
            let width = (screen_width / 4).max(2);
            let height = (screen_height / 4).max(2);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            if width != self.width || height != self.height {
                self.width = width;
                self.height = height;
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    width as i32,
                    height as i32,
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
                    return Err(format!("Light framebuffer incomplete: {status:#x}").into());
                }
            }
            gl.viewport(0, 0, width as i32, height as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_equation_separate(glow::FUNC_ADD, glow::MAX);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            Ok([width, height])
        }
    }
    pub fn finish(&self, gl: &glow::Context, screen_width: u32, screen_height: u32) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, screen_width as i32, screen_height as i32);
            gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD);
        }
    }
    /// Composite at Layer.light. Caller rebinds its scene shader/VAO afterward.
    pub fn composite(
        &self,
        gl: &glow::Context,
        ambient: Color,
        screen_width: u32,
        screen_height: u32,
        target: Option<glow::Framebuffer>,
    ) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, target);
            gl.viewport(0, 0, screen_width as i32, screen_height as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.uniform_4_f32(
                self.ambient.as_ref(),
                ambient.r,
                ambient.g,
                ambient.b,
                ambient.a,
            );
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }
    pub fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.texture);
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_program(self.program);
            gl.delete_buffer(self.vertices);
            gl.delete_vertex_array(self.vao);
        }
    }
}
