// Source: core/src/mindustry/editor/EditorSpriteCache.java
// Source: core/src/mindustry/editor/EditorRenderer.java
// Source: core/src/mindustry/graphics/FloorRenderer.java
use super::{Renderer, Texture, block_shadow_gpu::BlockShadowGpu, rect, rotate, shader};
use glow::HasContext;
use mindustry::{
    arc::{graphics::Color, math::{Mat, Mathf}},
    core::FileTree,
    editor::editor_renderer::{EditorDraw, EditorMesh},
    graphics::{
        block_shadow::{BlockMaskBackend, BlockMaskKind, BlockMaskQuad, BlockMaskUpdate},
        draw::{BlendMode, DrawCommand, Primitive},
    },
};
use std::{collections::HashMap, error::Error, rc::{Rc, Weak}};

const VERTEX_BYTES: usize = 12;
const SPRITE_BYTES: usize = VERTEX_BYTES * 4;
const MAX_SPRITES: usize = 16384;

struct TextureRun {
    texture: Texture,
    first_index: usize,
    count: usize,
    mix: Color,
    blend: BlendMode,
}

struct Geometry {
    source: Weak<EditorMesh>,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    runs: Vec<TextureRun>,
}

/// Separate editor meshes and masks; live-game caches are never borrowed or
/// resized by editor reloads. A clean frame only binds these retained meshes.
pub(super) struct EditorCacheGpu {
    gl: Rc<glow::Context>,
    program: glow::Program,
    projection: glow::UniformLocation,
    viewport: glow::UniformLocation,
    pack_offset: glow::UniformLocation,
    pack_size: glow::UniformLocation,
    mix: glow::UniformLocation,
    indices: glow::Buffer,
    meshes: HashMap<u64, Geometry>,
    shadows: BlockShadowGpu,
}

impl EditorCacheGpu {
    pub(super) fn new(gl: Rc<glow::Context>, files: &FileTree) -> Result<Self, Box<dyn Error>> {
        let shadows = BlockShadowGpu::new(gl.clone(), files)?;
        unsafe {
            let program = gl.create_program()?;
            let vertex = shader(&gl, glow::VERTEX_SHADER, crate::shader_dialect::InlinePrecision::EditorCache, r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec4 color;
layout(location=2) in vec2 texture_coordinates;
uniform mat3 projection;
uniform vec2 viewport;
uniform vec2 pack_offset;
uniform vec2 pack_size;
out vec4 tint;
out vec2 uv;
void main(){
    vec2 p=(projection*vec3(position*pack_size-pack_offset,1.0)).xy;
    gl_Position=vec4(p/viewport*2.0-1.0,0.0,1.0);
    tint=color;
    tint.a*=255.0/254.0;
    uv=texture_coordinates;
}
"#)?;
            let fragment = shader(&gl, glow::FRAGMENT_SHADER, crate::shader_dialect::InlinePrecision::EditorCache, r#"#version 330 core
in vec4 tint;
in vec2 uv;
uniform sampler2D image;
uniform vec4 mix_color;
out vec4 out_color;
void main(){
    vec4 sampled=texture(image,uv);
    out_color=tint*vec4(mix(sampled.rgb,mix_color.rgb,mix_color.a),sampled.a);
}
"#)?;
            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.link_program(program);
            gl.detach_shader(program, vertex);
            gl.detach_shader(program, fragment);
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program).into());
            }
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "image").as_ref(), 0);
            let projection = gl.get_uniform_location(program, "projection").unwrap();
            let viewport = gl.get_uniform_location(program, "viewport").unwrap();
            let pack_offset = gl.get_uniform_location(program, "pack_offset").unwrap();
            let pack_size = gl.get_uniform_location(program, "pack_size").unwrap();
            let mix = gl.get_uniform_location(program, "mix_color").unwrap();
            let mut bytes = Vec::with_capacity(MAX_SPRITES * 6 * 2);
            for sprite in 0..MAX_SPRITES {
                let first = (sprite * 4) as u16;
                for offset in [0, 1, 2, 2, 3, 0] {
                    bytes.extend_from_slice(&(first + offset).to_ne_bytes());
                }
            }
            let indices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(indices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            Ok(Self { gl, program, projection, viewport, pack_offset, pack_size,
                mix, indices, meshes: HashMap::new(), shadows })
        }
    }

    fn collect(&mut self) {
        let gl = &self.gl;
        self.meshes.retain(|_, mesh| {
            if mesh.source.strong_count() != 0 { return true; }
            unsafe { gl.delete_vertex_array(mesh.vao); gl.delete_buffer(mesh.vertices); }
            false
        });
    }

    fn upload(&mut self, source: &Rc<EditorMesh>, capture: Capture) -> Result<(), Box<dyn Error>> {
        unsafe {
            let vao = self.gl.create_vertex_array()?;
            let vertices = self.gl.create_buffer()?;
            self.gl.bind_vertex_array(Some(vao));
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            self.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &capture.vertices, glow::STATIC_DRAW);
            self.gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.indices));
            self.gl.enable_vertex_attrib_array(0);
            self.gl.vertex_attrib_pointer_f32(0, 2, glow::UNSIGNED_SHORT, true, VERTEX_BYTES as i32, 0);
            self.gl.enable_vertex_attrib_array(1);
            self.gl.vertex_attrib_pointer_f32(1, 4, glow::UNSIGNED_BYTE, true, VERTEX_BYTES as i32, 4);
            self.gl.enable_vertex_attrib_array(2);
            self.gl.vertex_attrib_pointer_f32(2, 2, glow::UNSIGNED_SHORT, true, VERTEX_BYTES as i32, 8);
            self.meshes.insert(source.id, Geometry {
                source: Rc::downgrade(source), vao, vertices, runs: capture.runs,
            });
        }
        Ok(())
    }

    fn draw_meshes(&self, sources: &[Rc<EditorMesh>], transform: &Mat, extent: [u32; 2], floor: bool) {
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.uniform_matrix_3_f32_slice(Some(&self.projection), false, &transform.val);
            self.gl.uniform_2_f32(Some(&self.viewport), extent[0] as f32, extent[1] as f32);
            self.gl.active_texture(glow::TEXTURE0);
            for source in sources {
                let mesh = &self.meshes[&source.id];
                self.gl.bind_vertex_array(Some(mesh.vao));
                self.gl.uniform_2_f32(Some(&self.pack_offset), source.pack_offset[0], source.pack_offset[1]);
                self.gl.uniform_2_f32(Some(&self.pack_size), source.pack_size[0], source.pack_size[1]);
                for run in &mesh.runs {
                    self.gl.uniform_4_f32(Some(&self.mix), run.mix.r, run.mix.g, run.mix.b, run.mix.a);
                    match run.blend {
                        BlendMode::Disabled => self.gl.disable(glow::BLEND),
                        BlendMode::Normal | BlendMode::Additive => {
                            self.gl.enable(glow::BLEND);
                            let destination = if run.blend == BlendMode::Additive { glow::ONE } else { glow::ONE_MINUS_SRC_ALPHA };
                            if floor {
                                self.gl.blend_func_separate(glow::SRC_ALPHA, destination, glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                            } else {
                                self.gl.blend_func(glow::SRC_ALPHA, destination);
                            }
                        }
                        BlendMode::Underwater => {
                            self.gl.enable(glow::BLEND);
                            self.gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA,
                                glow::DST_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                        }
                    }
                    self.gl.bind_texture(glow::TEXTURE_2D, run.texture.binding());
                    self.gl.draw_elements(glow::TRIANGLES, run.count as i32, glow::UNSIGNED_SHORT,
                        (run.first_index * 2) as i32);
                }
            }
        }
    }

    fn draw(&self, draw: &EditorDraw, transform: &Mat, extent: [u32; 2]) {
        self.draw_meshes(&draw.floors, transform, extent, true);
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        }
        self.shadows.draw(BlockMaskKind::Shadows, BlockMaskQuad {
            center: [draw.world_size[0] / 2.0 - 4.0, draw.world_size[1] / 2.0 - 4.0],
            size: draw.world_size,
            uv: [0.0, 0.0, 1.0, 1.0],
        }, transform, [extent[0] as f32, extent[1] as f32]);
        self.draw_meshes(&draw.walls, transform, extent, true);
        self.draw_meshes(&draw.blocks, transform, extent, false);
    }
}

impl Drop for EditorCacheGpu {
    fn drop(&mut self) {
        unsafe {
            for mesh in self.meshes.values() {
                self.gl.delete_vertex_array(mesh.vao);
                self.gl.delete_buffer(mesh.vertices);
            }
            self.gl.delete_buffer(self.indices);
            self.gl.delete_program(self.program);
        }
        self.shadows.dispose(&self.gl);
    }
}

struct Capture {
    vertices: Vec<u8>,
    runs: Vec<TextureRun>,
}
impl Capture {
    fn new() -> Self { Self { vertices: Vec::new(), runs: Vec::new() } }

    fn quad(&mut self, source: &EditorMesh, command: &DrawCommand,
        points: [[f32; 2]; 4], uvs: [[f32; 2]; 4], colors: [Color; 4], texture: Texture) {
        let first_index = self.vertices.len() / SPRITE_BYTES * 6;
        let matrix = &command.transform.val;
        // Source order is bottom-left, top-left, top-right, bottom-right.
        for index in [0, 3, 2, 1] {
            let [x, y] = points[index];
            let position = [matrix[0] * x + matrix[3] * y + matrix[6],
                matrix[1] * x + matrix[4] * y + matrix[7]];
            for axis in 0..2 {
                self.vertices.extend_from_slice(&pack((position[axis] + source.pack_offset[axis])
                    / source.pack_size[axis]).to_ne_bytes());
            }
            self.vertices.extend_from_slice(&colors[index].to_float_bits().to_bits().to_ne_bytes());
            self.vertices.extend_from_slice(&pack(uvs[index][0]).to_ne_bytes());
            self.vertices.extend_from_slice(&pack(uvs[index][1]).to_ne_bytes());
        }
        if let Some(last) = self.runs.last_mut().filter(|last| {
            last.texture.allocation == texture.allocation && last.mix == command.mix && last.blend == command.blend
        }) {
            last.count += 6;
        } else {
            self.runs.push(TextureRun { texture, first_index, count: 6, mix: command.mix, blend: command.blend });
        }
    }
}

fn pack(value: f32) -> u16 { (value.clamp(0.0, 1.0) * 65535.0) as u16 }
fn quad_uv([u, v, u2, v2]: [f32; 4]) -> [[f32; 2]; 4] {
    [[u, v2], [u2, v2], [u2, v], [u, v]]
}

fn editor_points(center: [f32; 2], size: [f32; 2], origin: [f32; 2], rotation: f32) -> [[f32; 2]; 4] {
    let world = [center[0] - size[0] / 2.0 + origin[0], center[1] - size[1] / 2.0 + origin[1]];
    let [fx, fy] = [-origin[0], -origin[1]];
    let [fx2, fy2] = [size[0] - origin[0], size[1] - origin[1]];
    let points = if rotation != 0.0 {
        let cos = Mathf::cos_deg(rotation);
        let sin = Mathf::sin_deg(rotation);
        let p1 = [cos * fx - sin * fy, sin * fx + cos * fy];
        let p2 = [cos * fx - sin * fy2, sin * fx + cos * fy2];
        let p3 = [cos * fx2 - sin * fy2, sin * fx2 + cos * fy2];
        let p4 = [p1[0] + (p3[0] - p2[0]), p3[1] - (p2[1] - p1[1])];
        [p1, p4, p3, p2]
    } else {
        [[fx, fy], [fx2, fy], [fx2, fy2], [fx, fy2]]
    };
    points.map(|point| [point[0] + world[0], point[1] + world[1]])
}

impl Renderer {
    pub(crate) fn prepare_editor_caches(&mut self, draw: &EditorDraw, masks: &[BlockMaskUpdate]) -> Result<(), Box<dyn Error>> {
        let saved = super::schematic_gpu::TargetState::capture(self);
        let result = (|| {
            self.editor_caches.collect();
            for source in draw.floors.iter().chain(&draw.walls).chain(&draw.blocks) {
                if self.editor_caches.meshes.contains_key(&source.id) { continue; }
                let capture = self.capture_editor_mesh(source)?;
                self.editor_caches.upload(source, capture)?;
            }
            for update in masks { self.editor_caches.shadows.update(update)?; }
            Ok(())
        })();
        saved.restore(self);
        result
    }

    fn capture_editor_mesh(&mut self, source: &EditorMesh) -> Result<Capture, Box<dyn Error>> {
        let mut capture = Capture::new();
        for command in &source.commands {
            let (points, uvs, colors, texture) = match &command.primitive {
                Primitive::Sprite { region, center, size, origin, rotation } => {
                    let (points, uv, texture) = if source.packed {
                        // EditorSpriteCache takes the TextureRegion dimensions
                        // directly; unlike SpriteBatch it never expands AtlasRegion trims.
                        let (region, texture) = self.region(region)?;
                        let points = editor_points(*center, *size, *origin, *rotation);
                        (points, region.uv, texture)
                    } else {
                        self.sprite_geometry(region, *center, *size, *origin, *rotation)?
                    };
                    (points, quad_uv(uv), [command.color; 4], texture)
                }
                Primitive::SpriteSlice { region, crop, center, size, rotation } => {
                    let (region, texture) = self.region(region)?;
                    let [u, v, u2, v2] = region.uv;
                    let uv = [u + (u2-u)*crop[0]/region.width, v + (v2-v)*crop[1]/region.height,
                        u + (u2-u)*(crop[0]+crop[2])/region.width,
                        v + (v2-v)*(crop[1]+crop[3])/region.height];
                    let mut points = rect(center[0]-size[0]/2.0, center[1]-size[1]/2.0, size[0], size[1]);
                    rotate(&mut points, *center, *rotation);
                    (points, quad_uv(uv), [command.color; 4], texture)
                }
                Primitive::TexturedQuad { region, points, colors } => {
                    let (region, texture) = self.region(region)?;
                    (*points, quad_uv(region.uv), *colors, texture)
                }
                Primitive::Quad(points) => (*points, quad_uv([0.0, 0.0, 1.0, 1.0]), [command.color; 4], self.white.clone()),
                _ => unreachable!("Editor floor and block caches emit sprite quads"),
            };
            capture.quad(source, command, points, uvs, colors, texture);
        }
        Ok(capture)
    }

    pub(crate) fn draw_editor_caches(&mut self, draw: &EditorDraw, transform: &Mat, extent: [u32; 2]) {
        let saved = super::schematic_gpu::TargetState::capture(self);
        self.editor_caches.draw(draw, transform, extent);
        saved.restore(self);
    }
}
