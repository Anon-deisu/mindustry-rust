// Source: core/src/mindustry/graphics/ParticleRenderer.java
//! Native point-sprite mesh for the experimental ParticleRenderer API.
use crate::gl_profiler as glow;
use mindustry::{
    arc::math::Mat,
    graphics::{Viewport, particle_renderer::ParticleRenderer},
};
use std::io;

const VERTEX: &str = r#"
uniform mat4 u_mat;
uniform float u_scaling;

attribute vec4 a_position;
layout(location=1) attribute float a_size;
attribute vec4 a_color;

varying vec4 v_color;

void main(){
    v_color = a_color;
    gl_Position = u_mat * a_position;
    gl_PointSize = a_size * u_scaling;
}
"#;

const FRAGMENT: &str = r#"
varying lowp vec4 v_color;

#define RAD1 0.43
#define RAD2 0.5

void main(){
    vec2 delta = gl_PointCoord - vec2(0.5);
    gl_FragColor = vec4(v_color.rgb, v_color.a * (1.0-smoothstep(RAD1*RAD1, RAD2*RAD2, delta.x * delta.x + delta.y * delta.y)));
}
"#;

pub struct ParticleGpu {
    pub particles: ParticleRenderer,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    vertex_count: i32,
    shader: glow::Program,
    matrix: glow::UniformLocation,
    scaling: glow::UniformLocation,
}

impl ParticleGpu {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let shader = crate::planet_gpu::program(gl, VERTEX, FRAGMENT, false)?;
        unsafe {
            let vao = gl.create_vertex_array()?;
            let vertices = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 1, glow::FLOAT, false, 16, 8);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, 16, 12);
            Ok(Self {
                particles: ParticleRenderer::default(),
                vao,
                vertices,
                vertex_count: 0,
                shader,
                matrix: gl.get_uniform_location(shader, "u_mat").unwrap(),
                scaling: gl.get_uniform_location(shader, "u_scaling").unwrap(),
            })
        }
    }

    pub fn update_and_render(
        &mut self,
        gl: &glow::Context,
        camera: Viewport,
        screen_width: u32,
        delta: f32,
        paused: bool,
    ) -> io::Result<()> {
        if !paused {
            self.update(gl, delta)?;
        }
        self.render(gl, camera, screen_width);
        Ok(())
    }

    pub fn update(&mut self, gl: &glow::Context, delta: f32) -> io::Result<()> {
        self.particles.update(delta, |vertices| unsafe {
            self.vertex_count = vertices.len() as i32;
            let bytes = std::slice::from_raw_parts(
                vertices.as_ptr().cast(),
                std::mem::size_of_val(vertices),
            );
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
        })
    }

    pub fn render(&self, gl: &glow::Context, camera: Viewport, screen_width: u32) {
        let mut mat = Mat::new();
        mat.set_ortho(
            camera.x - camera.width / 2.0,
            camera.y - camera.height / 2.0,
            camera.width,
            camera.height,
        );
        let m = mat.val;
        unsafe {
            // GLES takes point size directly from the vertex shader.
            if !gl.version().is_embedded {
                gl.enable(glow::PROGRAM_POINT_SIZE);
            }
            gl.use_program(Some(self.shader));
            gl.uniform_matrix_4_f32_slice(
                Some(&self.matrix),
                false,
                &[
                    m[0], m[1], 0., 0., m[3], m[4], 0., 0., 0., 0., m[8], 0., m[6], m[7], 0., 1.,
                ],
            );
            gl.uniform_1_f32(Some(&self.scaling), screen_width as f32 / camera.width);
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::POINTS, 0, self.vertex_count);
        }
    }

    pub fn dispose(self, gl: &glow::Context) {
        unsafe {
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
            gl.delete_program(self.shader);
        }
    }
}
