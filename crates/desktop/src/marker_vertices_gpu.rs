// Source: Arc/arc-core/src/arc/graphics/g2d/SpriteBatch.java (draw(Texture,float[],...), createShader)
use super::Renderer;
use mindustry::graphics::draw::TextureAllocation;
use glow::HasContext;
use mindustry::arc::math::Mat;
use std::error::Error;

pub(super) struct MarkerVerticesGpu {
    program: glow::Program,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    viewport: glow::UniformLocation,
    transform: glow::UniformLocation,
}
impl MarkerVerticesGpu {
    pub(super) fn new(gl: &glow::Context) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let vertex = super::shader(gl, glow::VERTEX_SHADER, crate::shader_dialect::InlinePrecision::SpriteBatch, r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec2 texture_coordinates;
layout(location=2) in vec4 color;
layout(location=3) in vec4 mix_color;
uniform vec2 viewport;
uniform mat3 transform;
out vec2 uv;
out vec4 tint;
out vec4 mixed;
void main(){vec2 p=(transform*vec3(position,1.0)).xy;gl_Position=vec4(p/viewport*2.0-1.0,0.0,1.0);uv=texture_coordinates;tint=color;tint.a*=255.0/254.0;mixed=mix_color;mixed.a*=255.0/254.0;}
"#)?;
            let fragment = super::shader(gl, glow::FRAGMENT_SHADER, crate::shader_dialect::InlinePrecision::SpriteBatch, r#"#version 330 core
in vec2 uv;
in vec4 tint;
in vec4 mixed;
uniform sampler2D image;
out vec4 out_color;
void main(){vec4 c=texture(image,uv);out_color=tint*mix(c,vec4(mixed.rgb,c.a),mixed.a);}
"#)?;
            let program = gl.create_program()?;
            gl.attach_shader(program, vertex); gl.attach_shader(program, fragment);
            gl.link_program(program);
            if !gl.get_program_link_status(program) { return Err(gl.get_program_info_log(program).into()); }
            gl.delete_shader(vertex); gl.delete_shader(fragment);
            let viewport=gl.get_uniform_location(program,"viewport").unwrap();
            let transform=gl.get_uniform_location(program,"transform").unwrap();
            let vao=gl.create_vertex_array()?; let vertices=gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao)); gl.bind_buffer(glow::ARRAY_BUFFER,Some(vertices));
            for (index,size,offset) in [(0,2,0),(1,2,12)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index,size,glow::FLOAT,false,24,offset);
            }
            for (index,offset) in [(2,8),(3,20)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index,4,glow::UNSIGNED_BYTE,true,24,offset);
            }
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program,"image").as_ref(),0);
            Ok(Self{program,vao,vertices,viewport,transform})
        }
    }
    pub(super) fn dispose(&self,gl:&glow::Context) {
        unsafe { gl.delete_buffer(self.vertices); gl.delete_vertex_array(self.vao); gl.delete_program(self.program); }
    }
    fn draw(&self,gl:&glow::Context,source:&[f32],texture:&TextureAllocation,transform:&Mat) {
        let mut triangles=Vec::with_capacity(source.len()/24*36);
        for quad in source.chunks_exact(24) {
            for index in [0,1,2,2,3,0] { triangles.extend_from_slice(&quad[index*6..index*6+6]); }
        }
        let bytes:Vec<u8>=triangles.iter().flat_map(|value: &f32| value.to_ne_bytes()).collect();
        unsafe {
            let mut viewport=[0;4];gl.get_parameter_i32_slice(glow::VIEWPORT,&mut viewport);
            gl.use_program(Some(self.program));gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER,Some(self.vertices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER,&bytes,glow::STREAM_DRAW);
            gl.uniform_2_f32(Some(&self.viewport),viewport[2] as f32,viewport[3] as f32);
            gl.uniform_matrix_3_f32_slice(Some(&self.transform),false,&transform.val);
            gl.active_texture(glow::TEXTURE0);gl.bind_texture(glow::TEXTURE_2D,std::num::NonZeroU32::new(texture.handle()).map(glow::NativeTexture));
            gl.draw_arrays(glow::TRIANGLES,0,(triangles.len()/6) as i32);
        }
    }
}
impl Renderer {
    pub(super) fn draw_marker_vertices(&mut self, texture:&TextureAllocation,vertices:&[f32], transform:&Mat)->Result<(),Box<dyn Error>> {
        if self.marker_vertices.is_none() { self.marker_vertices=Some(MarkerVerticesGpu::new(&self.gl)?); }
        self.marker_vertices.as_ref().unwrap().draw(&self.gl,vertices,texture,transform);
        unsafe { self.gl.use_program(Some(self.program));self.gl.bind_vertex_array(Some(self.vao)); }
        Ok(())
    }
}
