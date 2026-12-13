// Source: core/src/mindustry/core/Renderer.java (Layer.shields drawRange)
// Source: core/src/mindustry/graphics/Shaders.java (ShieldShader)
// Source: core/assets/shaders/shield.frag
//! The shield layer's shared mask and original screen-space shader.
use glow::HasContext;
use mindustry::{core::FileTree, graphics::Viewport};
use std::error::Error;

#[derive(Clone, Copy)]
pub(super) struct ShieldFrame {
    pub view: Viewport,
    pub time: f32,
    pub ui_scale: f32,
}

pub(super) struct ShieldGpu {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size: [u32; 2],
    program: glow::Program,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    dp: glow::UniformLocation,
    time: glow::UniformLocation,
    offset: glow::UniformLocation,
    texsize: glow::UniformLocation,
    invsize: glow::UniformLocation,
}

impl ShieldGpu {
    pub(super) fn new(gl: &glow::Context, files: &FileTree) -> Result<Self, Box<dyn Error>> {
        let vertex = std::fs::read_to_string(files.get("shaders/screenspace.vert"))?;
        let fragment = std::fs::read_to_string(files.get("shaders/shield.frag"))?;
        unsafe {
            let program = crate::planet_gpu::program(gl, &vertex, &fragment, true)?;
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "u_texture").as_ref(), 0);
            let dp = gl.get_uniform_location(program, "u_dp").unwrap();
            let time = gl.get_uniform_location(program, "u_time").unwrap();
            let offset = gl.get_uniform_location(program, "u_offset").unwrap();
            let texsize = gl.get_uniform_location(program, "u_texsize").unwrap();
            let invsize = gl.get_uniform_location(program, "u_invsize").unwrap();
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
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                std::slice::from_raw_parts(quad.as_ptr().cast(), std::mem::size_of_val(&quad)),
                glow::STATIC_DRAW,
            );
            Ok(Self {
                framebuffer: gl.create_framebuffer()?, texture, size: [0, 0],
                program, vao, vertices, dp, time, offset, texsize, invsize,
            })
        }
    }

    /// BuildBeam and shields are disjoint draw ranges over this same mask.
    pub(super) fn texture(&self) -> glow::Texture {
        self.texture
    }

    /// Renderer.effectBuffer keeps graphics dimensions inside Pixelator too.
    pub(super) fn begin(&mut self, gl: &glow::Context, screen: [u32; 2]) -> Result<(), Box<dyn Error>> {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            if self.size != screen {
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                gl.tex_image_2d(
                    glow::TEXTURE_2D, 0, glow::RGBA8 as i32,
                    screen[0] as i32, screen[1] as i32, 0,
                    glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None),
                );
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D, Some(self.texture), 0,
                );
                let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
                if status != glow::FRAMEBUFFER_COMPLETE {
                    return Err(format!("Shield framebuffer incomplete: {status:#x}").into());
                }
                self.size = screen;
            }
            gl.viewport(0, 0, screen[0] as i32, screen[1] as i32);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        Ok(())
    }

    pub(super) fn composite(
        &self, gl: &glow::Context, frame: ShieldFrame,
        target: Option<glow::Framebuffer>, extent: [u32; 2],
    ) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, target);
            gl.viewport(0, 0, extent[0] as i32, extent[1] as i32);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.enable(glow::BLEND);
            gl.blend_func_separate(
                glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE, glow::ONE_MINUS_SRC_ALPHA,
            );
            gl.uniform_1_f32(Some(&self.dp), frame.ui_scale);
            gl.uniform_1_f32(Some(&self.time), frame.time / frame.ui_scale);
            gl.uniform_2_f32(Some(&self.offset),
                frame.view.x - frame.view.width / 2.0,
                frame.view.y - frame.view.height / 2.0);
            gl.uniform_2_f32(Some(&self.texsize), frame.view.width, frame.view.height);
            gl.uniform_2_f32(Some(&self.invsize), 1.0 / frame.view.width, 1.0 / frame.view.height);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    pub(super) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_texture(self.texture);
            gl.delete_program(self.program);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
        }
    }
}
