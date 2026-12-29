// Source: core/src/mindustry/graphics/Shaders.java
// Source: core/assets/shaders/default.vert
// Source: core/assets/shaders/blockbuild.frag
// Source: core/assets/shaders/unitbuild.frag
// Source: core/assets/shaders/unitarmor.frag
// Source: Arc/arc-core/src/arc/graphics/gl/Shader.java (copyTransform)
use crate::gl_profiler as glow;
use mindustry::{
    arc::{graphics::Color, math::Mat},
    core::FileTree,
};
use std::{error::Error, fs};

pub enum ConstructPass {
    Block { alpha: f32 },
    Unit { color: Color },
    Armor,
}

/// Sprite coordinates include atlas trimming and rotation. All three shaders
/// consume the original region UVs and the dimensions of its backing texture.
pub struct ConstructDraw {
    pub pass: ConstructPass,
    pub texture: Option<glow::Texture>,
    pub texture_size: [u32; 2],
    pub uv: [f32; 4],
    pub points: [[f32; 2]; 4],
    pub color: Color,
    pub progress: f32,
    pub time: f32,
}

struct Program {
    id: glow::Program,
    projection: Option<glow::UniformLocation>,
    texsize: Option<glow::UniformLocation>,
    uv: Option<glow::UniformLocation>,
    uv2: Option<glow::UniformLocation>,
    progress: Option<glow::UniformLocation>,
    time: Option<glow::UniformLocation>,
}

impl Program {
    fn load(
        gl: &glow::Context,
        files: &FileTree,
        vertex: &str,
        name: &str,
    ) -> Result<Self, Box<dyn Error>> {
        let fragment = fs::read_to_string(files.get(&format!("shaders/{name}.frag")))?;
        let id = crate::planet_gpu::program(gl, vertex, &fragment, true)?;
        unsafe {
            gl.use_program(Some(id));
            gl.uniform_1_i32(gl.get_uniform_location(id, "u_texture").as_ref(), 0);
            // Arc Shader is non-pedantic. In particular the original unit
            // shaders declare u_texsize but only use it in a dead local.
            Ok(Self {
                id,
                projection: gl.get_uniform_location(id, "u_projTrans"),
                texsize: gl.get_uniform_location(id, "u_texsize"),
                uv: gl.get_uniform_location(id, "u_uv"),
                uv2: gl.get_uniform_location(id, "u_uv2"),
                progress: gl.get_uniform_location(id, "u_progress"),
                time: gl.get_uniform_location(id, "u_time"),
            })
        }
    }
}

pub struct ConstructGpu {
    block: Program,
    unit: Program,
    armor: Program,
    alpha: Option<glow::UniformLocation>,
    build_color: Option<glow::UniformLocation>,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
}

impl ConstructGpu {
    pub fn new(gl: &glow::Context, files: &FileTree) -> Result<Self, Box<dyn Error>> {
        let vertex = fs::read_to_string(files.get("shaders/default.vert"))?;
        let block = Program::load(gl, files, &vertex, "blockbuild")?;
        let unit = Program::load(gl, files, &vertex, "unitbuild")?;
        let armor = Program::load(gl, files, &vertex, "unitarmor")?;
        unsafe {
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 20, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 20, 8);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, 20, 16);
            Ok(Self {
                alpha: gl.get_uniform_location(block.id, "u_alpha"),
                build_color: gl.get_uniform_location(unit.id, "u_color"),
                block,
                unit,
                armor,
                vao,
                buffer,
            })
        }
    }

    /// The enclosing draw owns its framebuffer, scissor and blending. Its
    /// projection may differ from the GL viewport inside a nested effect pass.
    pub fn draw(
        &self,
        gl: &glow::Context,
        frame: &ConstructDraw,
        viewport: [f32; 2],
        transform: &Mat,
    ) {
        let mut matrix = Mat::new();
        let m = matrix.set_ortho(0., 0., viewport[0], viewport[1]).mul(transform).val;
        let projection = [
            m[0], m[1], 0., 0.,
            m[3], m[4], 0., 0.,
            0., 0., m[8], 0.,
            m[6], m[7], 0., 1.,
        ];
        let [u, v, u2, v2] = frame.uv;
        let uvs = [[u, v2], [u2, v2], [u2, v], [u, v]];
        let mut vertices = [0.0; 30];
        let color = frame.color.to_float_bits();
        for (offset, index) in [0, 1, 2, 2, 3, 0].into_iter().enumerate() {
            let [x, y] = frame.points[index];
            let [s, t] = uvs[index];
            vertices[offset * 5..offset * 5 + 5].copy_from_slice(&[x, y, s, t, color]);
        }

        unsafe {
            let shader = match frame.pass {
                ConstructPass::Block { alpha } => {
                    gl.use_program(Some(self.block.id));
                    gl.uniform_1_f32(self.alpha.as_ref(), alpha);
                    &self.block
                }
                ConstructPass::Unit { color } => {
                    gl.use_program(Some(self.unit.id));
                    gl.uniform_4_f32(self.build_color.as_ref(), color.r, color.g, color.b, color.a);
                    &self.unit
                }
                ConstructPass::Armor => {
                    gl.use_program(Some(self.armor.id));
                    &self.armor
                }
            };
            gl.uniform_matrix_4_f32_slice(shader.projection.as_ref(), false, &projection);
            gl.uniform_2_f32(shader.uv.as_ref(), u, v);
            gl.uniform_2_f32(shader.uv2.as_ref(), u2, v2);
            gl.uniform_2_f32(
                shader.texsize.as_ref(),
                frame.texture_size[0] as f32,
                frame.texture_size[1] as f32,
            );
            gl.uniform_1_f32(shader.progress.as_ref(), frame.progress);
            gl.uniform_1_f32(shader.time.as_ref(), frame.time);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, frame.texture);
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            let bytes = std::slice::from_raw_parts(
                vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(&vertices),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    pub fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_program(self.block.id);
            gl.delete_program(self.unit.id);
            gl.delete_program(self.armor.id);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.buffer);
        }
    }
}
