// Source: core/src/mindustry/graphics/BlockRenderer.java (updateDarkness/drawDarkness)
// Source: core/assets/shaders/darkness.frag
// Source: Arc/arc-core/src/arc/graphics/g2d/Draw.java (fbo)
use super::{Renderer, Texture, rect};
use glow::HasContext;
use mindustry::{
    arc::graphics::Color,
    graphics::block_renderer::{DarknessBase, DarknessFrame},
};
use std::error::Error;

pub(super) struct DarknessGpu {
    framebuffer: glow::Framebuffer,
    texture: Texture,
    mask: glow::Program,
    extent: glow::UniformLocation,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    shader: glow::Program,
}

impl DarknessGpu {
    pub(super) fn new(
        gl: &glow::Context,
        files: &mindustry::core::FileTree,
    ) -> Result<Self, Box<dyn Error>> {
        let vertex = std::fs::read_to_string(files.get("shaders/default.vert"))?;
        let fragment = std::fs::read_to_string(files.get("shaders/darkness.frag"))?;
        let shader = crate::planet_gpu::program(gl, &vertex, &fragment, true)?;
        // Each Fill.rect covers exactly one texel. Batch these as one-pixel
        // points and truncate the gray channel as Arc Color.toFloatBits does.
        let mask = crate::planet_gpu::program(
            gl,
            r#"attribute vec3 a_position;
uniform vec2 extent;
varying float brightness;
void main(){
    gl_Position = vec4(a_position.xy / extent * 2.0 - 1.0, 0.0, 1.0);
    gl_PointSize = 1.0;
    brightness = floor(a_position.z * 255.0) / 255.0;
}"#,
            r#"varying float brightness;
void main(){ gl_FragColor = vec4(vec3(brightness), 1.0); }"#,
            true,
        )?;
        unsafe {
            gl.use_program(Some(shader));
            gl.uniform_1_i32(gl.get_uniform_location(shader, "u_texture").as_ref(), 0);
            gl.uniform_matrix_4_f32_slice(
                gl.get_uniform_location(shader, "u_projTrans").as_ref(),
                false,
                &[
                    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
                ],
            );
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vertices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 12, 0);
            let id = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(id));
            for parameter in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, glow::LINEAR as i32);
            }
            for parameter in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, glow::CLAMP_TO_EDGE as i32);
            }
            Ok(Self {
                framebuffer: gl.create_framebuffer()?,
                texture: Texture {
                    id,
                    width: 0,
                    height: 0,
                    fixed_linear: Some(true),
                    disposed: false,
                },
                mask,
                extent: gl.get_uniform_location(mask, "extent").unwrap(),
                vao,
                vertices,
                shader,
            })
        }
    }

    pub(super) fn prepare(
        &mut self,
        gl: &glow::Context,
        frame: &DarknessFrame,
    ) -> Result<(), Box<dyn Error>> {
        if frame.clear.is_none() && frame.points.is_empty() {
            return Ok(());
        }
        let [width, height] = frame.size;
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            if [self.texture.width, self.texture.height] != frame.size.map(|n| n as u32) {
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture.id));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    width,
                    height,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(self.texture.id),
                    0,
                );
                let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
                if status != glow::FRAMEBUFFER_COMPLETE {
                    return Err(format!("Darkness framebuffer incomplete: {status:#x}").into());
                }
                self.texture.width = width as u32;
                self.texture.height = height as u32;
            }
            gl.viewport(0, 0, width, height);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            if let Some(base) = frame.clear {
                if let DarknessBase::Limited([x, y, w, h]) = base {
                    gl.clear_color(0., 0., 0., 1.);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                    gl.enable(glow::SCISSOR_TEST);
                    gl.scissor(x.min(x + w), y.min(y + h), w.abs(), h.abs());
                }
                gl.clear_color(1., 1., 1., 1.);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.disable(glow::SCISSOR_TEST);
            }
            if !frame.points.is_empty() {
                gl.use_program(Some(self.mask));
                gl.uniform_2_f32(Some(&self.extent), width as f32, height as f32);
                gl.bind_vertex_array(Some(self.vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
                let bytes = std::slice::from_raw_parts(
                    frame.points.as_ptr().cast(),
                    std::mem::size_of_val(frame.points.as_slice()),
                );
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
                gl.draw_arrays(glow::POINTS, 0, frame.points.len() as i32);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        Ok(())
    }

    pub(super) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.texture.id);
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_program(self.mask);
            gl.delete_program(self.shader);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
        }
    }
}

impl Renderer {
    /// Layer.darkness is drawn into the current scene target, including the
    /// Pixelator target. Renderer.quad applies Arc's vertical texture flip.
    pub(super) fn composite_darkness(&self, uv: [f32; 4]) {
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            self.gl.use_program(Some(self.darkness.shader));
            self.gl.bind_vertex_array(Some(self.vao));
            self.quad(
                rect(-1., -1., 2., 2.),
                uv,
                self.darkness.texture,
                Color::WHITE,
            );
            self.gl.use_program(Some(self.program));
        }
    }
}
