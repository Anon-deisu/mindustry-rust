// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/assets/shaders/darkness.frag
// Source: Arc/arc-core/src/arc/graphics/g2d/Draw.java (fbo)
use super::{Renderer, Texture, rect};
use crate::planet_gpu::Target;
use crate::gl_profiler as glow;
use mindustry::{
    arc::graphics::Color,
    graphics::block_renderer::{DarknessBase, DarknessFrame},
};
use std::error::Error;

pub(super) struct DarknessGpu {
    dark: Target,
    shadows: Target,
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
            Ok(Self {
                dark: Target::new(gl, false)?,
                shadows: Target::new(gl, false)?,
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
        shadows: &DarknessFrame,
        dark: &DarknessFrame,
    ) -> Result<(), Box<dyn Error>> {
        self.upload_mask(gl, shadows, true)?;
        self.upload_mask(gl, dark, false)
    }

    fn upload_mask(
        &mut self,
        gl: &glow::Context,
        frame: &DarknessFrame,
        shadows: bool,
    ) -> Result<(), Box<dyn Error>> {
        if frame.clear.is_none() && frame.points.is_empty() {
            return Ok(());
        }
        let [width, height] = frame.size;
        let target = if shadows { &mut self.shadows } else { &mut self.dark };
        target.bind(gl, [width as u32, height as u32])?;
        unsafe {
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
        self.dark.dispose(gl);
        self.shadows.dispose(gl);
        unsafe {
            gl.delete_program(self.mask);
            gl.delete_program(self.shader);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
        }
    }
}

impl Renderer {
    pub(super) fn composite_darkness(&self, uv: [f32; 4]) {
        self.composite_tile_mask(&self.darkness.dark, uv);
    }

    pub(super) fn composite_shadows(&self, uv: [f32; 4]) {
        self.composite_tile_mask(&self.darkness.shadows, uv);
    }

    /// Both masks are drawn into the current world target. Renderer.quad
    /// applies Arc's vertical texture flip, including inside Pixelator.
    fn composite_tile_mask(&self, target: &Target, uv: [f32; 4]) {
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
                Texture {
                    id: target.texture,
                    width: target.size[0],
                    height: target.size[1],
                    fixed_linear: Some(true),
                    disposed: false,
                },
                Color::WHITE,
            );
            self.gl.use_program(Some(self.program));
        }
    }
}
