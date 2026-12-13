// Source: core/src/mindustry/graphics/Shaders.java
// Source: core/assets/shaders/blockbuild.frag
//! Original construction outline scan and diamond reveal shader.
use glow::HasContext;
use mindustry::arc::{graphics::Color, math::Mat};
use std::error::Error;

/// Pixel-space positions already include atlas trimming and sprite rotation.
pub struct BlockBuildDraw {
    pub texture: glow::Texture,
    pub texture_size: [u32; 2],
    pub uv: [f32; 4],
    pub points: [[f32; 2]; 4],
    pub color: Color,
    pub progress: f32,
    pub time: f32,
    pub alpha: f32,
}
pub struct ConstructGpu {
    program: glow::Program,
    viewport: glow::UniformLocation,
    transform: glow::UniformLocation,
    texsize: glow::UniformLocation,
    uv: glow::UniformLocation,
    uv2: glow::UniformLocation,
    progress: glow::UniformLocation,
    time: glow::UniformLocation,
    alpha: glow::UniformLocation,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
}
impl ConstructGpu {
    pub fn new(gl: &glow::Context) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let program = program(
                gl,
                r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec2 texture_coordinates;
layout(location=2) in vec4 color;
uniform vec2 viewport;
uniform mat3 transform;
out vec2 v_texCoords;
out vec4 v_color;
void main(){vec3 p=transform*vec3(position,1.0);gl_Position=vec4(p.xy/viewport*2.0-1.0,0.0,1.0);v_texCoords=texture_coordinates;v_color=color;}
"#,
                r#"#version 330 core
uniform sampler2D u_texture;
uniform vec2 u_texsize;
uniform vec2 u_uv;
uniform vec2 u_uv2;
uniform float u_progress;
uniform float u_time;
uniform float u_alpha;
in vec4 v_color;
in vec2 v_texCoords;
out vec4 out_color;
bool id(vec2 coords,vec4 base){
    vec4 target=texture(u_texture,coords);
    return target.a<0.1||(coords.x<u_uv.x||coords.y<u_uv.y||coords.x>u_uv2.x||coords.y>u_uv2.y);
}
bool cont(vec2 T,vec2 v){
    const float step=3.5;
    vec4 base=texture(u_texture,T);
    return base.a>0.1&&(
        id(T+vec2(0,step)*v,base)||id(T+vec2(0,-step)*v,base)||
        id(T+vec2(step,0)*v,base)||id(T+vec2(-step,0)*v,base)||
        id(T+vec2(step,step)*v,base)||id(T+vec2(step,-step)*v,base)||
        id(T+vec2(-step,-step)*v,base)||id(T+vec2(-step,step)*v,base));
}
vec4 blend(vec4 dst,vec4 src){return src*src.a+dst*(1.0-src.a);}
void main(){
    vec2 t=v_texCoords.xy;
    vec2 v=vec2(1.0/u_texsize.x,1.0/u_texsize.y);
    vec2 coords=(v_texCoords-u_uv)/v;
    float value=coords.x+coords.y;
    vec4 color=texture(u_texture,t);
    vec2 center=((u_uv+u_uv2)/2.0-u_uv)/v;
    float dst=(abs(center.x-coords.x)+abs(center.y-coords.y))/2.0;
    if(mod(u_time/1.5+value,20.0)<15.0&&cont(t,v)){
        out_color=blend(color,v_color)*vec4(vec3(1.0),u_alpha);
    }else if(dst>(1.0-u_progress)*center.x){
        out_color=color*vec4(vec3(1.0),u_alpha);
    }else if(dst+2.0>(1.0-u_progress)*center.x&&color.a>0.1){
        out_color=blend(color,v_color)*vec4(vec3(1.0),u_alpha);
    }else{out_color=vec4(0.0);}
}
"#,
            )?;
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "u_texture").as_ref(), 0);
            let uniform = |name| {
                gl.get_uniform_location(program, name)
                    .expect("construction shader uniform")
            };
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for (index, count, offset) in [(0, 2, 0), (1, 2, 8), (2, 4, 16)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, glow::FLOAT, false, 32, offset);
            }
            Ok(Self {
                program,
                viewport: uniform("viewport"),
                transform: uniform("transform"),
                texsize: uniform("u_texsize"),
                uv: uniform("u_uv"),
                uv2: uniform("u_uv2"),
                progress: uniform("u_progress"),
                time: uniform("u_time"),
                alpha: uniform("u_alpha"),
                vao,
                buffer,
            })
        }
    }
    /// Preserves framebuffer, blend and scissor; caller restores scene program
    /// and VAO afterward. Supports the same transform used by display batches.
    pub fn draw(
        &self,
        gl: &glow::Context,
        frame: &BlockBuildDraw,
        viewport: [f32; 2],
        transform: &Mat,
    ) {
        unsafe {
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.uniform_2_f32(Some(&self.viewport), viewport[0], viewport[1]);
            gl.uniform_matrix_3_f32_slice(Some(&self.transform), false, &transform.val);
            gl.uniform_2_f32(
                Some(&self.texsize),
                frame.texture_size[0] as f32,
                frame.texture_size[1] as f32,
            );
            gl.uniform_2_f32(Some(&self.uv), frame.uv[0], frame.uv[1]);
            gl.uniform_2_f32(Some(&self.uv2), frame.uv[2], frame.uv[3]);
            gl.uniform_1_f32(Some(&self.progress), frame.progress);
            gl.uniform_1_f32(Some(&self.time), frame.time);
            gl.uniform_1_f32(Some(&self.alpha), frame.alpha);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(frame.texture));
            let uvs = [
                [frame.uv[0], frame.uv[3]],
                [frame.uv[2], frame.uv[3]],
                [frame.uv[2], frame.uv[1]],
                [frame.uv[0], frame.uv[1]],
            ];
            let mut vertices = Vec::with_capacity(48);
            for i in [0, 1, 2, 2, 3, 0] {
                vertices.extend_from_slice(&[
                    frame.points[i][0],
                    frame.points[i][1],
                    uvs[i][0],
                    uvs[i][1],
                    frame.color.r,
                    frame.color.g,
                    frame.color.b,
                    frame.color.a,
                ]);
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            let bytes = std::slice::from_raw_parts(
                vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(vertices.as_slice()),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }
    pub fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_program(self.program);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.buffer);
        }
    }
}
unsafe fn program(
    gl: &glow::Context,
    vertex: &str,
    fragment: &str,
) -> Result<glow::Program, String> {
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in [
            (glow::VERTEX_SHADER, vertex),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}
