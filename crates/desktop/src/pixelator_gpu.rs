// Source: core/src/mindustry/graphics/Pixelator.java
// Source: core/assets/shaders/screenspace.frag
//! The real nearest-filtered Pixelator framebuffer and Layer.end blit.
use glow::HasContext;
use std::error::Error;

pub(super) struct PixelatorGpu {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size: [u32; 2],
    program: glow::Program,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
}

impl PixelatorGpu {
    pub(super) fn new(gl: &glow::Context) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let program = gl.create_program()?;
            let vertex = super::shader(
                gl,
                glow::VERTEX_SHADER,
                r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec2 texture_coordinates;
out vec2 uv;
void main(){gl_Position=vec4(position,0.0,1.0);uv=texture_coordinates;}
"#,
            )?;
            let fragment = super::shader(
                gl,
                glow::FRAGMENT_SHADER,
                r#"#version 330 core
uniform sampler2D image;
in vec2 uv;
out vec4 out_color;
void main(){out_color=texture(image,uv);}
"#,
            )?;
            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program).into());
            }
            gl.detach_shader(program, vertex);
            gl.detach_shader(program, fragment);
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "image").as_ref(), 0);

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

            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::NEAREST as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::NEAREST as i32,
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
                framebuffer: gl.create_framebuffer()?,
                texture,
                size: [0, 0],
                program,
                vao,
                vertices,
            })
        }
    }

    pub(super) fn framebuffer(&self) -> glow::Framebuffer {
        self.framebuffer
    }

    pub(super) fn begin(
        &mut self,
        gl: &glow::Context,
        size: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            if size != self.size {
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    size[0] as i32,
                    size[1] as i32,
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
                    return Err(format!("Pixelator framebuffer incomplete: {status:#x}").into());
                }
                self.size = size;
            }
            gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        Ok(())
    }

    pub(super) fn end(&self, gl: &glow::Context, screen: [u32; 2]) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, screen[0] as i32, screen[1] as i32);
            gl.disable(glow::SCISSOR_TEST);
            // Pixelator.register uses Blending.disabled and the screenspace
            // shader: copy RGBA, rather than alpha-compositing it a second time.
            gl.disable(glow::BLEND);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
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
