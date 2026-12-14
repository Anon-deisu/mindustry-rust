// Source: core/src/mindustry/graphics/ParticleRenderer.java
//! Point-sprite shader and vertex upload for the experimental particle renderer.
use glow::HasContext;
use mindustry::arc::math::Mat;
use std::error::Error;

pub(crate) struct ParticleGpu {
    program: glow::Program,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    viewport: glow::UniformLocation,
    transform: glow::UniformLocation,
    scaling: glow::UniformLocation,
}

impl ParticleGpu {
    pub(crate) fn new(gl: &glow::Context) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let program = gl.create_program()?;
            let vertex = super::shader(
                gl,
                glow::VERTEX_SHADER,
                crate::shader_dialect::InlinePrecision::SpriteBatch,
                r#"#version 330 core
layout(location=0) in vec2 a_position;
layout(location=1) in float a_size;
layout(location=2) in vec4 a_color;
uniform vec2 u_viewport;
uniform mat3 u_transform;
uniform float u_scaling;
out vec4 v_color;
void main(){
    v_color = a_color;
    vec2 p = (u_transform * vec3(a_position, 1.0)).xy;
    gl_Position = vec4(p / u_viewport * 2.0 - 1.0, 0.0, 1.0);
    gl_PointSize = a_size * u_scaling;
}
"#,
            )?;
            let fragment = super::shader(
                gl,
                glow::FRAGMENT_SHADER,
                crate::shader_dialect::InlinePrecision::SpriteBatch,
                r#"#version 330 core
in vec4 v_color;
out vec4 out_color;
void main(){
    vec2 delta = gl_PointCoord - vec2(0.5);
    float radius2 = dot(delta, delta);
    float alpha = v_color.a * (1.0 - smoothstep(0.43 * 0.43, 0.5 * 0.5, radius2));
    out_color = vec4(v_color.rgb, alpha);
}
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

            let viewport = gl.get_uniform_location(program, "u_viewport").expect("particle viewport uniform");
            let transform = gl.get_uniform_location(program, "u_transform").expect("particle transform uniform");
            let scaling = gl.get_uniform_location(program, "u_scaling").expect("particle scaling uniform");
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 1, glow::FLOAT, false, 16, 8);
            gl.enable_vertex_attrib_array(2);
            // Arc ColorPacked stores the RGBA bytes in one float-sized slot.
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, 16, 12);

            Ok(Self { program, vao, buffer, viewport, transform, scaling })
        }
    }

    pub(crate) fn draw(
        &self,
        gl: &glow::Context,
        vertices: &[f32],
        scaling: f32,
        transform: &Mat,
    ) {
        if vertices.is_empty() { return; }
        let mut viewport = [0i32; 4];
        unsafe {
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            let bytes = std::slice::from_raw_parts(
                vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(vertices),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            gl.uniform_2_f32(Some(&self.viewport), viewport[2] as f32, viewport[3] as f32);
            gl.uniform_matrix_3_f32_slice(Some(&self.transform), false, &transform.val);
            gl.uniform_1_f32(Some(&self.scaling), scaling);
            gl.draw_arrays(glow::POINTS, 0, (vertices.len() / 4) as i32);
        }
    }

    pub(crate) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_buffer(self.buffer);
            gl.delete_vertex_array(self.vao);
            gl.delete_program(self.program);
        }
    }
}
